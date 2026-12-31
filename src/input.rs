use super::*;
use crate::record::Record;
use std::io::{BufRead, BufReader, Read, Seek};
pub const KEYS: [&str; 8] = [
    "latitude",
    "longitude",
    "frequency",
    "pci",
    "mcc",
    "mnc",
    "rsrp",
    "sinr",
];
const NONE: usize = usize::MAX;
pub fn token(s: &str) -> String {
    let mut bytes = vec![0; s.len()];
    let len = blood::token(s.as_bytes(), &mut bytes);
    bytes.truncate(len as usize);
    String::from_utf8(bytes).expect("ASCII header")
}
/// Compact name table for the synchronous Blood ABI. Names are delimited
/// by offsets, so punctuation or a NUL in a device label is unambiguous.
#[derive(Default)]
pub struct ColumnNames {
    pub data: Vec<u8>,
    pub ends: Vec<u64>,
}
impl<'a> FromIterator<&'a str> for ColumnNames {
    fn from_iter<I: IntoIterator<Item = &'a str>>(labels: I) -> Self {
        let mut table = Self::default();
        for name in labels {
            table.push(name);
        }
        table
    }
}
impl ColumnNames {
    pub fn new(labels: &[String]) -> Self {
        Self::from_iter(labels.iter().map(String::as_str))
    }
    pub fn push(&mut self, label: &str) -> u64 {
        let i = self.ends.len();
        self.data.extend_from_slice(label.as_bytes());
        self.ends.push(self.data.len() as u64);
        i as u64
    }
    pub fn get(&self, i: usize) -> &str {
        let start = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        std::str::from_utf8(&self.data[start..self.ends[i] as usize]).expect("packed UTF-8 name")
    }
    fn finish(&self, width: usize) -> Result<(Vec<String>, &'static str)> {
        // A blank name can receive a generated label and a collision suffix.
        let mut bytes = vec![0; self.data.len() + 48 * width];
        let mut ends = vec![0; width];
        let result = blood::finalize_columns(&self.data, &self.ends, &mut bytes, &mut ends);
        let mut labels = Vec::with_capacity(width);
        let mut start = 0;
        for (i, &end) in ends.iter().enumerate() {
            let name = std::str::from_utf8(&bytes[start..end as usize])?;
            ensure!(
                result != i as u64 + 4,
                "Nejednoznačné stĺpce pri názve {name}"
            );
            labels.push(name.to_owned());
            start = end as usize;
        }
        let tech = match result {
            1 => "gsm",
            2 => "lte",
            3 => "5g",
            _ => "unknown",
        };
        Ok((labels, tech))
    }
}
pub fn suggest(cols: &[String]) -> Names {
    suggest_for_technology(cols, "")
}
pub fn suggest_for_technology(cols: &[String], technology: &str) -> Names {
    let labels = ColumnNames::new(cols);
    let mut ids = [u64::MAX; KEYS.len()];
    blood::suggest_columns(
        &labels.data,
        &labels.ends,
        (technology == "lte") as u8,
        &mut ids,
    );
    KEYS.into_iter()
        .zip(ids)
        .filter_map(|(k, idx)| {
            cols.get(idx as usize)
                .map(|name| (k.to_owned(), name.clone()))
        })
        .collect()
}
pub(super) fn find(cols: &[String], names: &[&str]) -> usize {
    let mut labels = ColumnNames::new(cols);
    for name in names {
        labels.push(name);
    }
    blood::find_column(&labels.data, &labels.ends, cols.len() as u64) as usize
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Schema {
    pub columns: Vec<String>,
    pub header_line: usize,
    pub header: String,
    pub encoding: String,
    pub technology: String,
    /// First valid date found in the preview, used to initialise the calendar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_date: Option<String>,
}
pub fn preview(path: &str) -> Result<Schema> {
    preview_as(path, Encoding::Auto)
}
pub fn preview_as(path: &str, encoding: Encoding) -> Result<Schema> {
    if is_sqc(path) {
        return preview_sqc(path)?
            .into_iter()
            .next()
            .context("V SQC chýba podporovaný skener.");
    }
    preview_for(path, encoding, Technology::Lte)
}
pub fn preview_for(path: &str, encoding: Encoding, tech: Technology) -> Result<Schema> {
    read_source(path, encoding, tech, 0, Sink::Preview, &|_| Ok(()))
        .with_context(|| path.to_owned())
}
// Infer the delimiter once from the header. Decimal commas in measurement
// rows must never change how a subsequent block is decoded.
pub(super) fn separator(line: &str) -> char {
    blood::delimiter(line.as_bytes()) as char
}

#[derive(Default)]
struct CsvBuffer {
    text: Vec<u8>,
    ends: Vec<u32>,
}
impl CsvBuffer {
    fn parse(&mut self, line: &str, sep: char) -> (&str, &[u32]) {
        if line.len() > self.text.len() {
            self.text.resize(line.len(), 0);
            self.ends.resize(line.len(), 0);
        }
        let count = blood::csv(line.as_bytes(), sep as u8, &mut self.text, &mut self.ends) as usize;
        let ends = &self.ends[..count];
        let text = &self.text[..ends.last().copied().unwrap_or_default() as usize];
        (
            std::str::from_utf8(text).expect("CSV separators are ASCII"),
            ends,
        )
    }
}
fn fields<'a>(line: &str, record: &'a mut CsvBuffer, sep: char) -> Vec<&'a str> {
    let (text, ends) = record.parse(line, sep);
    let mut prev = 0;
    ends.iter()
        .map(|&end| {
            let start = prev;
            prev = end as usize;
            &text[start..prev]
        })
        .collect()
}
// Read complete physical lines, even when a UTF-8 character or a CRLF
// falls on a block boundary. Previews never read beyond the one-MiB sample
// plus one byte to distinguish a complete last line from a truncated line.
const BLOCK: usize = 1 << 20;
fn read_block(reader: &mut BufReader<fs::File>, raw: &mut Vec<u8>, preview: bool) -> Result<()> {
    raw.clear();
    reader
        .by_ref()
        .take((BLOCK + usize::from(preview)) as u64)
        .read_to_end(raw)?;
    if preview && raw.len() > BLOCK {
        let newline = raw[..BLOCK]
            .iter()
            .rposition(|b| *b == b'\n')
            .context("Hlavička je väčšia ako 1 MiB")?;
        raw.truncate(newline + 1);
    } else if !preview && raw.len() == BLOCK && !raw.ends_with(b"\n") {
        reader.read_until(b'\n', raw)?;
    }
    Ok(())
}

enum Sink<'a> {
    Preview,
    Table(&'a mut Vec<Row>),
    Visit(&'a mut dyn FnMut(&Row)),
}

/// Stream the exact rows the importer would see, without a second full
/// measurement table living beside the map. Only one record is borrowed.
pub(super) fn visit_rows(
    path: &str,
    encoding: Encoding,
    technology: Technology,
    stop: &Cancellation,
    mut visit: impl FnMut(&Row),
) -> Result<()> {
    read_source(
        path,
        encoding,
        technology,
        0,
        Sink::Visit(&mut visit),
        &|_| stop.check(),
    )?;
    Ok(())
}

fn read_source(
    path: &str,
    encoding: Encoding,
    technology: Technology,
    source: usize,
    mut sink: Sink<'_>,
    report: &dyn Fn(f64) -> Result<()>,
) -> Result<Schema> {
    let preview = matches!(sink, Sink::Preview);
    ensure!(Path::new(path).is_file(), "Vyber bežný súbor.");
    if is_sqc(path) {
        // A recording has no physical CSV header. Number samples per scanner.
        let mut line = 0;
        return sqc::read(path, technology, preview, report, |data, ms| {
            line += 1;
            let row = Row {
                data,
                source,
                original: line,
                time: Some(ms),
            };
            match &mut sink {
                Sink::Table(rows) => rows.push(row),
                Sink::Visit(visit) => visit(&row),
                Sink::Preview => unreachable!(),
            }
        });
    }
    let mut reader = BufReader::with_capacity(64 * 1024, fs::File::open(path)?);
    let len = reader.get_ref().metadata()?.len();
    let fraction = |bytes: u64| (bytes as f64 / len.max(1) as f64).min(1.);
    let mut raw = Vec::with_capacity(BLOCK + 4096);
    read_block(&mut reader, &mut raw, preview)?;
    let mut scanned = 0.;
    let encoding = if encoding == Encoding::Auto {
        // Many exports begin with an entirely ASCII preamble. Look for
        // legacy bytes in later blocks before choosing one codec per file.
        let mut selected = Encoding::detect(&raw);
        if !preview && selected == Encoding::Utf8 && len > raw.len() as u64 {
            let mut bytes = raw.len() as u64;
            while selected == Encoding::Utf8 {
                read_block(&mut reader, &mut raw, false)?;
                if raw.is_empty() {
                    break;
                }
                selected = Encoding::detect(&raw);
                bytes += raw.len() as u64;
                scanned = 0.15 * fraction(bytes);
                report(scanned)?;
            }
            reader.rewind()?;
            read_block(&mut reader, &mut raw, false)?;
        }
        selected
    } else {
        encoding
    };
    let decoded = encoding.decode(&raw)?;
    let text = decoded.trim_start_matches('\u{feff}');
    ensure!(
        !text.is_empty() && !decoded.trim().is_empty(),
        "CSV je prázdne"
    );
    let mut header = blood::InputHeader::default();
    blood::input_header(text.as_bytes(), &mut header);
    let original_header = text[header.first as usize..header.end as usize].to_owned();
    let mut initial = CsvBuffer::default();
    let titles = fields(
        original_header.trim(),
        &mut initial,
        header.separator as char,
    );
    let labels = ColumnNames::from_iter(titles.iter().copied());
    let mut width = titles.len();
    let date = preview
        .then(|| titles.iter().position(|name| token(name) == "date"))
        .flatten();
    let mut sample_date = None;
    let mut line_number = header.line as usize + 1;
    let remaining = &text[header.next as usize..];
    if let Sink::Table(rows) = &mut sink {
        let estimate = (len as usize).saturating_mul(remaining.lines().count()) / raw.len();
        rows.reserve(estimate.min(1_000_000));
    }
    // A row larger than the normal scratch space is retried once with
    // sufficient capacity. No artificial record limit is introduced.
    let mut data = vec![0; 65536];
    let mut offsets = vec![0u32; 16384];
    let mut spans = vec![blood::InputRow::default(); 512];
    let mut parse_block = |mut block: &[u8]| -> Result<()> {
        while !block.is_empty() {
            let mut batch = blood::InputBatch::default();
            blood::input_batch(
                block,
                header.separator,
                &mut data,
                &mut offsets,
                &mut spans,
                &mut batch,
            );
            let mut pos = 0;
            let mut start = 0;
            width = width.max(batch.width as usize);
            if !preview || date.is_some() && sample_date.is_none() {
                let rows = &spans[..batch.count as usize];
                let end = rows.last().map_or(0, |row| row.bytes as usize);
                let body = std::str::from_utf8(&data[..end])?;
                for span in rows {
                    let text = &body[pos..span.bytes as usize];
                    let ends = &offsets[start..span.fields as usize];
                    if let Some(i) = date {
                        if let Some(&end) = ends.get(i) {
                            let a = if i == 0 { 0 } else { ends[i - 1] as usize };
                            if let Some(day) = local_date(&text[a..end as usize]) {
                                sample_date = Some(day.strftime("%d.%m.%Y").to_string());
                                break;
                            }
                        }
                    } else {
                        let row = Row {
                            data: Record::from_fields(text, ends),
                            source,
                            original: line_number + span.line as usize,
                            time: None,
                        };
                        match &mut sink {
                            Sink::Table(rows) => rows.push(row),
                            Sink::Visit(visit) => visit(&row),
                            Sink::Preview => unreachable!(),
                        }
                    }
                    pos = span.bytes as usize;
                    start = span.fields as usize;
                }
            }
            if batch.need_text as usize > data.len() {
                data.resize(batch.need_text as usize, 0);
            }
            if batch.need_ends as usize > offsets.len() {
                offsets.resize(batch.need_ends as usize, 0);
            }
            line_number += batch.lines as usize;
            block = &block[batch.consumed as usize..];
        }
        Ok(())
    };
    parse_block(remaining.as_bytes())?;
    if !preview {
        let mut bytes = raw.len() as u64;
        loop {
            report(scanned + (1. - scanned) * fraction(bytes))?;
            read_block(&mut reader, &mut raw, false)?;
            if raw.is_empty() {
                break;
            }
            parse_block(encoding.decode(&raw)?.as_bytes())?;
            bytes += raw.len() as u64;
        }
    }
    let (cols, technology) = labels.finish(width)?;
    Ok(Schema {
        sample_date,
        columns: cols,
        header_line: header.line as usize,
        header: original_header,
        encoding: encoding.label().to_lowercase(),
        technology: technology.into(),
    })
}

#[derive(Default, Clone)]
pub(super) struct Row {
    pub data: Record,
    pub source: usize,
    pub original: usize,
    pub time: Option<i64>,
}
impl Row {
    pub fn get(&self, i: usize) -> &str {
        self.data.get(i).unwrap_or_default()
    }
    pub fn set(&mut self, values: &[(usize, String)]) {
        if self.data.replace_in_place(values) {
            return;
        }
        let width = values
            .iter()
            .map(|(i, _)| i + 1)
            .max()
            .unwrap_or(0)
            .max(self.data.len());
        let mut data = Record::with_capacity(self.data.bytes() + 32, width);
        for i in 0..width {
            data.push_field(
                values
                    .iter()
                    .find(|p| p.0 == i)
                    .map_or_else(|| self.get(i), |p| p.1.as_str()),
            )
        }
        self.data = data;
    }
}
#[derive(Default, Clone)]
pub(super) struct Mapping {
    pub lat: usize,
    pub lon: usize,
    pub freq: usize,
    pub pci: usize,
    pub mcc: usize,
    pub mnc: usize,
    pub rsrp: usize,
    pub sinr: usize,
}
impl Mapping {
    pub fn index(&self, k: &str) -> usize {
        match k {
            "latitude" => self.lat,
            "longitude" => self.lon,
            "frequency" => self.freq,
            "pci" => self.pci,
            "mcc" => self.mcc,
            "mnc" => self.mnc,
            "rsrp" => self.rsrp,
            "sinr" => self.sinr,
            _ => NONE,
        }
    }
    fn resolve(cols: &[String], names: &Names, freq: Option<&FrequencyInput>) -> Result<Self> {
        let mut labels = ColumnNames::new(cols);
        for key in KEYS {
            let selected = if key == "frequency"
                && let Some(input) = freq
            {
                &input.frequency_column
            } else {
                names.get(key).map_or("", String::as_str)
            };
            labels.push(selected);
        }
        let mut slots = [u64::MAX; KEYS.len()];
        match blood::resolve_columns(&labels.data, &labels.ends, freq.is_some() as u8, &mut slots) {
            0 => {}
            21 => bail!("Vyber fyzickú frekvenciu v Hz."),
            22 => bail!("Chýba stĺpec frekvencie v Hz"),
            i @ 11..=18 => bail!("Nejednoznačné mapovanie {}", KEYS[(i - 11) as usize]),
            i => {
                let key = KEYS[(i - 1) as usize];
                let name = names.get(key).map_or("", String::as_str);
                bail!("Chýba mapovaný stĺpec {key} ({name})")
            }
        }
        let idx = slots.map(|i| i as usize);

        Ok(Self {
            lat: idx[0],
            lon: idx[1],
            freq: idx[2],
            pci: idx[3],
            mcc: idx[4],
            mnc: idx[5],
            rsrp: idx[6],
            sinr: idx[7],
        })
    }
}
pub fn validate_mapping(
    schema: &Schema,
    names: &Names,
    freq: Option<&FrequencyInput>,
) -> Result<()> {
    Mapping::resolve(&schema.columns, names, freq).map(|_| ())
}
#[derive(Default)]
pub(super) struct Table {
    pub export_columns: Vec<String>,
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
    pub schemas: Vec<Schema>,
    pub maps: Vec<Mapping>,
}
impl Table {
    pub fn map(&self, r: &Row) -> &Mapping {
        &self.maps[r.source]
    }
    pub fn number_rows(&mut self, c: &Config, multi: bool) -> Result<()> {
        let pos = self.columns.iter().position(|s| s == "original_excel_row");
        let mut skipped: Vec<_> = c.excluded_original_rows.iter().map(|&n| n as u64).collect();
        skipped.sort_unstable();
        let mut omit = Vec::new();
        let mut numbers = vec![blood::InputNumber::default(); self.rows.len().min(4096)];
        let mut first = if multi {
            1
        } else {
            self.schemas[0].header_line + 1
        };
        for rows in self.rows.chunks_mut(4096) {
            let labels = match pos {
                Some(i) if !multi => ColumnNames::from_iter(rows.iter().map(|row| row.get(i))),
                _ => ColumnNames::default(),
            };
            let plan = &mut numbers[..rows.len()];
            let error = blood::input_numbers(
                &labels.data,
                &labels.ends,
                first as u64,
                usize::MAX as u64,
                &skipped,
                plan,
            );
            ensure!(error == 0, "Neplatná hodnota original_excel_row");
            for (row, item) in rows.iter_mut().zip(plan.iter()) {
                row.original = item.original as usize;
                if let Some(i) = pos
                    && item.update != 0
                {
                    row.set(&[(i, row.original.to_string())]);
                }
                if !skipped.is_empty() {
                    omit.push(item.skip != 0);
                }
            }
            first += rows.len();
        }
        if !omit.is_empty() {
            let mut rows = omit.into_iter();
            self.rows
                .retain(|_| !rows.next().expect("one decision per row"));
        }
        Ok(())
    }
}

pub(super) fn read_files(
    paths: &[String],
    c: &Config,
    role: Option<Technology>,
    progress: &Reporter,
    stage: (&'static str, usize, usize),
) -> Result<Table> {
    let (phase, start, end) = stage;
    let mut t = Table::default();
    for (i, path) in paths.iter().enumerate() {
        let encoding = c.encoding_overrides.get(path).copied().unwrap_or_default();
        let report = |fraction: f64| {
            let completed = (i as f64 + fraction) / paths.len() as f64;
            progress.step(phase, start + ((end - start) as f64 * completed) as usize)
        };
        progress.file(Some(path))?;
        let technology = role.unwrap_or_else(|| c.main_technology(i));
        let schema = read_source(
            path,
            encoding,
            technology,
            i,
            Sink::Table(&mut t.rows),
            &report,
        )
        .with_context(|| path.clone())?;
        t.schemas.push(schema);
        report(1.)?;
    }
    progress.file(None)?;
    Ok(t)
}
fn union(t: &Table, names: Option<&Names>) -> (Vec<String>, Vec<u64>) {
    let labels = t
        .schemas
        .iter()
        .flat_map(|s| s.columns.iter().map(String::as_str));
    let mut labels: Vec<_> = labels.collect();
    let mut representatives = vec![0; labels.len()];
    let mut sources = Vec::new();
    let mut aliases = Vec::new();
    let mut links = Vec::new();
    if let Some(names) = names {
        aliases.resize(labels.len(), u64::MAX);
        links.resize(labels.len(), blood::ColumnLink::default());
        let mut start = 0;
        for (i, schema) in t.schemas.iter().enumerate() {
            if let Some(selection) = t.maps.get(i) {
                for key in KEYS {
                    let col = selection.index(key);
                    if col < schema.columns.len()
                        && let Some(alias) = names.get(key)
                    {
                        aliases[start + col] = labels.len() as u64;
                        labels.push(alias);
                    }
                }
            }
            start += schema.columns.len();
            sources.push(start as u64);
        }
    }
    let table = ColumnNames::from_iter(labels.iter().copied());
    let width = blood::union_columns(
        &table.data,
        &table.ends,
        &aliases,
        &mut representatives,
        &mut links,
    );
    let mut plans = vec![u64::MAX; sources.len() * width as usize];
    if !sources.is_empty() {
        blood::union_plans(&links, &sources, width, &mut plans);
    }
    let columns = representatives[..width as usize]
        .iter()
        .map(|&i| labels[i as usize].to_owned())
        .collect();
    (columns, plans)
}
pub(super) fn merge(t: &mut Table, names: &Names) -> Result<()> {
    if t.schemas.len() == 1 {
        t.columns = t.schemas[0].columns.clone();
        return Ok(());
    }
    let (columns, plans) = union(t, Some(names));
    let width = columns.len();
    t.columns = columns;
    t.rows.par_iter_mut().for_each(|r| {
        let start = r.source * width;
        let plan = &plans[start..start + width];
        if width == r.data.len() && plan.iter().copied().eq(0..width as u64) {
            return;
        }
        let mut rec = Record::with_capacity(r.data.bytes(), width);
        for &i in plan {
            rec.push_field(r.get(i as usize))
        }
        r.data = rec;
    });
    Ok(())
}

pub(super) fn load(
    paths: &[String],
    c: &Config,
    summary: &mut Summary,
    progress: &Reporter,
) -> Result<Table> {
    let mut t = read_files(paths, c, None, progress, ("Načítanie meraní", 0, 25))?;
    let (cols, _) = union(&t, None);
    let mut names = c.column_mapping_names.clone();
    if names.is_empty() {
        for (k, i) in &c.column_mapping {
            names.insert(
                k.clone(),
                cols.get(*i).context("Mapovanie mimo rozsahu")?.clone(),
            );
        }
    }
    if c.frequency_mode_enabled {
        let mut selections = c.frequency_column_mappings.clone();
        for (i, f) in c.frequency_inputs.iter().enumerate() {
            ensure!(
                matches!(f.technology.as_str(), "5g" | "lte"),
                "Vyber LTE alebo 5G"
            );
            let s = &t.schemas[i];
            ensure!(
                c.frequency_column_mappings.is_empty() || selections.contains_key(&f.technology),
                "{} · chýba mapovanie pre {}",
                paths[i],
                f.technology
            );
            let selected = selections.entry(f.technology.clone()).or_insert_with(|| {
                if names.is_empty() {
                    suggest_for_technology(&s.columns, &f.technology)
                } else {
                    names.clone()
                }
            });
            t.maps.push(
                Mapping::resolve(&s.columns, selected, Some(f))
                    .with_context(|| paths[i].clone())?,
            );
        }
        // Keep the original column order and width of each source. Only the
        // small set of winning measurements needs projection onto a union.
        t.columns = cols;
        frequency::prepare(&mut t, c, summary, progress.stop)?;
    } else {
        if names.is_empty() {
            names = suggest(&cols)
        }
        t.maps = t
            .schemas
            .iter()
            .zip(paths)
            .map(|(s, path)| {
                Mapping::resolve(&s.columns, &names, None).with_context(|| path.clone())
            })
            .collect::<Result<_>>()?;
        merge(&mut t, &names)?;
        let map = Mapping::resolve(&t.columns, &names, None)?;
        t.maps = vec![map; paths.len()];
        t.export_columns = t.columns.clone();
        if paths.len() == 1 {
            let mut buf = CsvBuffer::default();
            t.export_columns.truncate(
                fields(
                    &t.schemas[0].header,
                    &mut buf,
                    separator(&t.schemas[0].header),
                )
                .len(),
            );
        }
    }
    Ok(t)
}

#[cfg(test)]
mod import_parity {
    use super::*;

    #[test]
    fn decimal_inputs_match_the_original_finite_number_policy() {
        for s in [
            "",
            "+",
            "0",
            "-0",
            "0.00",
            "1,",
            "-.7",
            "+.02",
            ",",
            "1..0",
            ".2.3",
            "4,1e+2",
            "1E-308",
            "1e309",
            "-4.3E-320",
            "3e00009999",
            "2e-999999",
            "+01.70e-3",
            "\u{a0}-98,125\u{2009}",
            "NaN",
            "INF",
            "-1_000",
            "１２",
        ] {
            let expected = s
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite());
            assert_eq!(
                number(s).map(f64::to_bits),
                expected.map(f64::to_bits),
                "{s:?}"
            );
        }
    }

    #[test]
    fn quoted_rows_follow_csv_reader_even_with_bom_or_isolated_cr() {
        let mut buf = CsvBuffer::default();
        for line in [
            "a;\"š;ž\";x;\"\";",
            "A;\"1\"\"2\";;\"n\";",
            "ab\"c;d;e",
            "\"a\"b;c;d",
            "\u{feff}\"A\";B",
            "A;\"B\rC\";D",
            "A;B\r\"other\";d",
            "\r\r\"x\";y",
            "\"unclosed;x;y",
        ] {
            let mut reader = csv::ReaderBuilder::new()
                .delimiter(b';')
                .has_headers(false)
                .flexible(true)
                .from_reader(line.as_bytes());
            let mut row = csv::StringRecord::new();
            assert!(reader.read_record(&mut row).unwrap());
            let mut expected: Vec<_> = row.iter().collect();
            while expected.last() == Some(&"") {
                expected.pop();
            }
            assert_eq!(fields(line, &mut buf, ';'), expected, "{line:?}");
        }
    }

    #[test]
    fn batches_preserve_physical_line_numbers_and_retry_oversized_rows() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("batch.csv");
        let text = "ž".repeat(80_000);
        let description = format!(
            "desc\r\nLatitude;Longitude;PCI;MCC;MNC;RSRP;Note;Date\r\n\u{a0}\r\n{}48;17;1;231;1;-90;\"{text}\";03.05.2026\r\n\n48;17;1;231;1;-80;end",
            "48;17;1;231;1;-99;ordinary\r\n".repeat(512)
        );
        fs::write(&path, description)?;
        let name = path.to_str().unwrap();
        assert_eq!(preview(name)?.sample_date.as_deref(), Some("03.05.2026"));
        let mut rows = Vec::new();
        visit_rows(
            name,
            Encoding::Auto,
            Technology::Lte,
            &Cancellation::default(),
            |r| {
                rows.push((r.original, r.get(6).to_owned()));
            },
        )?;
        assert_eq!(rows.len(), 514);
        assert_eq!(rows[0].0, 4);
        assert_eq!(rows[512], (516, text));
        assert_eq!(rows[513], (518, "end".into()));
        Ok(())
    }

    #[test]
    fn ambiguous_header_tokens_and_invalid_ids_are_not_silently_accepted() {
        let labels = ColumnNames::from_iter(["Name", "Name!", "", "MCC"]);
        assert!(labels.finish(4).unwrap_err().to_string().contains("Name!"));
        let ids = ColumnNames::from_iter(["+012", "  ", "bad", "-2"]);
        let mut out = [blood::InputNumber::default(); 4];
        assert_eq!(
            blood::input_numbers(&ids.data, &ids.ends, 2, u64::MAX, &[], &mut out),
            0
        );
        assert_eq!(out.map(|x| x.original), [12, 3, 4, 5]);
        assert_eq!(out.map(|x| x.update), [0, 1, 0, 0]);
        assert_eq!(
            blood::input_numbers(&ids.data, &ids.ends, 2, u64::MAX, &[12], &mut out),
            1
        );
    }
}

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
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
fn aliases(k: &str) -> &'static [&'static str] {
    match k {
        "latitude" => &["latitude", "lat"],
        "longitude" => &["longitude", "lon", "lng"],
        "frequency" => &["nrarfcn", "earfcn", "frequency"],
        "pci" => &["pci"],
        "mcc" => &["mcc"],
        "mnc" => &["mnc"],
        "rsrp" => &["sssrsrp", "rsrp", "ssrsrp", "nrssrsrp"],
        "sinr" => &["ssssinr", "sinr", "sssinr", "nrsssinr"],
        _ => &[],
    }
}
pub fn suggest(cols: &[String]) -> Names {
    let keys: Vec<_> = cols.iter().map(|s| token(s)).collect();
    KEYS.iter()
        .filter_map(|&k| {
            aliases(k)
                .iter()
                .find_map(|&a| keys.iter().position(|v| v == a))
                .map(|i| (k.to_owned(), cols[i].clone()))
        })
        .collect()
}
pub fn suggest_for_technology(cols: &[String], technology: &str) -> Names {
    let mut defaults = suggest(cols);
    if technology == "lte" {
        for key in ["rsrp", "sinr"] {
            if let Some(col) = cols.iter().find(|s| token(s) == key) {
                defaults.insert(key.to_owned(), col.clone());
            }
        }
    }
    defaults
}
pub(super) fn find(cols: &[String], names: &[&str]) -> usize {
    names
        .iter()
        .find_map(|n| {
            let key = token(n);
            cols.iter().position(|v| token(v) == key)
        })
        .unwrap_or(NONE)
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
    let mut counts = [0; 3];
    let mut quoted = false;
    for b in line.bytes() {
        match b {
            b'"' => quoted = !quoted,
            b';' if !quoted => counts[0] += 1,
            b',' if !quoted => counts[1] += 1,
            b'\t' if !quoted => counts[2] += 1,
            _ => {}
        }
    }
    let [semi, comma, tab] = counts;
    if tab > semi.max(comma) {
        '\t'
    } else if comma > semi {
        ','
    } else {
        ';'
    }
}

fn fields<'a>(line: &'a str, record: &'a mut StringRecord, sep: char) -> Vec<&'a str> {
    let mut out: Vec<_> = if line.contains('"') {
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(sep as u8)
            .has_headers(false)
            .flexible(true)
            .from_reader(line.as_bytes());
        if reader.read_record(record).unwrap_or(false) {
            record.iter().collect()
        } else {
            line.split(sep).collect()
        }
    } else {
        line.split(sep).collect()
    };
    while out.last() == Some(&"") {
        out.pop();
    }
    out
}
fn header(lines: &[&str]) -> usize {
    let mut first = None;
    let mut candidate = None;
    let mut gps = None;
    for (i, &line) in lines.iter().enumerate() {
        if !line.bytes().any(|b| b.is_ascii_alphabetic()) {
            continue;
        }
        let mut buf = StringRecord::new();
        let sep = separator(line);
        let cols = fields(line, &mut buf, sep);
        let keys: Vec<_> = cols.iter().map(|s| token(s)).collect();
        let has = |k: &str| keys.iter().any(|s| s == k);
        if gps.is_none()
            && ["latitude", "longitude"]
                .iter()
                .all(|k| aliases(k).iter().any(|a| has(a)))
        {
            gps = Some(i);
        }
        if has("mcc")
            && has("mnc")
            && (["latitude", "longitude", "rsrp"]
                .iter()
                .all(|k| aliases(k).iter().any(|a| has(a)))
                || has("latitude")
                    && has("longitude")
                    && (has("totalpower")
                        || has("schpower")
                        || keys.iter().any(|k| k.ends_with("rsrp")))
                || (has("5gnr") || has("nr")) && (has("utc") || has("date") && has("time")))
        {
            return i;
        }
        if cols.len() >= 6 && candidate.is_none() {
            first.get_or_insert(i);
            if lines[i + 1..]
                .iter()
                .filter(|s| !s.trim().is_empty())
                .take(25)
                .filter(|s| fields(s, &mut StringRecord::new(), sep).len() >= 6.max(cols.len() - 1))
                .take(2)
                .count()
                == 2
            {
                candidate = Some(i);
            }
        }
    }
    gps.or(candidate).or(first).unwrap_or(0)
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
    let text = encoding.decode(&raw)?;
    let lines: Vec<_> = text.trim_start_matches('\u{feff}').lines().collect();
    ensure!(
        !lines.is_empty() && !text.trim().is_empty(),
        "CSV je prázdne"
    );
    let h = header(&lines);
    let original_header = lines[h].to_owned();
    let sep = separator(&original_header);
    let mut buf = StringRecord::new();
    let mut cols: Vec<String> = fields(lines[h].trim(), &mut buf, sep)
        .iter()
        .map(|s| s.trim().to_owned())
        .collect();
    let mut width = cols.len();
    let sample_date = if preview {
        cols.iter()
            .position(|name| token(name) == "date")
            .and_then(|i| {
                lines.iter().skip(h + 1).find_map(|line| {
                    let date = local_date(fields(line, &mut buf, sep).get(i)?)?;
                    Some(date.strftime("%d.%m.%Y").to_string())
                })
            })
    } else {
        None
    };
    let mut line_number = h + 1;
    if let Sink::Table(rows) = &mut sink {
        let sample = lines.len() - h - 1;
        let estimate = (len as usize).saturating_mul(sample) / raw.len();
        rows.reserve(estimate.min(1_000_000));
    }
    let mut parse_line = |line: &str| {
        line_number += 1;
        if line.trim().is_empty() {
            return;
        }
        let data = if line.contains('"') {
            let values = fields(line, &mut buf, sep);
            width = width.max(values.len());
            if preview {
                return;
            }
            let mut record = Record::with_capacity(line.len(), values.len() + 1);
            for value in values {
                record.push_field(value)
            }
            record
        } else {
            // Avoid an intermediate Vec<&str> for the common unquoted case.
            let plain = line.trim_end_matches(sep);
            let count = if plain.is_empty() {
                0
            } else {
                plain.matches(sep).count() + 1
            };
            width = width.max(count);
            if preview {
                return;
            }
            let bytes = plain.len().saturating_sub(count.saturating_sub(1));
            let mut record = Record::with_capacity(bytes, count);
            if count > 0 {
                for value in plain.split(sep) {
                    record.push_field(value)
                }
            }
            record
        };
        let row = Row {
            data,
            source,
            original: line_number,
            time: None,
        };
        match &mut sink {
            Sink::Table(rows) => rows.push(row),
            Sink::Visit(visit) => visit(&row),
            Sink::Preview => unreachable!(),
        }
    };
    lines.into_iter().skip(h + 1).for_each(&mut parse_line);
    if !preview {
        let mut bytes = raw.len() as u64;
        loop {
            report(scanned + (1. - scanned) * fraction(bytes))?;
            read_block(&mut reader, &mut raw, false)?;
            if raw.is_empty() {
                break;
            }
            encoding.decode(&raw)?.lines().for_each(&mut parse_line);
            bytes += raw.len() as u64;
        }
    }

    for i in 1..=width - cols.len() {
        cols.push(format!("extra_col_{i}"))
    }
    let mut used = HashMap::<String, usize>::new();
    let mut seen = HashSet::new();
    for (i, s) in cols.iter_mut().enumerate() {
        if s.is_empty() {
            *s = format!("column_{}", i + 1)
        }
        let n = used.entry(s.clone()).or_default();
        *n += 1;
        if *n > 1 {
            *s = format!("{s}_{n}")
        }
        let k = token(s);
        ensure!(
            k.is_empty() || seen.insert(k),
            "Nejednoznačné stĺpce pri názve {s}"
        );
    }
    let technology = if seen.iter().any(|k| k.contains("nrarfcn") || k == "ssref") {
        "5g"
    } else if seen.contains("totalpower") || seen.contains("schpower") {
        "gsm"
    } else if seen.iter().any(|k| k.contains("earfcn") || k == "ltersrp") {
        "lte"
    } else if seen.iter().any(|k| {
        matches!(
            k.as_str(),
            "sspbchrsrp"
                | "sssrsrp"
                | "ssspbchrsrp"
                | "dmrsrsrp"
                | "pbchrsrp"
                | "pssrsrp"
                | "ssrsrp"
                | "nrssrsrp"
        )
    }) {
        "5g"
    } else {
        "unknown"
    };
    Ok(Schema {
        sample_date,
        columns: cols,
        header_line: h,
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
        let mut idx = Vec::new();
        for k in KEYS {
            if k == "frequency"
                && let Some(input) = freq
            {
                ensure!(
                    !matches!(
                        token(&input.frequency_column).as_str(),
                        "earfcn" | "nrarfcn" | ""
                    ),
                    "Vyber fyzickú frekvenciu v Hz."
                );
                idx.push(
                    cols.iter()
                        .position(|s| *s == input.frequency_column)
                        .context("Chýba stĺpec frekvencie v Hz")?,
                );
                continue;
            }
            let name = names.get(k).map_or("", String::as_str);
            let mut i = if name.is_empty() {
                NONE
            } else {
                find(cols, &[name])
            };
            if i == NONE && !name.is_empty() {
                let matches: Vec<_> = cols
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| aliases(k).contains(&token(v).as_str()))
                    .map(|(i, _)| i)
                    .collect();
                ensure!(matches.len() <= 1, "Nejednoznačné mapovanie {k}");
                i = matches.first().copied().unwrap_or(NONE);
            }
            ensure!(
                i != NONE || k == "sinr",
                "Chýba mapovaný stĺpec {k} ({name})"
            );
            idx.push(i);
        }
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
        let skipped: HashSet<_> = c.excluded_original_rows.iter().copied().collect();
        for (i, r) in self.rows.iter_mut().enumerate() {
            r.original = i
                + 1
                + if multi {
                    0
                } else {
                    self.schemas[0].header_line
                };
            if let Some(ix) = pos {
                if multi || r.get(ix).trim().is_empty() {
                    r.set(&[(ix, r.original.to_string())]);
                } else if let Ok(n) = r.get(ix).trim().parse() {
                    r.original = n
                } else {
                    ensure!(skipped.is_empty(), "Neplatná hodnota original_excel_row")
                }
            }
        }
        self.rows.retain(|r| !skipped.contains(&r.original));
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
        let technology = role.unwrap_or_else(|| {
            if c.frequency_mode_enabled {
                if c.frequency_inputs[i].technology == "5g" {
                    Technology::Sa
                } else {
                    Technology::Lte
                }
            } else if c.mobile_mode_enabled {
                Technology::Nsa
            } else {
                c.sqc_technology.technology()
            }
        });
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
pub(super) fn merge(t: &mut Table, names: &Names) -> Result<()> {
    if t.schemas.len() == 1 {
        t.columns = t.schemas[0].columns.clone();
        return Ok(());
    }
    let mut keys = vec![];
    let mut local = vec![];
    for (source, schema) in t.schemas.iter().enumerate() {
        // An alias substitutes for a missing mapped field only. If EARFCN
        // and Frequency coexist, the latter carries distinct Hz values used
        // by the operator filters. Coalescing both loses those measurements.
        let mut mapped = HashMap::new();
        if let Some(selection) = t.maps.get(source) {
            for key in KEYS {
                if let Some(name) = names.get(key) {
                    mapped.insert(selection.index(key), name);
                }
            }
        }
        let mut map = HashMap::new();
        for (i, col) in schema.columns.iter().enumerate() {
            let raw = token(col);
            if raw.is_empty() {
                continue;
            }
            let name = mapped.get(&i).copied().unwrap_or(col);
            let key = token(name);
            if !keys.contains(&key) {
                keys.push(key.clone());
                t.columns.push(name.clone());
            }
            // A different input may keep the original spelling as its own
            // column. Make that value available to both projections.
            map.insert(raw, i);
            map.insert(key, i);
        }
        local.push(map);
    }
    let plans: Vec<Vec<_>> = local
        .iter()
        .map(|m| {
            keys.iter()
                .map(|k| m.get(k).copied().unwrap_or(NONE))
                .collect()
        })
        .collect();
    t.rows.par_iter_mut().for_each(|r| {
        let plan = &plans[r.source];
        if plan.len() == r.data.len() && plan.iter().copied().eq(0..plan.len()) {
            return;
        }
        let mut rec = Record::with_capacity(r.data.bytes(), plan.len());
        for &i in plan {
            rec.push_field(r.get(i))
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
    let mut cols = vec![];
    let mut seen = HashSet::new();
    for s in &t.schemas {
        for col in &s.columns {
            if seen.insert(token(col)) {
                cols.push(col.clone());
            }
        }
    }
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
            let mut buf = StringRecord::new();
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

//! CSV projection is the final step. The private desktop draft and the map
//! retain all fields, including those needed for filters and identification.
use super::*;
use std::io::{BufReader, Read, Write};

#[derive(Default, Debug)]
pub struct CsvHeader {
    names: Vec<String>,
    normal: usize,
}

impl CsvHeader {
    pub fn columns(&self, scope: CoverageExport) -> &[String] {
        if scope == CoverageExport::Operators {
            &self.names[..self.normal]
        } else {
            &self.names
        }
    }

    fn from_record(row: &csv::StringRecord, extended: bool, file: usize) -> Result<Self> {
        let names = row.iter().map(str::to_owned).collect::<Vec<_>>();
        let normal = if extended {
            let labels = ColumnNames::new(&names);
            match blood::output_header(&labels.data, &labels.ends, (file != 0) as u8) {
                -1 => bail!("Neúplná hlavička pokrytia."),
                -2 => bail!("Neznáma hlavička pokrytia."),
                n => n as usize,
            }
        } else {
            names.len()
        };
        Ok(Self { names, normal })
    }

    fn selection(&self, c: &Config, i: usize) -> Result<Vec<u64>> {
        let labels = self.columns(c.coverage_export);
        let chosen = c.output_columns.for_task(c.task())[i].as_deref();
        let mut table = ColumnNames::new(labels);
        for name in chosen.unwrap_or_default() {
            table.push(name);
        }
        let mut keep = vec![0; labels.len()];
        let status = blood::output_selection(
            &table.data,
            &table.ends,
            labels.len() as u64,
            chosen.is_some() as u8,
            &mut keep,
        );
        match status {
            0 => {}
            1 => bail!("Pre súbor č. {} vyberte aspoň jeden stĺpec.", i + 1),
            n => {
                let name = &chosen.expect("explicit output columns")[((n - 2) / 2) as usize];
                if n % 2 == 0 {
                    bail!("Stĺpec „{name}“ je vybraný dvakrát.")
                }
                bail!("Výstup č. {} neobsahuje stĺpec „{name}“.", i + 1)
            }
        }
        Ok(keep
            .iter()
            .enumerate()
            .filter_map(|(j, &k)| (k != 0).then_some(j as u64))
            .collect())
    }
}

fn table(source: &NamedTempFile) -> Result<csv::Reader<BufReader<fs::File>>> {
    Ok(csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_reader(BufReader::new(source.reopen()?)))
}

impl Draft {
    /// Read only the two headers, once, on the calculation thread.
    pub fn csv_headers(&self) -> Result<[CsvHeader; 2]> {
        let mut result = [CsvHeader::default(), CsvHeader::default()];
        if !self.protocol_only() {
            for (i, header) in result.iter_mut().enumerate() {
                let mut reader = table(&self.files.0[i])?;
                *header =
                    CsvHeader::from_record(reader.headers()?, self.config.task().is_coverage(), i)?;
            }
        }
        Ok(result)
    }
}

/// A preview contains extra combined records. Direct jobs already wrote
/// just the selected scope, so their CSV only needs a column projection.
pub(super) fn project(
    source: &NamedTempFile,
    target: &mut NamedTempFile,
    c: &Config,
    file: usize,
    draft: bool,
    stop: &Cancellation,
) -> Result<()> {
    let scope = c.coverage_export;
    let coverage = c.task().is_coverage();
    let mut reader = table(source)?;
    let hdr = CsvHeader::from_record(
        reader.headers()?,
        coverage && (draft || scope != CoverageExport::Operators),
        file,
    )?;
    let selection = hdr.selection(c, file)?;
    if (c.task() == Mode::Zones && file == 0) || c.task() == Mode::Frequencies {
        // Preserve the initial empty line expected by existing ROMES workflows.
        target.write_all(b"\n")?;
    }
    let mode = if draft && coverage {
        match scope {
            CoverageExport::Operators => 1,
            CoverageExport::AnyNetwork => 2,
            CoverageExport::Both => 0,
        }
    } else {
        0
    };
    let mut writer = std::io::BufWriter::new(target);
    let mut ends = vec![0; hdr.names.len()];
    let mut bytes = vec![];
    let mut write = |row: &csv::ByteRecord, mode: u8| -> Result<()> {
        // csv::Reader checks the column count against its header. Each
        // selected byte can be quoted at most twice, plus delimiters.
        for (i, end) in ends.iter_mut().enumerate() {
            *end = row.range(i).context("Chýba rozsah pokrytia.")?.end as u64;
        }
        let capacity = 2 * row.as_slice().len() + 3 * selection.len() + 3;
        if bytes.len() < capacity {
            bytes.resize(capacity, 0);
        }
        let n = blood::output_row(row.as_slice(), &ends, &selection, mode, &mut bytes);
        ensure!(n != u64::MAX, "Chýba rozsah pokrytia.");
        writer.write_all(&bytes[..n as usize])?;
        Ok(())
    };
    write(reader.byte_headers()?, 0)?;
    let mut row = csv::ByteRecord::new();
    let mut n = 0usize;
    while reader.read_byte_record(&mut row)? {
        if n.is_multiple_of(2048) {
            stop.check()?;
        }
        n += 1;
        write(&row, mode)?;
    }
    writer.flush()?;
    Ok(())
}

pub(super) fn copy(
    source: &NamedTempFile,
    target: &mut NamedTempFile,
    buffer: &mut [u8],
    stop: &Cancellation,
) -> Result<()> {
    let mut reader = source.reopen()?;
    loop {
        stop.check()?;
        let n = reader.read(buffer)?;
        if n == 0 {
            break;
        }
        target.write_all(&buffer[..n])?;
    }
    Ok(())
}

impl Files {
    pub(crate) fn project_direct(&mut self, plan: &Plan, stop: &Cancellation) -> Result<()> {
        let c = &plan.config;
        for (i, keep) in c.output_columns.for_task(c.task()).into_iter().enumerate() {
            if keep.is_some() {
                stop.check()?;
                let mut copy = NamedTempFile::new_in(parent(&plan.dest[i]))?;
                project(&self.0[i], &mut copy, c, i, false, stop)
                    .with_context(|| format!("Výber stĺpcov pre {}", plan.dest[i]))?;
                self.0[i] = copy;
            }
        }
        Ok(())
    }
}
#[test]
fn projected_cells_are_byte_identical_to_the_original_csv_writer() {
    for values in [
        vec![""],
        vec!["", ""],
        vec!["", "entry", "ž;ž", "quoted\"value", "\n", "\r", "\r\n", ""],
        vec!["\",", "\t\n", "  padded  ", " ; "],
    ] {
        let row = ColumnNames::from_iter(values.iter().copied());
        let indices: Vec<_> = (0..values.len() as u64).collect();
        let mut bytes = vec![0; 2 * row.data.len() + 3 * values.len() + 3];
        let n = blood::output_row(&row.data, &row.ends, &indices, 0, &mut bytes);
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        csv.write_record(&values).unwrap();
        assert_eq!(
            &bytes[..n as usize],
            csv.into_inner().unwrap(),
            "{values:?}"
        );
    }
}

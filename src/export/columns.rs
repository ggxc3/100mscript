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

    fn from_record(row: &StringRecord, extended: bool, file: usize) -> Result<Self> {
        let names = row.iter().map(str::to_owned).collect::<Vec<_>>();
        let mut normal = names.len();
        if extended {
            let suffix: &[&str] = if file == 0 {
                &[
                    "Networks_measured",
                    "Networks_outside",
                    "Networks_inside",
                    "Scope",
                ]
            } else {
                &["KOD_OBEC", "Scope"]
            };
            normal = normal
                .checked_sub(suffix.len())
                .context("Neúplná hlavička pokrytia.")?;
            ensure!(names[normal..] == *suffix, "Neznáma hlavička pokrytia.");
        }
        Ok(Self { names, normal })
    }

    fn selection(&self, c: &Config, i: usize) -> Result<Vec<usize>> {
        let labels = self.columns(c.coverage_export);
        let Some(chosen) = c.output_columns.for_task(c.task())[i] else {
            return Ok((0..labels.len()).collect());
        };
        ensure!(
            !chosen.is_empty(),
            "Pre súbor č. {} vyberte aspoň jeden stĺpec.",
            i + 1
        );
        let mut names = HashSet::new();
        for name in chosen {
            ensure!(names.insert(name), "Stĺpec „{name}“ je vybraný dvakrát.");
            ensure!(
                labels.contains(name),
                "Výstup č. {} neobsahuje stĺpec „{name}“.",
                i + 1
            );
        }
        Ok(labels
            .iter()
            .enumerate()
            .filter_map(|(j, name)| names.contains(name).then_some(j))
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
    let mut writer = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(target);
    writer.write_record(selection.iter().map(|&i| hdr.names[i].as_bytes()))?;
    let mut row = csv::ByteRecord::new();
    let mut n = 0usize;
    while reader.read_byte_record(&mut row)? {
        if n.is_multiple_of(2048) {
            stop.check()?;
        }
        n += 1;
        if draft && coverage {
            let kind = row
                .get(hdr.names.len() - 1)
                .context("Chýba rozsah pokrytia.")?;
            if !scope.includes(kind != b"operator") {
                continue;
            }
        }
        writer.write_record(selection.iter().map(|&i| &row[i]))?;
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

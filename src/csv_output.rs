//! Borrowed record adapter for the three Blood serializers. It buffers one
//! output line, even for exceptionally wide records and long PCI lists.
use super::*;
use std::io::{BufWriter, Write};

pub(super) struct CsvStream<W: Write> {
    file: BufWriter<W>,
    text: ColumnNames,
    buf: Vec<u8>,
}

impl<W: Write> CsvStream<W> {
    pub fn new(file: W) -> Self {
        Self {
            file: BufWriter::new(file),
            text: Default::default(),
            buf: vec![0; 1024],
        }
    }

    fn set<'a>(&mut self, values: impl IntoIterator<Item = &'a str>) {
        self.text.data.clear();
        self.text.ends.clear();
        for v in values {
            self.text.push(v);
        }
    }

    fn emit(&mut self, f: impl Fn(&ColumnNames, &mut [u8]) -> u64) -> Result<()> {
        let n = usize::try_from(f(&self.text, &mut self.buf))?;
        ensure!(n <= isize::MAX as usize, "Príliš dlhý riadok CSV.");
        if n > self.buf.len() {
            self.buf.resize(n, 0);
            ensure!(
                f(&self.text, &mut self.buf) == n as u64,
                "Zmenená dĺžka riadka CSV."
            );
        }
        self.file.write_all(&self.buf[..n])?;
        Ok(())
    }

    pub fn line<'a>(
        &mut self,
        values: impl IntoIterator<Item = &'a str>,
        legacy: bool,
    ) -> Result<()> {
        self.set(values);
        self.emit(|text, out| blood::csv_text(&text.data, &text.ends, legacy.into(), out))
    }

    pub fn legacy(
        &mut self,
        columns: &[blood::LegacyColumn],
        row: &Row,
        values: [&str; 10],
        generated: bool,
    ) -> Result<()> {
        self.set(values);
        row.data.fields(|data, ends, wide| {
            self.emit(|text, out| {
                blood::legacy_csv(
                    data,
                    ends,
                    wide,
                    columns,
                    &text.data,
                    &text.ends,
                    generated.into(),
                    out,
                )
            })
        })
    }

    pub fn channel(&mut self, columns: &[u64], row: &Row, values: [&str; 10]) -> Result<()> {
        self.set(values);
        row.data.fields(|data, ends, wide| {
            self.emit(|text, out| {
                blood::channel_csv(data, ends, wide, columns, &text.data, &text.ends, out)
            })
        })
    }

    /// The original writer promises Rust Display formatting for unrounded
    /// floats (including very large values without scientific notation).
    /// Leave those rare spellings as references in the typed cell stream.
    pub fn report(&mut self, cells: &mut [blood::ReportCell], text: &[&str]) -> Result<()> {
        self.set(text.iter().copied());
        for v in cells.iter_mut().filter(|v| v.kind == 5) {
            let number = f64::from_bits(v.payload);
            if number.abs() > 9007199254740991. || number.trunc() != number {
                v.payload = self.text.push(&number.to_string());
                v.kind = 6;
            }
        }
        self.emit(|text, out| blood::report_csv(cells, &text.data, &text.ends, out))
    }

    pub fn newline(&mut self) -> Result<()> {
        self.file.write_all(b"\n")?;
        Ok(())
    }

    pub fn flush(&mut self) -> Result<()> {
        self.file.flush()?;
        Ok(())
    }
}

#[test]
fn written_cells_match_csv_for_long_and_numeric_records() {
    let extra = "Žilina\n\"sieť\";".repeat(9000);
    let mut actual = CsvStream::new(Vec::new());
    let mut expected = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    for x in [
        -0.,
        1.005,
        1.125,
        1.135,
        -99.3,
        -1220431.5,
        1.5e-7,
        1.2e18,
        f64::MAX,
        f64::MIN_POSITIVE,
    ] {
        let mut cells = vec![blood::ReportCell {
            kind: 1,
            payload: u64::MAX,
        }];
        for kind in 2..=5 {
            cells.push(blood::ReportCell {
                kind,
                payload: x.to_bits(),
            });
        }
        cells.push(blood::ReportCell {
            kind: 6,
            payload: 0,
        });
        actual.report(&mut cells, &[&extra]).unwrap();
        expected
            .write_record([
                &u64::MAX.to_string(),
                &format!("{x:.2}"),
                &format!("{x:.3}"),
                &format!("{x:.8}"),
                &x.to_string(),
                &extra,
            ])
            .unwrap();
    }
    assert!(actual.file.into_inner().unwrap() == expected.into_inner().unwrap());
}

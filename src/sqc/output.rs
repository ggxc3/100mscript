//! Adapter between the Blood scanner and the same compact records as CSV.
//! The timezone is resolved once per UTC second, including repeated civil
//! times at the end of summer time. The raw instant remains the row key.
use super::*;

pub(super) fn schema(stream: SqcStream, start: i64) -> Result<Schema> {
    let mut buffer = [0; 1024];
    let nr = stream == SqcStream::Nr;
    let n = blood::scanner_schema(nr.into(), &mut buffer);
    ensure!(n > 0, "Neúplná hlavička výstupu SQC.");
    let header = std::str::from_utf8(&buffer[..n as usize])?.to_owned();
    Ok(Schema {
        sample_date: Some(local_fields(start)?[0].clone()),
        technology: if nr { "5g" } else { "lte" }.into(),
        columns: header.split(';').map(str::to_owned).collect(),
        header,
        header_line: 0,
        encoding: "sqc".into(),
    })
}

pub(super) fn emit(
    scanner: &archive::Scanner,
    stream: SqcStream,
    start: i64,
    report: &dyn Fn(f64) -> Result<()>,
    mut emit: impl FnMut(Record, i64),
) -> Result<usize> {
    let mut rows = vec![blood::ScannerRow::default(); 512];
    let stride = if stream == SqcStream::Nr { 24 } else { 4 };
    let mut signals = vec![0; rows.len() * stride];
    let mut batch = blood::ScannerBatch::default();
    let mut second = i64::MIN;
    let mut clock = [String::new(), String::new()];
    let mut error = [0; 512];
    let mut bytes = [0; 512];
    let mut ends = [0; 43];
    let mut total = 0;
    while batch.done == 0 {
        report(0.7 + 0.3 * batch.progress)?;
        let n = blood::scanner_read(
            scanner.handle(),
            &mut rows,
            &mut signals,
            &mut batch,
            &mut error,
        );
        archive::checked(n, &error)?;
        for (r, signal) in rows
            .iter()
            .zip(signals.chunks_exact(stride))
            .take(batch.rows as usize)
        {
            let when = start + i64::from(r.ms);
            let epoch = when.div_euclid(1000);
            if epoch != second {
                clock = local_fields(when)?;
                second = epoch;
            }
            let count = blood::scanner_record(
                r,
                signal,
                clock[0].as_bytes(),
                clock[1].as_bytes(),
                second,
                when.rem_euclid(1000) as u16,
                &mut bytes,
                &mut ends,
            ) as usize;
            ensure!(count > 0, "Neúplný riadok výstupu SQC.");
            let text = std::str::from_utf8(&bytes[..ends[count - 1] as usize])?;
            emit(Record::from_fields(text, &ends[..count]), when);
            total += 1;
        }
    }
    Ok(total)
}

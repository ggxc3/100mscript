//! Read one recording in place. The SQLite overview in the nested SQZ rounds
//! several radio fields. Only the RSCMD stream carries the original precision.
use super::*;
use std::io::{BufReader, Read};

pub(super) const LTE: u16 = 8013;
pub(super) const NR: u16 = 8025;
pub(super) struct Header {
    pub start: i64,
    info: blood::ScannerInfo,
}
impl Header {
    fn parse(info: blood::ScannerInfo) -> Result<Self> {
        // SYSTEMTIME in the recording is UTC. Resolve civil fields through
        // the same timezone database as every other measurement format.
        let start = jiff::civil::DateTime::new(
            info.year.try_into()?,
            info.month.try_into()?,
            info.day.try_into()?,
            info.hour.try_into()?,
            info.minute.try_into()?,
            info.second.try_into()?,
            i32::from(info.ms) * 1_000_000,
        )?
        .in_tz("UTC")?
        .timestamp()
        .as_millisecond();
        Ok(Self { start, info })
    }
    pub fn supports(&self, stream: SqcStream) -> bool {
        match stream {
            SqcStream::Lte => self.info.lte != 0,
            SqcStream::Nr => self.info.nr != 0,
        }
    }
    pub fn validate(&self, stream: SqcStream) -> Result<()> {
        let mut err = [0; 512];
        let n = blood::scanner_check(&self.info, stream.device(), &mut err);
        checked(n, &err)
    }
}
pub(super) fn checked(n: u64, error: &[u8]) -> Result<()> {
    if n != 0 {
        bail!("{}", std::str::from_utf8(&error[..n as usize])?);
    }
    Ok(())
}

pub(super) type Scanner = blood::Local;
pub(super) fn scan(
    path: &str,
    preview: bool,
    stream: Option<SqcStream>,
    report: &dyn Fn(f64) -> Result<()>,
) -> Result<(Header, Scanner)> {
    report(0.)?;
    ensure!(Path::new(path).is_file(), "Vyberte súbor merania SQC.");
    let file = fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .context("Súbor nie je čitateľný archív ROMES SQC.")?;
    let mut entries = archive.file_names().filter(|name| {
        Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("rscmd"))
    });
    let name = entries
        .next()
        .context("V SQC chýba záznam .rscmd. Použite pôvodný súbor ROMES alebo CSV.")?
        .to_owned();
    ensure!(
        entries.next().is_none(),
        "SQC obsahuje viac záznamov .rscmd. Pre tento formát použite CSV."
    );
    drop(entries);
    let entry = archive
        .by_name(&name)
        .context("Záznam ROMES v SQC nie je čitateľný.")?;
    let size = entry.size();
    ensure!(
        size <= 4 * 1024 * 1024 * 1024,
        "Záznam v SQC presahuje 4 GiB. Rozdeľte meranie na kratšie časti."
    );
    let mut reader = BufReader::with_capacity(128 * 1024, entry);
    let mut data = Vec::new();
    let scanner = blood::Local::new(
        blood::scanner_open(stream.map_or(0, SqcStream::device)),
        blood::scanner_close,
    );
    let mut info = blood::ScannerInfo::default();
    let mut error = [0; 512];
    let mut header = None;
    let mut offset = 0;
    let mut next = 0;
    while offset < size {
        if offset >= next {
            report(0.7 * offset as f64 / size as f64)?;
            next = offset + 512 * 1024;
        }
        let mut prefix = [0; 8];
        reader
            .read_exact(&mut prefix)
            .context("Neúplná hlavička bloku SQC.")?;
        let n = blood::scanner_prefix(&prefix, size - offset) as usize;
        ensure!(n != 0, "Neplatný blok ROMES na pozícii {offset}.");
        data.resize(n, 0);
        data[..8].copy_from_slice(&prefix);
        reader
            .read_exact(&mut data[8..])
            .context("Neúplný obsah záznamu SQC.")?;
        let result = blood::scanner_push(scanner.handle(), &data, offset, &mut info, &mut error);
        if offset == 0 {
            let parsed = checked(result, &error)
                .and_then(|_| Header::parse(info))
                .context("Neplatná alebo nepodporovaná hlavička ROMES.")?;
            if let Some(s) = stream {
                parsed.validate(s)?;
            }
            if preview {
                return Ok((parsed, scanner));
            }
            header = Some(parsed);
        } else {
            checked(result, &error).with_context(|| format!("Blok ROMES na pozícii {offset}"))?;
        }
        offset += n as u64;
    }
    // Force the ZIP reader through its final size and CRC check.
    ensure!(
        reader.read(&mut [0])? == 0,
        "Nesúhlasí veľkosť záznamu ROMES."
    );
    Ok((header.context("SQC neobsahuje záznam ROMES.")?, scanner))
}

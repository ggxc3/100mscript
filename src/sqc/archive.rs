//! Read one recording in place. The SQLite overview in the nested SQZ rounds
//! several radio fields. Only the RSCMD stream carries the original precision.
use super::*;
use std::io::{BufReader, Read};

pub(super) const LTE: u16 = 8013;
pub(super) const NR: u16 = 8025;
pub(super) const GPS: u16 = 1000;

pub(super) struct Header {
    pub start: i64,
    devices: Vec<u16>,
}
impl Header {
    fn parse(block: Block<'_>) -> Result<Self> {
        ensure!(
            block.u32(0)? == 0xaffe && block.u32(8)? == 0x900f0514 && block.u32(12)? == 0x9655c121,
            "Nepodporovaná verzia záznamu ROMES. Použite export CSV."
        );
        let count = block.count(24)?;
        ensure!(
            count <= 256 && block.count(16)? == count * 48,
            "Neznáma tabuľka zariadení ROMES."
        );
        let mut devices = Vec::new();
        for i in 0..count {
            let at = 28 + i * 48;
            ensure!(block.u32(at)? == 48, "Neznámy formát zariadenia ROMES.");
            devices.push(block.u16(at + 8)?);
        }
        let offset = block
            .len()
            .checked_sub(184)
            .context("Chýba čas začiatku SQC.")?;
        ensure!(
            offset >= 28 + count * 48,
            "Neúplná hlavička zariadení ROMES."
        );
        let clock = |i| -> Result<i8> { Ok(block.u16(offset + i)?.try_into()?) };
        let ms = block.u16(offset + 14)?;
        ensure!(ms < 1000, "Neplatné milisekundy v hlavičke SQC.");
        // SYSTEMTIME at the end of the header is UTC. The device's CSV
        // exports use local Date/Time, which we derive with the app's zone.
        let start = jiff::civil::DateTime::new(
            block.u16(offset)?.try_into()?,
            clock(2)?,
            clock(6)?,
            clock(8)?,
            clock(10)?,
            clock(12)?,
            i32::from(ms) * 1_000_000,
        )?
        .in_tz("UTC")?
        .timestamp()
        .as_millisecond();
        Ok(Self { start, devices })
    }
    pub fn supports(&self, stream: SqcStream) -> bool {
        self.devices.contains(&stream.device())
    }
    pub fn validate(&self, stream: SqcStream) -> Result<()> {
        ensure!(
            self.supports(stream),
            "V SQC chýba skener {}. Vyberte inú technológiu alebo meranie.",
            stream.label()
        );
        for device in [GPS, stream.device()] {
            ensure!(
                self.devices.iter().filter(|&&id| id == device).count() == 1,
                "SQC musí obsahovať jeden GPS prijímač a jeden skener {}. Pri inej zostave použite CSV.",
                stream.label()
            );
        }
        Ok(())
    }
}

#[derive(Copy, Clone)]
pub(super) struct Block<'a>(pub &'a [u8]);
impl Block<'_> {
    pub fn len(self) -> usize {
        self.0.len()
    }
    fn bytes<const N: usize>(self, at: usize) -> Result<[u8; N]> {
        self.0
            .get(at..)
            .and_then(|b| b.first_chunk::<N>())
            .copied()
            .context("Neúplný blok ROMES.")
    }
    pub fn byte(self, at: usize) -> Result<u8> {
        Ok(self.bytes::<1>(at)?[0])
    }
    pub fn u16(self, at: usize) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes(at)?))
    }
    pub fn i16(self, at: usize) -> Result<i16> {
        Ok(i16::from_le_bytes(self.bytes(at)?))
    }
    pub fn u32(self, at: usize) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(at)?))
    }
    pub fn f64(self, at: usize) -> Result<f64> {
        Ok(f64::from_le_bytes(self.bytes(at)?))
    }
    // Reject invalid counts before multiplying them, allocating or looping.
    pub fn count(self, at: usize) -> Result<usize> {
        let n = self.u32(at)? as usize;
        ensure!(n <= self.len(), "Neplatná dĺžka v zázname ROMES.");
        Ok(n)
    }
    pub fn array(self, pos: usize, n: usize, stride: usize) -> Result<()> {
        ensure!(
            pos <= self.len() && n <= (self.len() - pos) / stride,
            "Neúplná tabuľka v zázname ROMES."
        );
        Ok(())
    }
}

pub(super) fn scan(
    path: &str,
    preview: bool,
    stream: Option<SqcStream>,
    report: &dyn Fn(f64) -> Result<()>,
    mut visit: impl FnMut(Block<'_>, u64) -> Result<()>,
) -> Result<Header> {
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
        let n = Block(&prefix).u32(4)? as usize;
        ensure!(
            Block(&prefix).u16(0)? == 0xaffe
                && (16..=16 * 1024 * 1024).contains(&n)
                && n.is_multiple_of(4)
                && n as u64 <= size - offset,
            "Neplatný blok ROMES na pozícii {offset}."
        );
        data.resize(n, 0);
        data[..8].copy_from_slice(&prefix);
        reader
            .read_exact(&mut data[8..])
            .context("Neúplný obsah záznamu SQC.")?;
        let block = Block(&data);
        ensure!(
            block.count(n - 4)? == n,
            "Nesúhlasí dĺžka bloku ROMES na pozícii {offset}."
        );
        if offset == 0 {
            let info =
                Header::parse(block).context("Neplatná alebo nepodporovaná hlavička ROMES.")?;
            if let Some(s) = stream {
                info.validate(s)?;
            }
            if preview {
                return Ok(info);
            }
            header = Some(info);
        } else {
            let slot = block.u16(2)? as usize;
            if slot != 0 {
                let info = header.as_ref().context("Chýba hlavička SQC.")?;
                ensure!(
                    info.devices.get(slot - 1) == Some(&block.u16(8)?),
                    "Neznáme zariadenie ROMES na pozícii {offset}."
                );
                visit(block, offset).with_context(|| format!("Blok ROMES na pozícii {offset}"))?;
            }
        }
        offset += n as u64;
    }
    // Force the ZIP reader through its final size and CRC check.
    ensure!(
        reader.read(&mut [0])? == 0,
        "Nesúhlasí veľkosť záznamu ROMES."
    );
    header.context("SQC neobsahuje záznam ROMES.")
}

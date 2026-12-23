//! Direct import of the ROMES LTE / NR scanner layout. Keep the vendor
//! format at the input boundary: filters, maps and calculations see the same
//! columns as on CSV input. No side files or instrument software required.
use super::{FrequencyInput, Schema, Technology, local_fields, record::Record};
use anyhow::{Context, Result, bail, ensure};
use std::{collections::HashMap, fs, path::Path};

mod archive;
mod lte;
mod nr;
mod output;
#[cfg(test)]
mod tests;
use archive::{Block, GPS, LTE, NR};

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy, serde::Deserialize, serde::Serialize)]
pub enum SqcStream {
    #[default]
    #[serde(rename = "lte")]
    Lte,
    #[serde(rename = "5g")]
    Nr,
}
impl SqcStream {
    pub fn technology(self) -> Technology {
        match self {
            Self::Lte => Technology::Lte,
            Self::Nr => Technology::Sa,
        }
    }
    fn device(self) -> u16 {
        match self {
            Self::Lte => LTE,
            Self::Nr => NR,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Lte => "LTE",
            Self::Nr => "5G NR",
        }
    }
}
pub fn is_sqc(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("sqc"))
}

impl FrequencyInput {
    /// Create a physical-frequency input for one scanner returned by preview_sqc.
    pub fn from_sqc(path: &str, schema: &Schema) -> Self {
        Self {
            file_path: path.into(),
            technology: schema.technology.clone(),
            frequency_column: if schema.technology == "lte" {
                "Frequency"
            } else {
                "SSRef"
            }
            .into(),
            plmn_column: String::new(),
        }
    }
}

pub fn preview_sqc(path: &str) -> Result<Vec<Schema>> {
    let info = archive::scan(path, true, None, &|_| Ok(()), |_, _| Ok(()))
        .with_context(|| path.to_owned())?;
    let mut schemas = Vec::new();
    for stream in [SqcStream::Lte, SqcStream::Nr] {
        if info.supports(stream) {
            info.validate(stream)?;
            schemas.push(output::schema(stream, info.start)?);
        }
    }
    ensure!(
        !schemas.is_empty(),
        "V SQC chýba podporovaný skener LTE alebo 5G NR."
    );
    Ok(schemas)
}

// RSCMD packet order can differ from measurement time. The position in
// the stream breaks ties (notably for interpolated fixes in tunnels).
type Moment = (u32, u64);
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Cell {
    hz: u64,
    pci: u16,
    id: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Network {
    mcc: u16,
    mnc: u16,
    area: u32,
    cid: u64,
    extra: Option<(u16, u16)>,
}
struct Fix {
    at: Moment,
    lat: f64,
    lon: f64,
    altitude: f64,
    speed: f64,
}
#[derive(Default)]
struct ContextData {
    gps: Vec<Fix>,
    networks: HashMap<Cell, Network>,
    indications: HashMap<Cell, Vec<(Moment, bool)>>,
}
impl ContextData {
    fn fix(&self, at: Moment) -> Option<&Fix> {
        let n = self.gps.partition_point(|g| g.at <= at);
        n.checked_sub(1).map(|i| &self.gps[i])
    }
    fn gps(&mut self, b: Block, pos: u64, kind: u16) -> Result<()> {
        let speed = match kind {
            0x4043 => return Ok(()), // receiver configuration
            0x2937 => 140,
            0x0817 => 108, // interpolated fix already present in ROMES
            _ => bail!("Nepodporovaný záznam GPS {kind:#x}. Použite CSV."),
        };
        self.gps.push(Fix {
            at: (b.u32(16)?, pos),
            lat: b.f64(20)?,
            lon: b.f64(28)?,
            altitude: b.f64(36)?,
            speed: b.f64(speed)?,
        });
        Ok(())
    }
    fn system_info(&mut self, b: Block, at: Moment, hz: u64, nr: bool) -> Result<()> {
        let kind = b.u32(if nr { 108 } else { 120 })?;
        if matches!((nr, kind), (true, 20) | (false, 10)) {
            return Ok(());
        } // MIB
        let start = if nr { 128 } else { 140 };
        let p = (start + b.count(start - 4)?).next_multiple_of(8);
        let id = b.u32(40)?;
        ensure!(
            b.u32(p)? == id,
            "Nesúhlasí bunka v systémovej správe ROMES."
        );
        let key = Cell {
            hz,
            pci: b.u16(if nr { 64 } else { 56 })?,
            id: if nr { id / 64 } else { id },
        };
        if !nr {
            // ROMES exports the time-dependent indication on SIB2 (12)
            // and clears it on a type-205 update. SIB1 alone says nothing.
            let flag = match kind {
                12 => match b.byte(69)? {
                    0 => Some(false),
                    1 => Some(true),
                    _ => None,
                },
                205 => Some(false),
                11 | 15 => None,
                _ => bail!("Nepodporovaná systémová správa LTE {kind}."),
            };
            if let Some(value) = flag {
                self.indications.entry(key).or_default().push((at, value));
            }
        }
        let mcc = b.u16(p + 8)?;
        let mnc = b.u16(p + 10)?;
        if mcc == u16::MAX && mnc == u16::MAX {
            return Ok(());
        }
        ensure!(
            (1..=999).contains(&mcc) && mnc <= 999,
            "Neplatné MCC alebo MNC v SQC."
        );
        let mut cid = u64::from(b.u32(p + 12)?);
        let extra = if nr {
            ensure!(
                matches!(kind, 21 | 24 | 25),
                "Nepodporovaná systémová správa 5G {kind}."
            );
            cid |= u64::from(b.u32(p + 16)?) << 32;
            match b.len() - p {
                88 => None,
                144 if b.u32(p + 40)? == 2 => Some((b.u16(p + 72)?, b.u16(p + 74)?)),
                _ => bail!("Nepodporovaný zoznam PLMN v SQC. Použite export 5G CSV."),
            }
        } else {
            None
        };
        let area = b.u32(p + if nr { 20 } else { 16 })?;
        let network = Network {
            mcc,
            mnc,
            area,
            cid,
            extra,
        };
        // The scanner can decode SIB1 much later than the first cell sample.
        // Never carry an identity between recording files or across reused PCIs.
        if let Some(old) = self.networks.insert(key, network) {
            ensure!(
                old == network,
                "Rozporné údaje o sieti pri PCI {}. Použite CSV.",
                key.pci
            );
        }
        Ok(())
    }
}

fn channels(block: Block) -> Result<Vec<u64>> {
    let n = block.count(40)?;
    block.array(72, n, 256)?;
    (0..n)
        .map(|i| {
            let hz = block.f64(72 + i * 256)?;
            ensure!(
                (1.0..=100_000_000_000.0).contains(&hz) && (hz - hz.round()).abs() < 0.001,
                "Neplatná frekvencia skenera ROMES."
            );
            Ok(hz.round() as u64)
        })
        .collect()
}

// The export iterates 17 buckets and puts the newest scanner identity
// first within a bucket. This also fixes the order of samples tied in time.
fn bucket(id: u32) -> u32 {
    (id % 17) * 11 % 17
}

pub(super) fn read(
    path: &str,
    technology: Technology,
    preview: bool,
    report: &dyn Fn(f64) -> Result<()>,
    emit: impl FnMut(Record, i64),
) -> Result<Schema> {
    let stream = match technology {
        Technology::Gsm => {
            bail!("SQC sa dá načítať pre LTE a 5G NR. Pre GSM vyberte samostatné meranie CSV.")
        }
        Technology::Lte => SqcStream::Lte,
        Technology::Sa | Technology::Nsa => SqcStream::Nr,
    };
    let mut context = ContextData::default();
    let mut freq = Vec::new();
    let mut lte = lte::Scans::default();
    let mut nr = nr::Scans::default();
    let info = archive::scan(path, preview, Some(stream), report, |b, pos| {
        let dev = b.u16(8)?;
        let kind = b.u16(10)?;
        if dev == GPS {
            return context.gps(b, pos, kind);
        }
        if dev != stream.device() {
            return Ok(());
        }
        match (dev, kind) {
            (LTE, 0x407) | (NR, 7) => {
                freq = channels(b)?;
                return Ok(());
            }
            (LTE, 3) | (NR, 3 | 0x403 | 0x8002) => return Ok(()), // scanner status
            _ => {}
        }
        let at = (b.u32(if dev == LTE { 20 } else { 16 })?, pos);
        let hz = *freq
            .get(b.u32(24)? as usize)
            .context("Chýba frekvencia kanála ROMES.")?;
        match (dev, kind) {
            (LTE, 0x884b) | (NR, 0x080b) => context.system_info(b, at, hz, dev == NR)?,
            (LTE, _) => lte.push(b, at, hz, kind)?,
            (NR, _) => nr.push(b, at, hz, kind)?,
            _ => unreachable!(),
        }
        Ok(())
    })?;
    let schema = output::schema(stream, info.start)?;
    if preview {
        return Ok(schema);
    }
    ensure!(!context.gps.is_empty(), "V SQC sa nenašli GPS záznamy.");
    context.gps.sort_unstable_by_key(|g| g.at);
    for values in context.indications.values_mut() {
        values.sort_unstable_by_key(|x| x.0);
    }
    let mut writer = output::Writer::new(info.start, &context, emit);
    match stream {
        SqcStream::Lte => lte.finish(&mut writer, report)?,
        SqcStream::Nr => nr.finish(&mut writer, report)?,
    }
    ensure!(
        writer.rows > 0,
        "SQC neobsahuje merania {}.",
        stream.label()
    );
    report(1.)?;
    Ok(schema)
}

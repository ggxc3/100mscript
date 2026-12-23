use super::*;

// 3GPP TS 36.101 §5.7.3, the downlink bands used by this scanner profile.
// An unsupported band must not silently turn into a different filter key.
pub(super) fn earfcn(hz: u64) -> Result<u64> {
    let (low, offset) = match hz {
        758_000_000..791_000_000 => (758, 9210), // B28 below the B20 allocation
        791_000_000..821_000_000 => (791, 6150), // B20
        925_000_000..960_000_000 => (925, 3450), // B8
        1_805_000_000..1_880_000_000 => (1805, 1200), // B3
        2_110_000_000..2_170_000_000 => (2110, 0), // B1
        2_620_000_000..2_690_000_000 => (2620, 2750), // B7
        3_400_000_000..3_600_000_000 => (3400, 41590), // B42
        3_600_000_000..3_800_000_000 => (3600, 43590), // B43
        _ => bail!("Nerozpoznané pásmo LTE pri {hz} Hz. Použite CSV s EARFCN."),
    };
    ensure!(
        hz.is_multiple_of(100_000),
        "Frekvencia LTE {hz} Hz neleží na rastri EARFCN."
    );
    Ok(offset + (hz - low * 1_000_000) / 100_000)
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Signal {
    pub rsrp: Option<i16>,
    pub rsrq: Option<i16>,
    pub power: Option<i16>,
    pub sinr: Option<i16>,
}

fn average(block: Block, start: usize, n: usize) -> Result<Option<i16>> {
    if n == 0 {
        return Ok(None);
    }
    let mut total = 0.;
    for i in 0..n {
        let v = block.i16(start + i * 8)?;
        if v == i16::MAX {
            return Ok(None);
        }
        if n == 1 {
            return Ok(Some(v));
        }
        // Values are centi-dB. ROMES averages in the linear domain.
        total += 10_f64.powf(f64::from(v) / 1000.);
    }
    Ok(Some(((total / n as f64).log10() * 1000.).round() as i16))
}

#[derive(Clone, Copy)]
enum Update {
    Measurement(Signal),
    Ports(u16),
}
struct Scan {
    at: Moment,
    hz: u64,
    full: bool,
    cells: Vec<(Cell, Update)>,
}
#[derive(Default)]
pub(super) struct Scans {
    scans: Vec<Scan>,
    rows: usize,
}

fn measurements(b: Block, hz: u64, cells: &mut Vec<(Cell, Update)>) -> Result<()> {
    ensure!(
        b.u32(12)? == 0x30021 && b.u32(16)? == 0x4000111,
        "Neznáma verzia záznamu LTE."
    );
    let head = 32 + b.count(32)?.next_multiple_of(8);
    let count = b.count(head + 8)?;
    ensure!(count <= 504, "Neplatný počet LTE buniek.");
    b.array(head + 16, count, 96)?;
    let pilots = head + 16 + 96 * count;
    let length = b.count(pilots)?;
    b.array(pilots + 8, length, 8)?;
    for i in 0..count {
        let x = head + 16 + i * 96;
        let pci = b.u32(x)?;
        ensure!(pci <= 503, "Neplatné LTE PCI {pci}.");
        let cell = Cell {
            hz,
            pci: pci as u16,
            id: b.u32(x + 20)?,
        };
        let index = b.count(x + 12)?;
        let n = b.count(x + 16)?;
        ensure!(
            index + n <= length && n <= 1024,
            "Neplatný rozsah pilotov LTE."
        );
        let value = |v| (v != 0 && v != i16::MAX).then_some(v);
        let signal = Signal {
            rsrp: value(b.i16(x + 44)?),
            rsrq: value(b.i16(x + 46)?),
            power: average(b, pilots + 12 + index * 8, n)?,
            sinr: average(b, pilots + 14 + index * 8, n)?,
        };
        cells.push((cell, Update::Measurement(signal)));
    }
    Ok(())
}

fn ports(b: Block, hz: u64, kind: u16, cells: &mut Vec<(Cell, Update)>) -> Result<()> {
    let mut p = 40;
    for mask in [0x1000, 0x2000] {
        if kind & mask != 0 {
            p += 8 + b.count(p)? * 24;
        }
    }
    p += 8 + b.count(p)? * 48;
    let count = b.count(p)?;
    b.array(p + 8, count, 64)?;
    ensure!(
        count <= 4096 && matches!(b.len() - (p + 8 + 64 * count), 8 | 28),
        "Neznámy formát anténnych portov LTE."
    );
    let mut seen = std::collections::HashSet::new();
    for i in 0..count {
        let x = p + 8 + i * 64;
        let cell = Cell {
            hz,
            pci: b.u16(x + 48)?,
            id: b.u32(x)?,
        };
        ensure!(cell.pci <= 503, "Neplatné LTE PCI {}.", cell.pci);
        if seen.insert(cell) {
            cells.push((cell, Update::Ports(b.u16(x + 6)?)));
        }
    }
    Ok(())
}

impl Scans {
    pub fn push(&mut self, b: Block, at: Moment, hz: u64, kind: u16) -> Result<()> {
        let mut cells = Vec::new();
        let full = match kind & !0x3000 {
            0x43db => {
                measurements(b, hz, &mut cells)?;
                true
            }
            0x004b => {
                ports(b, hz, kind, &mut cells)?;
                false
            }
            _ => bail!("Nepodporovaný typ merania LTE {kind:#x}. Použite CSV."),
        };
        self.rows += cells.len();
        ensure!(
            self.rows <= 5_000_000 && self.scans.len() < 2_000_000,
            "Záznam LTE je príliš veľký. Rozdeľte jazdu na kratšie časti."
        );
        cells.reverse();
        cells.sort_by_key(|(cell, _)| bucket(cell.id));
        self.scans.push(Scan {
            at,
            hz,
            full,
            cells,
        });
        Ok(())
    }

    pub fn finish(
        mut self,
        out: &mut output::Writer<impl FnMut(Record, i64)>,
        report: &dyn Fn(f64) -> Result<()>,
    ) -> Result<()> {
        self.scans.sort_unstable_by_key(|s| s.at);
        let mut known = HashMap::new();
        // Rarely the first port report precedes the cell scan by a millisecond.
        // ROMES supplies the cell's recorded reference levels but no pilot data.
        for scan in &self.scans {
            for &(cell, update) in &scan.cells {
                if let Update::Measurement(signal) = update {
                    known.insert(cell, (signal, None, 0));
                }
            }
        }
        let mut latest = HashMap::new();
        let mut previous = None;
        let count = self.scans.len();
        for (i, scan) in self.scans.into_iter().enumerate() {
            if i.is_multiple_of(512) {
                report(0.7 + 0.3 * i as f64 / count as f64)?;
            }
            // Even an empty full scan ends the preceding set of active cells.
            if scan.full {
                latest.insert(scan.hz, scan.at);
            }
            for (cell, update) in scan.cells {
                let (signal, last, bw) = known.entry(cell).or_default();
                match update {
                    Update::Measurement(value) => {
                        *signal = value;
                        *last = Some(scan.at);
                    }
                    Update::Ports(value) => *bw = value,
                }
                let mut value = *signal;
                let active = last.is_some() && last.as_ref() == latest.get(&scan.hz);
                let flag = if !active {
                    value.power = None;
                    value.sinr = None;
                    *bw = 0;
                    ""
                } else if let Some(events) = out.context.indications.get(&cell) {
                    let end = events.partition_point(|(at, _)| *at <= scan.at);
                    let idx = if end == 0 { events.len() - 1 } else { end - 1 };
                    if events[idx].1 { "yes" } else { "no" }
                } else {
                    "---"
                };
                // Adjacent identical full/port reports collapse in the export.
                let current = (scan.at.0, cell, value, *bw, flag);
                if previous != Some(current) {
                    out.lte(scan.at, cell, value, *bw, flag)?;
                    previous = Some(current);
                }
            }
        }
        Ok(())
    }
}

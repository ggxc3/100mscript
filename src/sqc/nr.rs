use super::*;

// TS 38.104 §5.4.2.1, global frequency raster (FR1).
pub(super) fn arfcn(hz: u64) -> Result<u64> {
    let (base, step, offset) = if hz < 3_000_000_000 {
        (0, 5_000, 0)
    } else {
        (3_000_000_000, 15_000, 600_000)
    };
    ensure!(
        hz < 7_125_000_000 && (hz - base).is_multiple_of(step),
        "Nepodporovaná frekvencia 5G NR {hz} Hz. Použite CSV s NR-ARFCN."
    );
    Ok(offset + (hz - base) / step)
}

#[derive(Clone, Copy)]
pub(super) struct Signal {
    pub sinr: i16,
    pub rsrp: i16,
    pub rsrq: i16,
    pub power: i16,
}
pub(super) type Signals = [Option<Signal>; 6];

#[derive(Default)]
struct Beam {
    order: Option<usize>,
    stamp: u32,
    pci: u16,
    ssb: u8,
    values: [Signals; 2],
}
struct Sample {
    at: Moment, // snapshot used to select the GPS fix
    ms: u32,    // individual beam time
    cell: Cell,
    ssb: u8,
    signals: Signals,
}
#[derive(Default)]
pub(super) struct Scans(Vec<Sample>);
impl Scans {
    pub fn push(&mut self, b: Block, at: Moment, hz: u64, kind: u16) -> Result<()> {
        let n = b.count(156)?;
        if matches!(kind, 0x48ab | 0x68ab) && n == 0 {
            return Ok(());
        }
        ensure!(
            matches!(kind, 0x48eb | 0x68eb) && n <= 8192,
            "Nepodporovaný typ merania 5G NR {kind:#x}. Použite CSV."
        );
        // The channel configuration contains SSRef, while the scan carries
        // the centre shifted by one subcarrier (240 subcarriers per block).
        ensure!(
            (b.f64(32)? + b.f64(40)? / 240. - hz as f64).abs() < 0.5,
            "SSRef v meraní nesúhlasí s frekvenciou skenera 5G."
        );
        b.array(160, n, 128)?;
        let pilots = 160 + n * 128;
        let signal_table = pilots + b.count(pilots)?.next_multiple_of(8);
        let length = b.count(signal_table)?;
        b.array(signal_table + 4, length, 32)?;
        let start = b.f64(80)?;
        let mut beams = HashMap::<u32, Beam>::new();
        for i in 0..n {
            let x = 160 + 128 * i;
            let id = b.u32(x)?;
            let beam = beams.entry(id).or_default();
            let component = match b.u16(x + 6)? {
                5 => 0, // SSS
                6 => 1, // DM_RS
                7 => 2, // PBCH
                4 => 3, // PSS
                9 => 4, // SSS_PBCH
                8 => 5, // SS_PBCH
                other => bail!("Neznámy signál 5G NR {other}. Použite CSV."),
            };
            // A repeated scanner identity in the same snapshot refers to
            // the first beam, not a second row with the same SSB.
            if beam.values[0][component].is_some() {
                continue;
            }
            if component == 0 {
                let elapsed = (b.f64(x + 16)? - start) * 1000.;
                ensure!((0.0..1000.).contains(&elapsed), "Neplatný čas lúča 5G.");
                beam.order = Some(i);
                beam.stamp =
                    at.0.checked_add(elapsed as u32)
                        .context("Čas lúča 5G je mimo rozsahu.")?;
                beam.pci = b.u16(x + 4)?;
                beam.ssb = b.byte(x + 44)?;
                ensure!(
                    beam.pci <= 1007 && beam.ssb < 64,
                    "Neplatné PCI alebo SSB v 5G."
                );
            }
            let j = b.count(x + 36)?;
            let next = if i + 1 == n {
                length
            } else {
                b.count(x + 128 + 36)?
            };
            ensure!(
                next <= length && next > j && matches!(next - j, 1 | 3),
                "Neplatný rozsah čiastkových meraní 5G."
            );
            let base = signal_table + 4 + 32 * j;
            // A three-entry group contains an aggregate and two 20 ms
            // samples. The last component has no following descriptor in
            // ROMES and is exported as an aggregate on the first row only.
            let paired = next - j == 3 && i + 1 < n;
            for (step, values) in
                beam.values
                    .iter_mut()
                    .enumerate()
                    .take(if paired { 2 } else { 1 })
            {
                let point = if paired { base + 32 * (step + 1) } else { base };
                values[component] = Some(Signal {
                    sinr: b.i16(point + 14)?,
                    rsrp: b.i16(point + 16)?,
                    rsrq: b.i16(base + 28)?,
                    power: b.i16(base + 12)?,
                });
            }
        }
        let mut ordered: Vec<_> = beams.into_iter().collect();
        ordered.sort_unstable_by_key(|(id, beam)| (bucket(*id), std::cmp::Reverse(beam.order)));
        for (id, beam) in ordered {
            ensure!(beam.order.is_some(), "Lúč 5G nemá meranie SSS.");
            for (step, signals) in beam.values.into_iter().enumerate() {
                if signals[0].is_none() {
                    continue;
                }
                let ms = beam
                    .stamp
                    .checked_add(step as u32 * 20)
                    .context("Čas 5G je mimo rozsahu.")?;
                let cell = Cell {
                    hz,
                    pci: beam.pci,
                    id: id / 64,
                };
                ensure!(
                    self.0.len() < 5_000_000,
                    "Príliš veľa meraní 5G. Rozdeľte jazdu na kratšie časti."
                );
                self.0.push(Sample {
                    at,
                    ms,
                    cell,
                    ssb: beam.ssb,
                    signals,
                });
            }
        }
        Ok(())
    }
    pub fn finish(
        mut self,
        out: &mut output::Writer<impl FnMut(Record, i64)>,
        report: &dyn Fn(f64) -> Result<()>,
    ) -> Result<()> {
        self.0.sort_by_key(|s| s.at);
        let count = self.0.len();
        for (i, s) in self.0.into_iter().enumerate() {
            if i.is_multiple_of(512) {
                report(0.7 + 0.3 * i as f64 / count as f64)?;
            }
            out.nr(s.at, s.ms, s.cell, s.ssb, s.signals)?;
        }
        Ok(())
    }
}

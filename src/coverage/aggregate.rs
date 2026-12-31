use super::*;
use geometry::{Sites, Stamp};
use radio::{Batch, Profile};
use std::collections::BTreeSet;

pub(super) const MISSING_POWER: f64 = -175.;
pub(super) const MISSING_QUALITY: f64 = -20.;
pub(super) const MISSING_GSM: f64 = -174.;
pub(super) const INDICATION: &str = "NR z LTE";

pub(super) fn reaches(power: f64, threshold: f64) -> bool {
    blood::reaches(power, threshold) != 0
}
pub(super) fn pack((a, b): Network) -> u32 {
    u32::from(a) * 1000 + u32::from(b)
}
pub(super) fn unpack(n: u32) -> Network {
    ((n / 1000) as u16, (n % 1000) as u16)
}

#[derive(Clone, Copy, Default)]
pub(super) struct Conditions {
    pub outside: bool,
    pub inside: bool,
}
impl Conditions {
    fn from_mask(mask: u8) -> Self {
        Self {
            outside: mask & 1 != 0,
            inside: mask & 2 != 0,
        }
    }
    fn mask(self) -> u8 {
        u8::from(self.outside) | (u8::from(self.inside) << 1)
    }
}
pub(super) struct Winner {
    pub stamp: Stamp,
    pub pci: Option<u16>,
    pub frequency: u64,
    pub hz: Option<f64>,
    pub power: f64,
    pub quality: Option<f64>,
    pub count: usize,
    pub nr: bool,
    pub anchor: Conditions,
    pub pass: Conditions,
    pub extra: Vec<Option<f64>>,
    indication: Conditions,
    flagged: bool,
}
pub(super) type Key = (Zone, Network);
pub(super) struct Survey<'a> {
    pub profile: Profile<'a>,
    pub paths: &'a [String],
    pub sites: Sites,
    pub operators: BTreeSet<Network>,
    pub winners: HashMap<Key, Winner>,
    pub power_names: Vec<String>,
    pub quality_names: Vec<String>,
    pub frequency_names: Vec<String>,
}

const CHUNK: usize = 4096;

fn configured_operators(c: &Config) -> Result<BTreeSet<Network>> {
    let custom = if c.add_custom_operators {
        c.custom_operators.as_slice()
    } else {
        &[]
    };
    let mut codes = ColumnNames::default();
    for op in custom {
        codes.push(&op.mcc);
        codes.push(&op.mnc);
    }
    let mut ids = vec![0; 4 + custom.len()];
    match blood::coverage_operators(&codes.data, &codes.ends, &mut ids) {
        -1 => bail!("Neplatné MCC"),
        -2 => bail!("Neplatné MNC"),
        0 => Ok(ids.into_iter().map(unpack).collect()),
        _ => bail!("Neplatný kód operátora."),
    }
}

impl<'a> Survey<'a> {
    /// An indication from qualified LTE is different from a direct 5G
    /// measurement and from the NR flag of the selected LTE winner alone.
    pub fn indication(&self, key: Key) -> Conditions {
        self.winners
            .get(&key)
            .map(|w| w.indication)
            .unwrap_or_default()
    }

    pub fn from_batch(
        c: &Config,
        profile: Profile<'a>,
        paths: &'a [String],
        batch: Batch,
        sites: Sites,
        lte: Option<&Self>,
        stop: &Cancellation,
    ) -> Result<Self> {
        let mut operators = configured_operators(c)?;
        let mut columns = batch
            .columns
            .iter()
            .flat_map(|c| c.extras)
            .collect::<Vec<_>>();
        let mut slots = [0; 12];
        let mut width = 0;
        let active = blood::extra_plan(
            profile.limits.technology,
            &mut columns,
            &mut slots,
            &mut width,
        ) as usize;
        let index = blood::Local::new(
            blood::coverage_open(&profile.limits, active as u64),
            blood::coverage_close,
        );
        let capacity = batch.ds.samples.len().min(CHUNK);
        let mut rows = vec![blood::RadioRow::default(); capacity];
        let mut extras = vec![f64::NAN; capacity * active];
        let mut groups = 0;
        for (page, chunk) in batch.ds.samples.chunks(CHUNK).enumerate() {
            stop.check()?;
            for (i, s) in chunk.iter().enumerate() {
                let d = &batch.data[s.datum];
                if active != 0 {
                    let r = &batch.ds.table.rows[s.index];
                    let base = 14 * r.source;
                    r.data.fields(|text, ends, wide| {
                        blood::extra(
                            text,
                            ends,
                            wide,
                            &columns[base..base + active],
                            &mut extras[i * active..(i + 1) * active],
                        )
                    });
                }
                let previous = lte.and_then(|l| l.winners.get(&(s.zone, d.network)));
                rows[i] = blood::RadioRow {
                    sample: (page * CHUNK + i) as u64,
                    x: s.zone.0,
                    y: s.zone.1,
                    network: pack(d.network),
                    pci: d.pci.map_or(0, |p| u32::from(p) + 1),
                    frequency: d.frequency,
                    power: s.rsrp,
                    quality: s.sinr.unwrap_or(f64::NAN),
                    nr: d.nr.into(),
                    indication: previous.map_or(0, |w| w.indication.mask()),
                    flag: previous.is_some_and(|w| w.flagged).into(),
                    ..Default::default()
                };
            }
            groups = blood::coverage_push(
                index.handle(),
                &rows[..chunk.len()],
                &extras[..chunk.len() * active],
            );
        }
        for start in (0..groups).step_by(CHUNK) {
            stop.check()?;
            let end = (start + CHUNK as u64).min(groups);
            ensure!(
                blood::coverage_decide(index.handle(), start, end) != 0,
                "Neplatný priemer meraní."
            );
        }
        let mut winners = HashMap::new();
        for start in (0..groups).step_by(CHUNK) {
            stop.check()?;
            let count =
                blood::coverage_emit(index.handle(), start, &mut rows, &mut extras) as usize;
            for (i, v) in rows[..count].iter().enumerate() {
                let sample = &batch.ds.samples[v.sample as usize];
                let datum = &batch.data[sample.datum];
                let key = (sample.zone, datum.network);
                operators.insert(datum.network);
                let mut other = vec![None; width as usize];
                for (j, &k) in slots[..active].iter().enumerate() {
                    let x = extras[i * active + j];
                    other[k as usize] = (!x.is_nan()).then_some(x);
                }
                winners.insert(
                    key,
                    Winner {
                        stamp: Stamp::from(&batch, sample),
                        count: v.count as usize,
                        power: v.power,
                        quality: v.quality.is_finite().then_some(v.quality),
                        pci: datum.pci,
                        frequency: datum.frequency,
                        hz: datum.hz,
                        nr: v.nr != 0,
                        anchor: Conditions::from_mask(v.anchor),
                        pass: Conditions::from_mask(v.pass),
                        extra: other,
                        indication: Conditions::from_mask(v.indication),
                        flagged: v.flag != 0,
                    },
                );
            }
        }
        drop(index);
        let names = |key| {
            batch
                .columns
                .iter()
                .zip(&batch.ds.table.schemas)
                .map(|(col, s)| {
                    s.columns
                        .get(col.map.index(key))
                        .cloned()
                        .unwrap_or_default()
                })
                .collect()
        };
        Ok(Self {
            profile,
            paths,
            sites,
            operators,
            winners,
            power_names: names("rsrp"),
            quality_names: names("sinr"),
            frequency_names: names("frequency"),
        })
    }

    /// Fold *finished decisions*, never power, SINR, NR flags or anchors.
    /// Two operators passing the same cell still cover its residents once.
    /// Keep a single measured operator for the detailed CSV and map.
    /// The separate "NR z LTE" indicator has no radio measurement of its own.
    pub fn selection(&self, zone: Zone, indication: bool) -> (Availability, Option<Network>) {
        let mut local = [blood::RadioRow::default(); 4];
        let mut extended;
        let rows = if self.operators.len() <= local.len() {
            &mut local[..]
        } else {
            extended = vec![blood::RadioRow::default(); self.operators.len()];
            extended.as_mut_slice()
        };
        let mut nrows = 0;
        for &n in &self.operators {
            if let Some(w) = self.winners.get(&(zone, n)) {
                rows[nrows] = blood::RadioRow {
                    network: pack(n),
                    pass: w.pass.mask(),
                    indication: w.indication.mask(),
                    power: w.power,
                    count: w.count as u64,
                    frequency: w.frequency,
                    pci: w.pci.map_or(0, |p| u32::from(p) + 1),
                    ..Default::default()
                };
                nrows += 1;
            }
        }
        let mut selected = blood::Selection::default();
        blood::selection(&rows[..nrows], indication.into(), &mut selected);
        (
            Availability {
                measured: selected.measured as usize,
                outside: selected.outside as usize,
                inside: selected.inside as usize,
            },
            (selected.network != 0).then(|| unpack(selected.network)),
        )
    }

    pub fn stats(
        &self,
        indication: bool,
        grid: Option<&grid::Grid>,
        out: &mut Summary,
        stop: &Cancellation,
    ) -> Result<()> {
        let label = if indication {
            INDICATION
        } else {
            self.profile.tech.label()
        };
        let n = self.operators.len();
        let mut towns = BTreeMap::<&str, usize>::new();
        let mut totals = vec![blood::Totals::default(); n + 1];
        // Restrict the dense table to one cancellable chunk, even for
        // national grids with hundreds of thousands of cells.
        let mut flags = vec![];
        let mut population = vec![];
        let mut codes = vec![];
        for (i, (&zone, site)) in self.sites.iter().enumerate() {
            population.push(site.cell.map_or(0, |c| u64::from(c.residents)));
            codes.push(if let (Some(grid), Some(cell)) = (grid, site.cell) {
                let code = grid.labels(cell)[1].trim();
                let next = towns.len();
                *towns.entry(code).or_insert(next) as u64
            } else {
                u64::MAX
            });
            for &network in &self.operators {
                let key = (zone, network);
                flags.push(
                    self.winners
                        .get(&key)
                        .map_or(0, |w| w.pass.mask() | 4 | (w.indication.mask() << 3)),
                );
            }
            if codes.len() == 4096 || i + 1 == self.sites.len() {
                stop.check()?;
                totals.resize(n + 1 + towns.len(), Default::default());
                blood::statistics(
                    n as u64,
                    indication.into(),
                    &codes,
                    &population,
                    &flags,
                    &mut totals,
                );
                flags.clear();
                codes.clear();
                population.clear();
            }
        }
        blood::statistics_finish(&mut totals);
        let result = |i: usize| {
            let v = totals[i];
            CoverageTotals {
                technology: label.into(),
                zones: v.zones as usize,
                missing: v.missing as usize,
                outside: v.outside as usize,
                inside: v.inside as usize,
                residents: v.people,
                residents_outside: v.outside_people,
                residents_inside: v.inside_people,
                outside_percent: v.pct_out,
                inside_percent: v.pct_in,
                residents_outside_percent: (v.people > 0).then_some(v.pct_out_people),
                residents_inside_percent: (v.people > 0).then_some(v.pct_in_people),
            }
        };
        for (i, &(mcc, mnc)) in self.operators.iter().enumerate() {
            out.coverage_stats.push(CoverageStats {
                mcc,
                mnc,
                totals: result(i),
            });
        }
        out.overall_coverage.push(result(n));
        if towns.keys().any(|k| !k.is_empty()) {
            for (code, i) in towns {
                out.municipal_coverage.push(MunicipalCoverage {
                    code: code.to_owned(),
                    totals: result(n + 1 + i),
                });
            }
        }
        Ok(())
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Availability {
    pub measured: usize,
    pub outside: usize,
    pub inside: usize,
}

#[test]
fn three_pages_preserve_the_first_sample_and_a_nonwinning_lte_indication() {
    // The strongest LTE group has no NR indication. The weaker qualified
    // group does, and a later sample completes the winning group's mean.
    let limits = blood::Thresholds {
        technology: Technology::Lte.wire(),
        quality: f64::NAN,
        outside: -100.,
        inside: -90.,
        prefer: 1,
        ..Default::default()
    };
    let state = blood::Local::new(blood::coverage_open(&limits, 1), blood::coverage_close);
    let first = blood::RadioRow {
        network: 231003,
        pci: 2,
        frequency: 2400,
        power: -90.,
        quality: f64::NAN,
        ..Default::default()
    };
    let mut rows = (0..CHUNK)
        .map(|i| blood::RadioRow {
            x: i as i64,
            sample: i as u64,
            ..first
        })
        .collect::<Vec<_>>();
    let mut extra = vec![5.; CHUNK];
    assert_eq!(
        blood::coverage_push(state.handle(), &rows, &extra),
        CHUNK as u64
    );
    let next = CHUNK as u64;
    let weak = blood::RadioRow {
        sample: next,
        frequency: 2200,
        power: -99.,
        nr: 1,
        ..first
    };
    let later = blood::RadioRow {
        sample: next + 1,
        power: -80.,
        ..first
    };
    assert_eq!(
        blood::coverage_push(state.handle(), &[weak], &[7.]),
        next + 1
    );
    assert_eq!(
        blood::coverage_push(state.handle(), &[later], &[9.]),
        next + 1
    );
    assert_eq!(blood::coverage_decide(state.handle(), 0, next), 1);
    assert_eq!(blood::coverage_decide(state.handle(), next, next + 1), 1);
    assert_eq!(
        blood::coverage_emit(state.handle(), 0, &mut rows, &mut extra),
        next
    );
    let w = rows[0];
    assert_eq!(
        (w.sample, w.count, w.power, w.frequency),
        (0, 2, -85., 2400)
    );
    assert_eq!((w.pass, w.nr, w.indication, w.flag), (3, 0, 1, 1));
    assert_eq!(extra[0], 7.);
    assert_eq!(
        blood::coverage_emit(state.handle(), next, &mut rows, &mut extra),
        0
    );
}

#[test]
fn configured_operators_keep_the_four_expected_plmns_and_strict_ids() {
    let mut c = Config::default();
    let default = BTreeSet::from([(231, 1), (231, 2), (231, 3), (231, 6)]);
    assert_eq!(configured_operators(&c).unwrap(), default);
    c.custom_operators.push(CustomOperator {
        mcc: "+00231".into(),
        mnc: "0003".into(),
        pci: String::new(),
    });
    c.add_custom_operators = true;
    assert_eq!(configured_operators(&c).unwrap(), default);
    for value in ["-3", " 3", "3.0", "999999", "1000", ""] {
        c.custom_operators[0].mnc = value.to_string();
        assert!(configured_operators(&c).is_err());
    }
    c.add_custom_operators = false;
    assert_eq!(configured_operators(&c).unwrap(), default);
}

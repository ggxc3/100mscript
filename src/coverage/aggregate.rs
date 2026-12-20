use super::*;
use geometry::{Sites, Stamp};
use radio::{Batch, Profile};
use std::collections::BTreeSet;

pub(super) const MISSING_POWER: f64 = -175.;
pub(super) const MISSING_QUALITY: f64 = -20.;
pub(super) const MISSING_GSM: f64 = -174.;
pub(super) const INDICATION: &str = "NR z LTE";

#[derive(Default)]
struct Average {
    sum: f64,
    correction: f64,
    count: usize,
}
impl Average {
    fn add(&mut self, value: Option<f64>) {
        if let Some(v) = value {
            // Compensated sum for long drives and repeated visits.
            let term = v - self.correction;
            let next = self.sum + term;
            self.correction = (next - self.sum) - term;
            self.sum = next;
            self.count += 1;
        }
    }
    fn value(&self) -> Option<f64> {
        (self.count > 0).then(|| {
            let scaled = self.sum / self.count as f64 * 100.;
            // Decimal halves such as (-111.85 - 111.86) / 2 can land
            // one binary rounding step below the half. Round away from
            // zero only at the half, without rounding individual samples.
            let half = scaled.abs().trunc() + 0.5;
            let rounded = if (scaled.abs() - half).abs() <= 2. * f64::EPSILON * scaled.abs() {
                half.round().copysign(scaled)
            } else {
                scaled.round()
            };
            if rounded == 0. { 0. } else { rounded / 100. }
        })
    }
}
pub(super) fn reaches(power: f64, threshold: f64) -> bool {
    // At most two corrections were added to the threshold. Decimal
    // equality (e.g. -110 + 0.01 + 0.01 == -109.98) must still pass.
    power >= threshold || threshold - power <= 2. * f64::EPSILON * threshold.abs().max(power.abs())
}
#[derive(Default)]
struct Group {
    first: usize,
    power: Average,
    quality: Average,
    nr: bool,
    extra: Vec<Average>,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Conditions {
    pub outside: bool,
    pub inside: bool,
}
impl Conditions {
    fn both(yes: bool) -> Self {
        Self {
            outside: yes,
            inside: yes,
        }
    }
    fn and(self, other: Self) -> Self {
        Self {
            outside: self.outside && other.outside,
            inside: self.inside && other.inside,
        }
    }
    fn include(&mut self, other: Self) {
        self.outside |= other.outside;
        self.inside |= other.inside;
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
}
impl Winner {
    fn better_than(&self, other: &Self, prefer_passing: bool) -> bool {
        (prefer_passing && self.pass.outside)
            .cmp(&(prefer_passing && other.pass.outside))
            .then_with(|| self.power.total_cmp(&other.power))
            .then_with(|| self.count.cmp(&other.count))
            .then_with(|| other.frequency.cmp(&self.frequency))
            .then_with(|| other.pci.cmp(&self.pci))
            .is_gt()
    }
}
pub(super) type Key = (Zone, Network);
pub(super) struct Survey<'a> {
    pub profile: Profile<'a>,
    pub paths: &'a [String],
    pub sites: Sites,
    pub operators: BTreeSet<Network>,
    pub winners: HashMap<Key, Winner>,
    anchors: HashMap<Key, Conditions>,
    flags: HashSet<Key>,
    pub power_names: Vec<String>,
    pub quality_names: Vec<String>,
    pub frequency_names: Vec<String>,
}

impl<'a> Survey<'a> {
    /// An indication from qualified LTE is different from a direct 5G
    /// measurement and from the NR flag of the selected LTE winner alone.
    pub fn indication(&self, key: Key) -> Conditions {
        self.anchors.get(&key).copied().unwrap_or_default()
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
        let tech = profile.tech;
        let mut groups = HashMap::<_, Group>::new();
        let mut operators = BTreeSet::from([(231, 1), (231, 2), (231, 3), (231, 6)]);
        if c.add_custom_operators {
            for op in &c.custom_operators {
                let key = (
                    op.mcc.parse::<u16>().context("Neplatné MCC")?,
                    op.mnc.parse::<u16>().context("Neplatné MNC")?,
                );
                ensure!(
                    (1..=999).contains(&key.0) && key.1 <= 999,
                    "Neplatný kód operátora."
                );
                operators.insert(key);
            }
        }
        let mut flags = HashSet::new();
        for (i, s) in batch.ds.samples.iter().enumerate() {
            if i.is_multiple_of(4096) {
                stop.check()?;
            }
            let d = &batch.data[s.datum];
            operators.insert(d.network);
            let r = &batch.ds.table.rows[s.index];
            let cols = &batch.columns[r.source];
            let extra: &[usize] = match tech {
                Technology::Gsm => &cols.powers,
                Technology::Sa | Technology::Nsa => &cols.other,
                Technology::Lte => &[],
            };
            let key = (s.zone, d.network);
            if d.nr {
                flags.insert(key);
            }
            let g = groups
                .entry((key, d.frequency, d.pci))
                .or_insert_with(|| Group {
                    first: i,
                    extra: (0..extra.len()).map(|_| Average::default()).collect(),
                    ..Group::default()
                });
            g.power.add(Some(s.rsrp));
            g.quality.add(s.sinr);
            g.nr |= d.nr;
            for (avg, &index) in g.extra.iter_mut().zip(extra) {
                avg.add(number(r.get(index)));
            }
        }
        let prefer = c.task() != Mode::Points || c.coverage.point_prefer_passing;
        let mut winners = HashMap::<Key, Winner>::new();
        let mut anchors = HashMap::<Key, Conditions>::new();
        for (i, ((key, frequency, pci), g)) in groups.into_iter().enumerate() {
            if i.is_multiple_of(4096) {
                stop.check()?;
            }
            let power = g.power.value().context("Chýba priemer výkonu.")?;
            let quality = g.quality.value();
            ensure!(
                power.is_finite() && quality.is_none_or(f64::is_finite),
                "Neplatný priemer meraní."
            );
            let good = profile
                .quality
                .is_none_or(|q| quality.is_some_and(|v| v >= q));
            let radio = Conditions {
                outside: good && reaches(power, profile.outside),
                inside: good && reaches(power, profile.inside),
            };
            // An LTE cell must pass on its own and have at least one NR flag
            // in that same group. Do not combine a strong cell with another
            // weak cell's flag. A non-winning LTE cell can also be the anchor.
            if tech == Technology::Lte && g.nr {
                anchors.entry(key).or_default().include(radio);
            }
            let mut nr = g.nr;
            let anchor = if tech != Technology::Nsa {
                Conditions::both(true)
            } else {
                match c.task() {
                    Mode::Coverage => Conditions::both(nr),
                    Mode::Points => {
                        nr = lte.is_some_and(|l| l.flags.contains(&key));
                        Conditions::both(nr)
                    }
                    Mode::Area => {
                        nr = lte.is_some_and(|l| l.flags.contains(&key));
                        lte.map(|l| l.indication(key)).unwrap_or_default()
                    }
                    _ => unreachable!(),
                }
            };
            let sample = &batch.ds.samples[g.first];
            let candidate = Winner {
                count: g.power.count,
                stamp: Stamp::from(&batch, sample),
                power,
                quality,
                pci,
                frequency,
                hz: batch.data[sample.datum].hz,
                nr,
                anchor,
                pass: radio.and(anchor),
                extra: g.extra.iter().map(Average::value).collect(),
            };
            if winners
                .get(&key)
                .is_none_or(|old| candidate.better_than(old, prefer))
            {
                winners.insert(key, candidate);
            }
        }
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
            anchors,
            flags,
            power_names: names("rsrp"),
            quality_names: names("sinr"),
            frequency_names: names("frequency"),
        })
    }

    pub fn stats(&self, indication: bool, stop: &Cancellation) -> Result<Vec<CoverageStats>> {
        let zones = self.sites.len();
        let residents = self
            .sites
            .values()
            .map(|s| s.cell.map_or(0, |cell| u64::from(cell.residents)))
            .sum::<u64>();
        let label = if indication {
            INDICATION
        } else {
            self.profile.tech.label()
        };
        let mut all = Vec::new();
        for &(mcc, mnc) in &self.operators {
            let mut stats = CoverageStats {
                technology: label.into(),
                mcc,
                mnc,
                zones,
                residents,
                ..Default::default()
            };
            for (i, (&zone, site)) in self.sites.iter().enumerate() {
                if i.is_multiple_of(4096) {
                    stop.check()?;
                }
                let key = (zone, (mcc, mnc));
                let Some(data) = self.winners.get(&key) else {
                    stats.missing += 1;
                    continue;
                };
                let pass = if indication {
                    self.indication(key)
                } else {
                    data.pass
                };
                let people = site.cell.map_or(0, |c| u64::from(c.residents));
                if pass.outside {
                    stats.outside += 1;
                    stats.residents_outside += people;
                }
                if pass.inside {
                    stats.inside += 1;
                    stats.residents_inside += people;
                }
            }
            let pct = |n: u64, total: u64| 100. * n as f64 / total.max(1) as f64;
            stats.outside_percent = pct(stats.outside as u64, zones as u64);
            stats.inside_percent = pct(stats.inside as u64, zones as u64);
            if residents > 0 {
                stats.residents_outside_percent = Some(pct(stats.residents_outside, residents));
                stats.residents_inside_percent = Some(pct(stats.residents_inside, residents));
            }
            all.push(stats);
        }
        Ok(all)
    }
}

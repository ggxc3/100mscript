//! Source-local mappings avoid treating a channel number as Hz, or mixing
//! an SSS power with the quality of another signal in the same 5G file.
use super::*;

pub const PAIRS: [&str; 6] = ["SS_PBCH", "SSS", "SSS_PBCH", "DM_RS", "PBCH", "PSS"];

/// A partial override must never inherit the other half of a different
/// reference signal from the automatic suggestion.
fn pair_names(cols: &[String], p: Profile, names: &mut Names) -> Result<()> {
    let family = |key: &str| {
        let value = token(p.names.get(key)?);
        value.strip_suffix(key).map(str::to_string)
    };
    for (chosen, other) in [("rsrp", "sinr"), ("sinr", "rsrp")] {
        if !p.names.contains_key(chosen) || p.names.contains_key(other) {
            continue;
        }
        if p.names[chosen].trim().is_empty() {
            continue;
        }
        names.remove(other);
        if let Some(prefix) = family(chosen)
            && let Some(col) = cols.get(find(cols, &[&format!("{prefix}{other}")]))
        {
            names.insert(other.to_string(), col.clone());
        }
    }
    if let (Some(a), Some(b)) = (family("rsrp"), family("sinr"))
        && a != b
    {
        let known =
            |s: &str| PAIRS.iter().any(|k| token(k) == s) || matches!(s, "" | "ss" | "nrss");
        if known(&a) && known(&b) {
            ensure!(
                p.quality.is_none(),
                "RSRP a SINR patria k rozdielnym signálom 5G. Vyber zhodnú dvojicu stĺpcov."
            );
            names.remove("sinr");
        }
    }
    Ok(())
}

pub fn suggest_coverage(cols: &[String], technology: Technology) -> Names {
    let mut names = suggest(cols);
    let mut choose = |key: &str, options: &[&str]| {
        names.remove(key);
        if let Some(col) = cols.get(find(cols, options)) {
            names.insert(key.to_owned(), col.clone());
        }
    };
    match technology {
        Technology::Gsm => {
            choose("frequency", &["Frequency", "ARFCN"]);
            choose("rsrp", &["TotalPower", "SCHPower"]);
            choose("sinr", &[]);
            choose("pci", &[]);
        }
        Technology::Lte => {
            choose("frequency", &["Frequency", "EARFCN"]);
            choose("rsrp", &["RSRP", "LTE-RSRP"]);
            choose("sinr", &["SINR", "LTE-SINR"]);
        }
        Technology::Nsa | Technology::Sa => {
            choose("frequency", &["SSRef", "Frequency", "NR-ARFCN"]);
            let pairs: Vec<_> = PAIRS
                .iter()
                .chain(["SS", "NRSS", ""].iter())
                .map(|p| [format!("{p}RSRP"), format!("{p}SINR")])
                .collect();
            let available = |k: &str| find(cols, &[k]) != usize::MAX;
            if let Some([rsrp, sinr]) = pairs
                .iter()
                .find(|[a, b]| available(a) && available(b))
                .or_else(|| pairs.iter().find(|[a, _]| available(a)))
            {
                choose("rsrp", &[rsrp]);
                choose("sinr", &[sinr]);
            } else {
                choose("rsrp", &[]);
                choose("sinr", &[]);
            }
        }
    }
    names
}

#[derive(Clone, Copy)]
pub struct Profile<'a> {
    pub tech: Technology,
    pub names: &'a Names,
    pub power: f64,
    pub quality: Option<f64>,
    pub outside: f64,
    pub inside: f64,
    pub speed: Option<f64>,
    pub both_gsm: bool,
}
impl<'a> Profile<'a> {
    pub fn new(c: &'a Config, tech: Technology) -> Self {
        let options = &c.coverage;
        let extra = (tech != options.technology).then_some(if tech == Technology::Gsm {
            &options.gsm
        } else {
            &options.lte
        });
        let names = extra.map_or(&c.column_mapping_names, |p| &p.column_mapping_names);
        let power = extra
            .and_then(|p| p.power_threshold)
            .unwrap_or(c.rsrp_threshold);
        let outside = power + options.antenna_db;
        let inside = outside + options.building_db;
        let use_sinr =
            tech != Technology::Gsm && extra.and_then(|p| p.use_sinr).unwrap_or(options.use_sinr);
        let quality = use_sinr.then(|| {
            extra
                .and_then(|p| p.sinr_threshold)
                .unwrap_or(c.sinr_threshold)
        });
        let inferred_limit =
            c.task() != Mode::Coverage && matches!(tech, Technology::Gsm | Technology::Lte);
        let speed = options.max_speed_kmh.or(inferred_limit.then_some(150.));
        Self {
            tech,
            names,
            power,
            quality,
            outside,
            inside,
            speed,
            both_gsm: options.check_both_gsm_powers,
        }
    }
}
pub fn validate_coverage_mapping(schema: &Schema, c: &Config) -> Result<()> {
    Columns::resolve(&schema.columns, Profile::new(c, c.coverage.technology)).map(drop)
}

pub struct Columns {
    pub map: Mapping,
    pub hz: usize,
    pub nr: usize,
    pub date: usize,
    pub time: usize,
    pub speed: usize,
    pub powers: [usize; 2],
    pub other: [usize; 12],
}
impl Columns {
    fn resolve(cols: &[String], p: Profile) -> Result<Self> {
        let mut names = suggest_coverage(cols, p.tech);
        names.extend(p.names.clone());
        if matches!(p.tech, Technology::Sa | Technology::Nsa) {
            pair_names(cols, p, &mut names)?;
        }
        let index = |key: &str, required: bool| -> Result<usize> {
            let name = names.get(key).map(|s| s.trim()).unwrap_or_default();
            let i = if name.is_empty() {
                usize::MAX
            } else {
                find(cols, &[name])
            };
            ensure!(
                i != usize::MAX || (!required && (!p.names.contains_key(key) || name.is_empty())),
                "{} · chýba stĺpec {key} {name}. Skontroluj mapovanie.",
                p.tech.label()
            );
            Ok(i)
        };
        let gsm = p.tech == Technology::Gsm;
        let map = Mapping {
            lat: index("latitude", true)?,
            lon: index("longitude", true)?,
            mcc: index("mcc", true)?,
            mnc: index("mnc", true)?,
            pci: index("pci", !gsm)?,
            freq: index("frequency", true)?,
            rsrp: index("rsrp", true)?,
            sinr: index("sinr", p.quality.is_some())?,
        };
        let mut assigned = HashSet::new();
        for key in KEYS {
            let i = map.index(key);
            ensure!(
                i == usize::MAX || assigned.insert(i),
                "Rovnaký stĺpec je priradený viacerým údajom pri {key}."
            );
        }
        let powers = ["TotalPower", "SCHPower"].map(|k| find(cols, &[k]));
        if gsm && p.both_gsm {
            ensure!(
                !powers.contains(&usize::MAX),
                "Pre kontrolu oboch výkonov GSM treba TotalPower aj SCHPower. Kontrolu možno vypnúť."
            );
        }
        let hz = if matches!(
            token(&cols[map.freq]).as_str(),
            "earfcn" | "nrarfcn" | "arfcn"
        ) {
            find(cols, &["SSRef", "Frequency"])
        } else {
            map.freq
        };
        let optional = |key: &str, aliases: &[&str]| -> Result<usize> {
            if p.names.contains_key(key) {
                index(key, true)
            } else {
                Ok(find(cols, aliases))
            }
        };
        let other = std::array::from_fn(|i| {
            let key = format!(
                "{}-{}",
                PAIRS[i / 2],
                if i % 2 == 0 { "RSRP" } else { "SINR" }
            );
            find(cols, &[&key])
        });
        Ok(Self {
            map,
            hz,
            powers,
            other,
            nr: optional("nr", &["5G NR", "NR"])?,
            speed: optional("speed", &["Speed", "Speed (km/h)"])?,
            date: find(cols, &["Date"]),
            time: find(cols, &["Time"]),
        })
    }
}

pub fn integer(n: f64) -> Option<u16> {
    (n.fract() == 0. && (0. ..=65535.).contains(&n)).then_some(n as u16)
}

fn code(n: f64) -> Option<u16> {
    integer(n).filter(|n| *n <= 999)
}

/// Most rows have one target. The optional sharing switch adds the original
/// network just once, even when its spelling differs (e.g. 01 and 1).
pub fn networks(
    row: &Row,
    map: &Mapping,
    rules: &filters::Rules,
    hz: Option<f64>,
    share: bool,
    out: &mut Vec<Network>,
) -> Result<()> {
    out.clear();
    let mcc = number(row.get(map.mcc)).and_then(code).filter(|n| *n > 0);
    let mnc = number(row.get(map.mnc)).and_then(code);
    let original = mcc.zip(mnc);
    let selected = rules.assignment(row, hz.unwrap_or(f64::NAN));
    if (share || selected.is_none())
        && let Some(n) = original
    {
        out.push(n);
    }
    if let Some(set) = selected {
        let a = [mcc.map(f64::from).unwrap_or(f64::NAN)];
        let b = [mnc.map(f64::from).unwrap_or(f64::NAN)];
        for &x in set.get(&map.mcc).map_or(a.as_slice(), Vec::as_slice) {
            for &y in set.get(&map.mnc).map_or(b.as_slice(), Vec::as_slice) {
                if x.is_nan() || y.is_nan() {
                    continue;
                }
                let n = (
                    code(x)
                        .filter(|n| *n > 0)
                        .context("Neplatné MCC vo filtri.")?,
                    code(y).context("Neplatné MNC vo filtri.")?,
                );
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
    }
    Ok(())
}

pub struct Datum {
    pub network: Network,
    pub pci: Option<u16>,
    pub frequency: u64,
    pub hz: Option<f64>,
    pub nr: bool,
}
pub struct Batch {
    pub ds: Dataset,
    pub columns: Vec<Columns>,
    pub data: Vec<Datum>,
}

impl Diagnostics {
    pub(super) fn reject(&mut self, tech: Technology, path: &str, row: usize, reason: &str) {
        self.invalid += 1;
        let label = format!("{} · {reason}", tech.label());
        *self.invalid_by_reason.entry(label).or_default() += 1;
        self.note(path, row, reason);
    }

    pub(super) fn note(&mut self, path: &str, row: usize, reason: &str) {
        if self.examples.len() < 6 {
            let name = Path::new(path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            self.examples
                .push(format!("{name} · riadok {row} · {reason}"));
        }
    }
}
struct Valid {
    gps: Point,
    pci: Option<u16>,
    frequency: u64,
    hz: Option<f64>,
    power: f64,
    quality: Option<f64>,
}
impl Columns {
    fn parse(&self, r: &Row, p: Profile) -> std::result::Result<Valid, &'static str> {
        let m = &self.map;
        let read = |i| number(r.get(i));
        let lat = read(m.lat)
            .filter(|v| v.abs() <= 90.)
            .ok_or("neplatná šírka GPS")?;
        let lon = read(m.lon)
            .filter(|v| v.abs() <= 180.)
            .ok_or("neplatná dĺžka GPS")?;
        if lat == 0. && lon == 0. {
            return Err("nulová poloha GPS");
        }
        let power = read(m.rsrp).ok_or("chýba alebo je chybný výkon")?;
        if matches!(p.tech, Technology::Gsm | Technology::Lte) && power >= 40. {
            return Err("výkon aspoň 40 dBm");
        }
        if p.tech == Technology::Gsm
            && p.both_gsm
            && self
                .powers
                .iter()
                .any(|&i| read(i).is_none_or(|v| v >= 40.))
        {
            return Err("chybný TotalPower alebo SCHPower");
        }
        if let Some(max) = p.speed
            && !r.get(self.speed).trim().is_empty()
            && read(self.speed).is_none_or(|v| v < 0. || v > max)
        {
            return Err("neplatná alebo privysoká rýchlosť");
        }
        let quality = read(m.sinr);
        if p.quality.is_some() && quality.is_none() {
            return Err("chýba alebo je chybný SINR");
        }
        let pci = if p.tech == Technology::Gsm {
            None
        } else {
            Some(read(m.pci).and_then(integer).ok_or("neplatné PCI")?)
        };
        let frequency = read(m.freq)
            .filter(|n| n.fract() == 0. && (0. ..=9_007_199_254_740_991.).contains(n))
            .ok_or("neplatná frekvencia alebo kanál")? as u64;
        let hz = read(self.hz).filter(|v| *v > 0.);
        if m.freq == self.hz && hz.is_none() {
            return Err("neplatná frekvencia v Hz");
        }
        Ok(Valid {
            gps: Point(lon, lat),
            pci,
            frequency,
            hz,
            power,
            quality,
        })
    }
}

pub struct Loader<'a> {
    pub c: &'a Config,
    pub rules: &'a [Rule],
    pub progress: &'a Reporter<'a>,
}
impl Loader<'_> {
    pub fn read(
        &self,
        paths: &[String],
        p: Profile,
        stage: (usize, usize),
        diagnostics: &mut Diagnostics,
    ) -> Result<Batch> {
        let Self { c, rules, progress } = *self;
        let mut table = read_files(paths, c, progress, ("Načítanie meraní", stage.0, stage.1))?;
        let columns = table
            .schemas
            .iter()
            .zip(paths)
            .map(|(s, path)| Columns::resolve(&s.columns, p).with_context(|| path.clone()))
            .collect::<Result<Vec<_>>>()?;
        let mut hz = None;
        for (i, col) in columns.iter().enumerate() {
            if c.coverage.max_speed_kmh.is_some() && col.speed == usize::MAX {
                diagnostics.warnings.push(format!(
                    "{} · chýba stĺpec Speed. Zadaný limit rýchlosti sa nedal použiť.",
                    paths[i]
                ));
            }
            if p.tech == Technology::Lte
                && col.nr == usize::MAX
                && (c.coverage.technology == Technology::Nsa
                    || c.task() == Mode::Area
                        && c.coverage.technology == Technology::Lte
                        && !c.coverage.template_path.is_empty())
            {
                diagnostics.warnings.push(format!(
                    "{} · chýba príznak NR. Súbor nemôže potvrdiť 5G cez LTE.",
                    paths[i]
                ));
            }
            let selected = token(&table.schemas[i].columns[col.map.freq]);
            let kind = if matches!(selected.as_str(), "arfcn" | "earfcn" | "nrarfcn") {
                selected.as_str()
            } else {
                "hz"
            };
            ensure!(
                hz.as_deref().is_none_or(|v| v == kind),
                "V jednej úlohe nemiešaj čísla kanálov s frekvenciami v Hz."
            );
            hz = Some(kind.to_owned());
            if col.hz == usize::MAX && !rules.is_empty() {
                diagnostics.warnings.push(format!(
                    "{} · chýba fyzická frekvencia. Na číslo kanála sa filtre v Hz neuplatnia.",
                    paths[i]
                ));
            }
            if c.task() == Mode::Points && !c.coverage.template_path.is_empty() {
                ensure!(
                    col.hz != usize::MAX,
                    "Pre Excel stanovišťa vyber fyzickú frekvenciu v Hz."
                );
            }
        }
        table.maps = columns.iter().map(|m| m.map.clone()).collect();
        timing::stamp(&mut table, true);
        // Keep the recorded order within each drive, including missing
        // timestamps. The route fitter orders whole drives by start time.
        if paths.len() > 1 && c.task() == Mode::Coverage && c.zone_mode != "segments" {
            table.rows.sort_by_key(|r| r.time.unwrap_or(i64::MAX));
        }
        let compiled = (0..paths.len())
            .map(|i| filters::Rules::new(&table, rules, Some(i)))
            .collect::<Result<Vec<_>>>()?;
        let skipped: HashSet<_> = c.excluded_original_rows.iter().copied().collect();
        let primary = p.tech == c.coverage.technology;
        let mut samples = Vec::new();
        let mut data = Vec::new();
        let mut targets = Vec::new();
        diagnostics.read += table.rows.len();
        for (index, r) in table.rows.iter().enumerate() {
            if index.is_multiple_of(4096) {
                progress.stop.check()?;
            }
            if primary && skipped.contains(&r.original) {
                continue;
            }
            let col = &columns[r.source];
            let parsed = match col.parse(r, p) {
                Ok(v) => v,
                Err(reason) => {
                    diagnostics.reject(p.tech, &paths[r.source], r.original, reason);
                    continue;
                }
            };
            networks(
                r,
                &col.map,
                &compiled[r.source],
                parsed.hz,
                c.keep_original_rows,
                &mut targets,
            )?;
            if targets.is_empty() {
                diagnostics.reject(
                    p.tech,
                    &paths[r.source],
                    r.original,
                    "chýba platný operátor",
                );
                continue;
            }
            for &network in &targets {
                let nr = p.tech == Technology::Lte && mobile::nr(r.get(col.nr)) == "yes";
                data.push(Datum {
                    network,
                    pci: parsed.pci,
                    frequency: parsed.frequency,
                    hz: parsed.hz,
                    nr,
                });
                samples.push(Sample {
                    index,
                    datum: data.len() - 1,
                    xy: parsed.gps,
                    rsrp: parsed.power,
                    sinr: parsed.quality,
                    ..Default::default()
                });
            }
        }
        let ds = Dataset {
            table,
            samples,
            points: Default::default(),
        };
        Ok(Batch { ds, columns, data })
    }
}

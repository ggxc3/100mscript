//! Source-local mappings avoid treating a channel number as Hz, or mixing
//! an SSS power with the quality of another signal in the same 5G file.
use super::*;

pub const PAIRS: [&str; 6] = ["SS_PBCH", "SSS", "SSS_PBCH", "DM_RS", "PBCH", "PSS"];

const RADIO_KEYS: [&str; 10] = [
    "latitude",
    "longitude",
    "frequency",
    "pci",
    "mcc",
    "mnc",
    "rsrp",
    "sinr",
    "nr",
    "speed",
];

pub fn suggest_coverage(cols: &[String], technology: Technology) -> Names {
    let labels = ColumnNames::new(cols);
    let request = blood::RadioRequest {
        technology: technology.wire(),
        ..Default::default()
    };
    let mut ids = [u64::MAX; 28];
    blood::radio_columns(&labels.data, &labels.ends, &request, &mut ids);
    KEYS.into_iter()
        .zip(ids)
        .filter_map(|(name, id)| {
            cols.get(id as usize)
                .map(|col| (name.to_owned(), col.clone()))
        })
        .collect()
}

#[derive(Clone, Copy)]
pub struct Profile<'a> {
    pub limits: blood::Thresholds,
    pub tech: Technology,
    pub names: &'a Names,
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
        let companion = blood::Receiver {
            power: extra.and_then(|p| p.power_threshold).unwrap_or_default(),
            quality: extra.and_then(|p| p.sinr_threshold).unwrap_or_default(),
            own_power: extra.is_some_and(|p| p.power_threshold.is_some()).into(),
            own_quality: extra.is_some_and(|p| p.sinr_threshold.is_some()).into(),
            primary_sinr: options.use_sinr.into(),
            override_sinr: extra.and_then(|p| p.use_sinr).map_or(2, u8::from),
            speed_set: options.max_speed_kmh.is_some().into(),
        };
        let mut limits = blood::Thresholds {
            power: c.rsrp_threshold,
            quality: c.sinr_threshold,
            antenna: options.antenna_db,
            building: options.building_db,
            speed: options.max_speed_kmh.unwrap_or(f64::NAN),
            technology: tech.wire(),
            mode: match c.task() {
                Mode::Area => 1,
                Mode::Points => 2,
                _ => 0,
            },
            prefer: options.point_prefer_passing.into(),
            ..Default::default()
        };
        let use_quality = blood::thresholds(&mut limits, &companion) != 0;
        Self {
            tech,
            names,
            quality: use_quality.then_some(limits.quality),
            limits,
            outside: limits.outside,
            inside: limits.inside,
            speed: limits.speed.is_finite().then_some(limits.speed),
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
    pub extras: [u64; 14],
    kind: u8,
    schema: blood::RadioSchema,
}

impl Columns {
    fn resolve(cols: &[String], p: Profile) -> Result<Self> {
        let mut labels = ColumnNames::new(cols);
        let mut request = blood::RadioRequest {
            technology: p.tech.wire(),
            validate: 1,
            require_quality: p.quality.is_some().into(),
            require_both: p.both_gsm.into(),
            present: 0,
        };
        for (i, key) in RADIO_KEYS.into_iter().enumerate() {
            if let Some(name) = p.names.get(key) {
                request.present |= 1 << i;
                labels.push(name);
            } else {
                labels.push("");
            }
        }
        let mut ids = [u64::MAX; 28];
        match blood::radio_columns(&labels.data, &labels.ends, &request, &mut ids) {
            0 => {}
            21 => {
                bail!("RSRP a SINR patria k rozdielnym signálom 5G. Vyber zhodnú dvojicu stĺpcov.")
            }
            23 => bail!(
                "Pre kontrolu oboch výkonov GSM treba TotalPower aj SCHPower. Kontrolu možno vypnúť."
            ),
            i @ 1..=10 => {
                let key = RADIO_KEYS[i as usize - 1];
                let name = p.names.get(key).map(|s| s.trim()).unwrap_or_default();
                bail!(
                    "{} · chýba stĺpec {key} {name}. Skontroluj mapovanie.",
                    p.tech.label()
                )
            }
            i => bail!(
                "Rovnaký stĺpec je priradený viacerým údajom pri {}.",
                KEYS[i as usize - 11]
            ),
        }
        let [
            lat,
            lon,
            freq,
            pci,
            mcc,
            mnc,
            rsrp,
            sinr,
            nr,
            speed,
            date,
            time,
            hz,
            total,
            sch,
            ..,
        ] = ids.map(|id| id as usize);
        Ok(Self {
            map: Mapping {
                lat,
                lon,
                freq,
                pci,
                mcc,
                mnc,
                rsrp,
                sinr,
            },
            hz,
            nr,
            date,
            time,
            speed,
            powers: [total, sch],
            extras: std::array::from_fn(|i| ids[13 + i]),
            kind: ids[27] as u8,
            // Pack once per source. Reuse these exact indices for every row.
            schema: blood::RadioSchema {
                lat: ids[0],
                lon: ids[1],
                channel: ids[2],
                pci: ids[3],
                mcc: ids[4],
                mnc: ids[5],
                power: ids[6],
                quality: ids[7],
                nr: ids[8],
                speed: ids[9],
                hz: ids[12],
                total: ids[13],
                sch: ids[14],
                max_speed: p.speed.unwrap_or(f64::NAN),
                technology: request.technology,
                require_quality: request.require_quality,
                require_both: request.require_both,
            },
        })
    }

    fn check_source(
        &self,
        c: &Config,
        p: Profile,
        previous: u8,
        has_rules: bool,
        path: &str,
        diagnostics: &mut Diagnostics,
    ) -> Result<()> {
        let warnings = blood::source_warnings(&blood::RadioSource {
            technology: p.tech.wire(),
            primary: c.coverage.technology.wire(),
            mode: p.limits.mode,
            report: (!c.coverage.template_path.is_empty()).into(),
            filter: has_rules.into(),
            speed_limit: c.coverage.max_speed_kmh.is_some().into(),
            has_speed: (self.speed != usize::MAX).into(),
            has_flag: (self.nr != usize::MAX).into(),
            has_hz: (self.hz != usize::MAX).into(),
            previous,
            kind: self.kind,
        });
        if warnings & 1 != 0 {
            diagnostics.warnings.push(format!(
                "{path} · chýba stĺpec Speed. Zadaný limit rýchlosti sa nedal použiť."
            ));
        }
        if warnings & 2 != 0 {
            diagnostics.warnings.push(format!(
                "{path} · chýba príznak NR. Súbor nemôže potvrdiť 5G cez LTE."
            ));
        }
        ensure!(
            warnings & 4 == 0,
            "V jednej úlohe nemiešaj čísla kanálov s frekvenciami v Hz."
        );
        if warnings & 8 != 0 {
            diagnostics.warnings.push(format!(
                "{path} · chýba fyzická frekvencia. Na číslo kanála sa filtre v Hz neuplatnia."
            ));
        }
        ensure!(
            warnings & 16 == 0,
            "Pre Excel stanovišťa vyber fyzickú frekvenciu v Hz."
        );
        Ok(())
    }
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
    let raw = [map.mcc, map.mnc].map(|i| number(row.get(i)).unwrap_or(f64::NAN));
    resolve_networks(row, map, rules, hz, share, raw, out)
}
fn resolve_networks(
    row: &Row,
    map: &Mapping,
    rules: &filters::Rules,
    hz: Option<f64>,
    share: bool,
    raw: [f64; 2],
    out: &mut Vec<Network>,
) -> Result<()> {
    out.clear();
    let selected = rules.assignment(row, hz.unwrap_or(f64::NAN));
    let values = |k| {
        selected
            .and_then(|s| s.get(&k))
            .map_or(&[][..], Vec::as_slice)
    };
    let a = values(map.mcc);
    let b = values(map.mnc);
    let required = a
        .len()
        .max(1)
        .checked_mul(b.len().max(1))
        .and_then(|n| n.checked_add(1))
        .context("Priveľa kombinácií operátorov vo filtri.")?;
    let mut small = [0; 8];
    let mut large = Vec::new();
    let ids = if required <= small.len() {
        &mut small[..]
    } else {
        large.try_reserve_exact(required)?;
        large.resize(required, 0);
        large.as_mut_slice()
    };
    let n = blood::networks(
        raw[0],
        raw[1],
        share.into(),
        selected.is_some().into(),
        a,
        b,
        ids,
    );
    ensure!(n != -1, "Neplatné MCC vo filtri.");
    ensure!(n != -2, "Neplatné MNC vo filtri.");
    out.extend(
        ids[..usize::try_from(n)?]
            .iter()
            .map(|&id| ((id / 1000) as u16, (id % 1000) as u16)),
    );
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

impl Batch {
    /// Count assignments and LTE confirmations in one pass over the
    /// retained samples. Keep work cancellable at the chunk boundary.
    pub(super) fn reviewed(&self, stop: &Cancellation) -> Result<Vec<blood::ReviewedNetwork>> {
        let state = blood::Local::new(blood::review_open(), blood::review_close);
        let mut rows = Vec::with_capacity(self.ds.samples.len().min(4096));
        let mut n = 0;
        for chunk in self.ds.samples.chunks(4096) {
            stop.check()?;
            rows.clear();
            rows.extend(chunk.iter().map(|s| {
                let d = &self.data[s.datum];
                blood::ReviewedSignal {
                    network: aggregate::pack(d.network),
                    nr: d.nr.into(),
                }
            }));
            n = blood::review_push(state.handle(), &rows);
        }
        let mut networks = vec![blood::ReviewedNetwork::default(); n as usize];
        blood::review_finish(state.handle(), &mut networks);
        Ok(networks)
    }
}

impl Diagnostics {
    pub(super) fn reject(&mut self, tech: Technology, path: &str, row: usize, reason: &str) {
        self.invalid += 1;
        let label = format!("{} · {reason}", tech.label());
        self.note(path, row, if is_sqc(path) { &label } else { reason });
        *self.invalid_by_reason.entry(label).or_default() += 1;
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
    nr: bool,
    raw: [f64; 2],
    quality: Option<f64>,
}
impl Columns {
    fn parse(&self, r: &Row, p: Profile) -> std::result::Result<Valid, Rejection> {
        let invalid = Rejection::new;
        let m = &self.map;
        let schema = &self.schema;
        let mut v = blood::RadioData::default();
        let reason = r
            .data
            .fields(|text, ends, wide| blood::radio(text, ends, wide, schema, &mut v));
        Err(match reason {
            0 => {
                return Ok(Valid {
                    gps: Point(v.lon, v.lat),
                    pci: (p.tech != Technology::Gsm).then_some(v.pci),
                    frequency: v.channel,
                    hz: v.hz.is_finite().then_some(v.hz),
                    power: v.power,
                    quality: v.quality.is_finite().then_some(v.quality),
                    raw: [v.mcc, v.mnc],
                    nr: v.nr != 0,
                });
            }
            1 => invalid(
                m.lat,
                "neplatná šírka GPS",
                "Zemepisná šírka musí byť od −90 do 90 stupňov.",
            ),
            2 => invalid(
                m.lon,
                "neplatná dĺžka GPS",
                "Zemepisná dĺžka musí byť od −180 do 180 stupňov.",
            ),
            3 => invalid(
                m.lat,
                "nulová poloha GPS",
                "Obe súradnice majú hodnotu 0. Overte polohu v zdroji.",
            ),
            4 => invalid(
                m.rsrp,
                "chýba alebo je chybný výkon",
                "Očakávame číselný výkon v dBm.",
            ),
            5 => invalid(
                m.rsrp,
                "výkon aspoň 40 dBm",
                "Výkon pri GSM a LTE musí byť nižší ako 40 dBm.",
            ),
            6 | 7 => invalid(
                self.powers[(reason - 6) as usize],
                "chybný TotalPower alebo SCHPower",
                "Oba výkony GSM musia byť čísla nižšie ako 40 dBm.",
            ),
            8 => Rejection::speed(self.speed, schema.max_speed),
            9 => invalid(
                m.sinr,
                "chýba alebo je chybný SINR",
                "Očakávame číselnú kvalitu signálu v dB.",
            ),
            10 => invalid(
                m.pci,
                "neplatné PCI",
                "Očakávame celé číslo od 0 do 65 535.",
            ),
            11 => invalid(
                m.freq,
                "neplatná frekvencia alebo kanál",
                "Očakávame nezáporné celé číslo.",
            ),
            12 => invalid(
                self.hz,
                "neplatná frekvencia v Hz",
                "Frekvencia v Hz musí byť väčšia ako nula.",
            ),
            _ => unreachable!("Unknown Blood rejection"),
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
        review: Option<(&mut Review, &[String])>,
    ) -> Result<Batch> {
        let Self { c, rules, progress } = *self;
        let mut table = read_files(
            paths,
            c,
            Some(p.tech),
            progress,
            ("Načítanie meraní", stage.0, stage.1),
        )?;
        let columns = table
            .schemas
            .iter()
            .zip(paths)
            .map(|(s, path)| Columns::resolve(&s.columns, p).with_context(|| path.clone()))
            .collect::<Result<Vec<_>>>()?;
        let mut previous = u8::MAX;
        for (col, path) in columns.iter().zip(paths) {
            col.check_source(c, p, previous, !rules.is_empty(), path, diagnostics)?;
            previous = col.kind;
        }
        table.maps = columns.iter().map(|m| m.map.clone()).collect();
        timing::stamp(&mut table, true);
        // Keep the recorded order within each drive, including missing
        // timestamps. The route fitter orders whole drives by start time.
        if paths.len() > 1 && c.task() == Mode::Coverage && c.zone_mode != "segments" {
            timing::sort(&mut table.rows);
        }
        let compiled = (0..paths.len())
            .map(|i| filters::Rules::new(&table, rules, Some(i)))
            .collect::<Result<Vec<_>>>()?;
        let mut review = review;
        if let Some((report, _)) = &mut review {
            report.read = table.rows.len();
            report.source_rows = vec![0; paths.len()];
        }
        let mut probes = None;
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
            if let Some((report, _)) = &mut review {
                report.source_rows[r.source] += 1;
            }
            if primary && skipped.contains(&r.original) {
                continue;
            }
            let col = &columns[r.source];
            let parsed = match col.parse(r, p) {
                Ok(v) => v,
                Err(invalid) => {
                    if let Some((report, _)) = &mut review {
                        invalid.record(report, &table.schemas[r.source].columns, paths, r);
                    }
                    diagnostics.reject(p.tech, &paths[r.source], r.original, invalid.reason);
                    continue;
                }
            };
            resolve_networks(
                r,
                &col.map,
                &compiled[r.source],
                parsed.hz,
                c.keep_original_rows,
                parsed.raw,
                &mut targets,
            )?;
            if targets.is_empty() {
                if let Some((report, inactive)) = &mut review {
                    let probes = probes.get_or_insert_with(|| Probes::new(&table, c, inactive));
                    probes.missing(report, r, &col.map, parsed.hz, &paths[r.source]);
                }
                diagnostics.reject(
                    p.tech,
                    &paths[r.source],
                    r.original,
                    "chýba platný operátor",
                );
                continue;
            }
            for &network in &targets {
                data.push(Datum {
                    network,
                    pci: parsed.pci,
                    frequency: parsed.frequency,
                    hz: parsed.hz,
                    nr: parsed.nr,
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
            headings: vec![],
        };
        Ok(Batch { ds, columns, data })
    }
}

/// Try one inactive file at a time in the real priority order. Never use an
/// operator guessed from a file name or from a hard-coded frequency band.
struct Probes {
    alternatives: Vec<(String, Vec<filters::Rules>)>,
    targets: Vec<Network>,
}

impl Probes {
    fn new(t: &Table, c: &Config, inactive: &[String]) -> Self {
        let active = c.filter_paths.as_deref().unwrap_or_default();
        let mut alternatives = vec![];
        for path in unique(inactive, "") {
            if active.contains(&path) {
                continue;
            }
            let mut paths = active.to_vec();
            paths.push(path.clone());
            // A disabled, unreadable or incompatible rule must not make
            // an otherwise valid measurement impossible to process.
            let Ok(rules) = filters::load(&paths) else {
                continue;
            };
            let compiled = (0..t.schemas.len())
                .map(|i| filters::Rules::new(t, &rules, Some(i)))
                .collect::<Result<Vec<_>>>();
            if let Ok(compiled) = compiled {
                alternatives.push((path, compiled));
            }
        }
        Self {
            alternatives,
            targets: vec![],
        }
    }

    fn missing(&mut self, report: &mut Review, r: &Row, m: &Mapping, hz: Option<f64>, file: &str) {
        report.unassigned += 1;
        let example = || Unassigned {
            file: file.into(),
            row: r.original,
            hz,
            mcc: r.get(m.mcc).trim().chars().take(24).collect(),
            mnc: r.get(m.mnc).trim().chars().take(24).collect(),
        };
        let mut matched = None;
        for (path, compiled) in &self.alternatives {
            if networks(r, m, &compiled[r.source], hz, false, &mut self.targets).is_err() {
                continue;
            }
            match blood::review_candidate(self.targets.len() as u64, matched.is_some().into()) {
                0 => continue,
                1 => matched = Some((path, self.targets[0])),
                _ => {
                    matched = None;
                    break;
                }
            }
        }
        let Some((path, network)) = matched else {
            if report.examples.len() < 3 {
                report.examples.push(example());
            }
            return;
        };
        let idx = report
            .suggestions
            .iter()
            .position(|v| v.path == *path && v.network == network)
            .unwrap_or_else(|| {
                report.suggestions.push(RuleSuggestion {
                    path: path.clone(),
                    network,
                    ..Default::default()
                });
                report.suggestions.len() - 1
            });
        let suggestion = &mut report.suggestions[idx];
        suggestion.recovered += 1;
        if suggestion.examples.len() < 3 {
            suggestion.examples.push(example());
        }
    }
}

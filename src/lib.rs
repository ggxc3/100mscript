//! Shared local processing engine. No GUI or external processes are required.
use anyhow::{Context, Result, bail, ensure};
use csv::StringRecord;
use rayon::prelude::*;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
    sync::LazyLock,
};
mod config;
mod coverage;
mod encoding;
pub use encoding::Encoding;
mod export;
mod review;
use review::Rejection;
pub use review::{
    CheckedMap, InputVersion, InvalidValue, Review, RowIssue, RuleSuggestion, Unassigned, inspect,
    inspect_for_map,
};
mod filters;
mod frequency;
mod heading;
pub use heading::Heading;
mod input;
mod mobile;
mod observations;
mod overview;
mod progress;
pub mod projection;
mod record;
mod route;
mod sqc;
mod standard;
mod timing;
pub use config::*;
pub use coverage::grid::{Cell as ReferenceCell, ReferenceGrid, check_grid_header};
pub use coverage::{
    CoverageInput, PAIRS, SignalLimits, suggest_coverage, validate_coverage_mapping,
};
pub use export::{CsvHeader, Draft, destinations, outputs, save_log};
use filters::Rule;
pub use filters::{FilterCondition, Rule as FilterRule, default_filters, discover, inspect_filter};
use input::*;
pub use input::{
    KEYS, Schema, preview, preview_as, preview_for, suggest, suggest_for_technology, token,
    validate_mapping,
};
pub use observations::{MapInput, Observation, Observations, read_observations};
pub use overview::{Channel, MapLayer, Marker, MarkerDetail, Reading};
use progress::Reporter;
pub use progress::{Activity, ActivityListener, Cancellation, Progress};
use projection::Point;
pub use sqc::{SqcStream, is_sqc, preview_sqc};
pub use timing::{interval_fields, local_date, local_fields};

fn number(s: &str) -> Option<f64> {
    let s = s.trim();
    let x: f64 = if s.contains(',') {
        s.replace(',', ".").parse()
    } else {
        s.parse()
    }
    .ok()?;
    x.is_finite().then_some(x)
}
fn numeric(a: &str, b: &str) -> std::cmp::Ordering {
    number(a)
        .unwrap_or(f64::INFINITY)
        .total_cmp(&number(b).unwrap_or(f64::INFINITY))
        .then(a.cmp(b))
}
fn unique(paths: &[String], fallback: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut v: Vec<_> = paths
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty() && seen.insert(*p))
        .map(String::from)
        .collect();
    if v.is_empty() && !fallback.trim().is_empty() {
        v.push(fallback.trim().into())
    }
    v
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Ord, PartialOrd)]
struct Zone(i64, i64);
impl Zone {
    fn label(self, c: &Config) -> String {
        if c.zone_mode == "segments" {
            return format!("segment_{}", self.0);
        }
        let Point(x, y) = self.corner(c);
        fn coord(v: f64) -> String {
            if v.abs() >= 1e6 || (v.abs() > 0. && v.abs() < 1e-4) {
                let s = format!("{v:e}");
                let (m, e) = s.split_once('e').unwrap();
                format!("{m}e{:+03}", e.parse::<i32>().unwrap())
            } else {
                v.to_string()
            }
        }
        format!("{}_{}", coord(x), coord(y))
    }
    fn corner(self, c: &Config) -> Point {
        Point(self.0 as f64 * c.zone_size_m, self.1 as f64 * c.zone_size_m)
    }
}
#[derive(Clone, Default)]
struct Sample {
    index: usize,
    /// Assigned radio observation. A shared row may have two operators.
    datum: usize,
    xy: Point,
    zone: Zone,
    distance: f64,
    rsrp: f64,
    sinr: Option<f64>,
}
struct Dataset {
    table: Table,
    samples: Vec<Sample>,
    points: BTreeMap<Zone, Point>,
    // Indexed by input row. Only populated when producing a map.
    headings: Vec<Option<Heading>>,
}
/// Direct and Preview keep the historical two CSVs plus optional workbook.
/// The desktop's protocol wizard produces only the filled workbook.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Direct,
    Preview,
    Protocol,
}
impl Target {
    fn destinations(self, config: &Config) -> Vec<String> {
        match self {
            Self::Protocol => vec![export::protocol_path(config)],
            Self::Direct | Self::Preview => destinations(config),
        }
    }
}
struct Plan {
    config: Config,
    paths: Vec<String>,
    nsa: Vec<String>,
    filters: Vec<String>,
    dest: Vec<String>,
    target: Target,
}
impl Plan {
    fn files(&self) -> Result<export::Files> {
        if self.target != Target::Direct {
            export::Files::temporary(self.dest.len())
        } else {
            export::Files::new(&self.dest)
        }
    }
}

fn plan(cfg: &Config, target: Target) -> Result<Plan> {
    let mut c = cfg.clone();
    ensure!(
        c.task().is_coverage() || c.coverage_export == CoverageExport::Operators,
        "Spoločné pokrytie sietí je dostupné pri trase, štvorcoch, území a stanovištiach."
    );
    ensure!(
        !c.frequency_mode_enabled || c.task() == Mode::Frequencies,
        "Nezlučiteľné nastavenia režimu a frekvencií."
    );
    c.frequency_mode_enabled = c.task() == Mode::Frequencies;
    ensure!(
        matches!(c.zone_mode.as_str(), "segments" | "center" | "original")
            && c.zone_size_m.is_finite()
            && c.zone_size_m > 0.,
        "Neplatný režim alebo veľkosť zóny."
    );
    ensure!(
        c.rsrp_threshold.is_finite() && c.sinr_threshold.is_finite(),
        "Neplatné hranice kvality."
    );
    let freq = c.frequency_mode_enabled;
    let paths = if freq {
        ensure!(
            !c.mobile_mode_enabled
                && !c.include_empty_zones
                && !c.add_custom_operators
                && c.excluded_original_rows.is_empty(),
            "Nezlučiteľné nastavenia frekvenčného režimu"
        );
        ensure!(
            [c.frequency_lte_bv_mhz, c.frequency_5g_bv_mhz]
                .iter()
                .all(|v| *v >= 0. && (v * 1e6).is_finite()),
            "Neplatné BW"
        );
        if c.frequency_inputs.is_empty() {
            // A plain SQC path means all of its supported scanners, just as
            // in the desktop file picker. An explicit selection takes priority.
            let sources = unique(&c.input_file_paths, &c.file_path);
            ensure!(
                c.input_file_paths.is_empty() || sources.len() == c.input_file_paths.len(),
                "Prázdne alebo dvakrát pridané meranie pre frekvencie."
            );
            for path in sources {
                ensure!(
                    is_sqc(&path),
                    "Pri CSV zadajte technológiu a stĺpec v Hz cez frequency_inputs."
                );
                for schema in preview_sqc(&path)? {
                    c.frequency_inputs
                        .push(FrequencyInput::from_sqc(&path, &schema));
                }
            }
        }
        c.frequency_inputs
            .iter()
            .map(|x| x.file_path.clone())
            .collect()
    } else {
        unique(&c.input_file_paths, &c.file_path)
    };
    ensure!(!paths.is_empty(), "Pridaj vstupné meranie CSV alebo SQC.");
    c.file_path = paths[0].clone();
    let nsa = if c.task().is_coverage() {
        coverage::prepare(&mut c, &paths)?
    } else if c.mobile_mode_enabled {
        let files = unique(&c.mobile_nsa_lte_file_paths, &c.mobile_nsa_lte_file_path);
        if files.is_empty() && paths.iter().all(|p| is_sqc(p)) {
            paths.clone()
        } else {
            files
        }
    } else {
        vec![]
    };
    if c.mobile_mode_enabled && !c.task().is_coverage() {
        ensure!(!nsa.is_empty(), "Pridaj aspoň jeden súbor NSA LTE.");
        ensure!(c.mobile_time_tolerance_ms >= 0, "Neplatná tolerancia v ms.");
    }
    timing::windows(&c.time_windows)?;
    let filters = filters::paths(&c)?;
    c.filter_paths = Some(filters.clone());
    if target == Target::Protocol {
        ensure!(
            matches!(c.task(), Mode::Area | Mode::Points) && !c.coverage.template_path.is_empty(),
            "Pre protokol obce alebo stanovíšť vyberte šablónu XLSX."
        );
        ensure!(
            c.coverage.technology != Technology::Nsa || !c.coverage.lte.input_file_paths.is_empty(),
            "Pre protokol 5G NSA doplňte merania LTE."
        );
    }
    let dest = target.destinations(&c);
    export::check(
        if target == Target::Direct { &dest } else { &[] },
        &paths,
        &nsa,
        &filters,
        if freq { &c.frequency_inputs } else { &[] },
    )?;
    Ok(Plan {
        config: c,
        paths,
        nsa,
        filters,
        dest,
        target,
    })
}

/// Check for collisions before a desktop user is asked to replace old exports.
/// Run the same validation again when processing starts, even for CLI callers.
pub fn existing_outputs(cfg: &Config) -> Result<Vec<String>> {
    let output = plan(cfg, Target::Direct)?.dest;
    Ok(output
        .into_iter()
        .filter(|p| Path::new(p).exists())
        .collect())
}

pub fn run(cfg: &Config, progress: &Progress) -> Result<Summary> {
    run_cancellable(cfg, progress, &Cancellation::default())
}

/// Run a job with cooperative cancellation up to the final file replacement.
pub fn run_cancellable(cfg: &Config, progress: &Progress, stop: &Cancellation) -> Result<Summary> {
    execute(cfg, progress, stop, None)
}

/// Desktop variant. The CLI can keep its smaller memory footprint by using
/// `run` without collecting any spatial overview.
pub fn run_with_map(
    cfg: &Config,
    progress: &Progress,
    stop: &Cancellation,
) -> Result<(Summary, Vec<MapLayer>)> {
    let mut map = overview::Collector::default();
    let summary = execute(cfg, progress, stop, Some(&mut map))?;
    Ok((summary, map.finish()))
}

/// Calculate the exact CSV/XLSX contents privately. The desktop can inspect
/// the result, change the destination, retry a failed save or discard it.
pub fn calculate_with_map(
    cfg: &Config,
    progress: &ActivityListener,
    stop: &Cancellation,
) -> Result<(Summary, Vec<MapLayer>, Draft)> {
    stop.check()?;
    ensure!(!stop.is_committing(), "Výpočet už skončil.");
    let reporter = Reporter::new(progress, stop);
    let plan = plan(cfg, Target::Preview)?;
    let mut map = overview::Collector::default();
    let (summary, files) = calculate(&plan, &reporter, Some(&mut map))?;
    reporter.step("Dokončené", 100)?;
    Ok((summary, map.finish(), Draft::new(cfg, &plan, files)))
}

/// Fill one XLSX from the source measurements without generating intermediate
/// CSVs or map layers. Saving the draft remains an explicit, retryable step.
pub fn calculate_protocol(
    cfg: &Config,
    progress: &ActivityListener,
    stop: &Cancellation,
) -> Result<(Summary, Draft)> {
    prepare_protocol(cfg, progress, stop, None)
}

/// The desktop can print the same evaluation as the workbook without
/// constructing any intermediate CSV files.
pub fn calculate_protocol_with_map(
    cfg: &Config,
    progress: &ActivityListener,
    stop: &Cancellation,
) -> Result<(Summary, Vec<MapLayer>, Draft)> {
    let mut map = overview::Collector::default();
    let (summary, draft) = prepare_protocol(cfg, progress, stop, Some(&mut map))?;
    Ok((summary, map.finish(), draft))
}

fn prepare_protocol(
    cfg: &Config,
    progress: &ActivityListener,
    stop: &Cancellation,
    map: Option<&mut overview::Collector>,
) -> Result<(Summary, Draft)> {
    stop.check()?;
    ensure!(!stop.is_committing(), "Výpočet už skončil.");
    let reporter = Reporter::new(progress, stop);
    let plan = plan(cfg, Target::Protocol)?;
    let (summary, files) = calculate(&plan, &reporter, map)?;
    reporter.step("Dokončené", 100)?;
    Ok((summary, Draft::new(cfg, &plan, files)))
}

fn execute(
    cfg: &Config,
    progress: &Progress,
    stop: &Cancellation,
    map: Option<&mut overview::Collector>,
) -> Result<Summary> {
    stop.check()?;
    ensure!(
        !stop.is_committing(),
        "Na ďalší výpočet použi nový ovládač spracovania."
    );
    let callback = |event| {
        if let Activity::Phase(phase, percent) = event {
            progress(phase, percent);
        }
    };
    let progress = Reporter::new(&callback, stop);
    let plan = plan(cfg, Target::Direct)?;
    let (summary, mut files) = calculate(&plan, &progress, map)?;
    files.project_direct(&plan, stop)?;
    progress.step("Uloženie výstupov", 99)?;
    stop.start_commit()?;
    files.commit(&plan.dest)?;
    progress.step("Dokončené", 100)?;
    Ok(summary)
}

fn calculate(
    plan: &Plan,
    progress: &Reporter,
    map: Option<&mut overview::Collector>,
) -> Result<(Summary, export::Files)> {
    if plan.config.task().is_coverage() {
        return coverage::execute(plan, progress, map, None);
    }
    let prepared = prepare_legacy(plan, progress, None)?;
    finish_legacy(plan, progress, map, prepared)
}

fn finish_legacy(
    plan: &Plan,
    progress: &Reporter,
    map: Option<&mut overview::Collector>,
    prepared: Legacy,
) -> Result<(Summary, export::Files)> {
    let Plan {
        config: c, dest, ..
    } = plan;
    let Legacy {
        mut ds,
        rules,
        synchronized_nr,
        mut summary,
    } = prepared;
    if map.is_some() {
        ds.orient_map(c, progress.stop)?;
    }
    let mut files = plan.files()?;
    if c.frequency_mode_enabled {
        frequency::save(&ds, c, &rules, &mut summary, &mut files, progress, map)?;
        summary.frequency_5g_file = dest[0].clone();
        summary.frequency_lte_file = dest[1].clone();
    } else {
        standard::save(
            &ds,
            c,
            synchronized_nr,
            &mut summary,
            &mut files,
            progress,
            map,
        )?;
        summary.zones_file = dest[0].clone();
        summary.stats_file = dest[1].clone();
    }
    Ok((summary, files))
}

struct Legacy {
    ds: Dataset,
    rules: Vec<Rule>,
    synchronized_nr: Option<usize>,
    summary: Summary,
}
fn prepare_legacy(
    plan: &Plan,
    progress: &Reporter,
    mut review: Option<&mut Review>,
) -> Result<Legacy> {
    let Plan {
        config: c,
        paths,
        nsa,
        filters,
        ..
    } = plan;
    let stop = progress.stop;
    let freq = c.frequency_mode_enabled;
    let mut summary = Summary {
        include_empty_zones: c.include_empty_zones,
        ..Default::default()
    };
    progress.step("Načítanie meraní", 0)?;
    let mut table = load(paths, c, &mut summary, progress)?;
    if let Some(report) = &mut review {
        report.read = table.rows.len();
        report.source_rows = vec![0; paths.len()];
        for (i, row) in table.rows.iter().enumerate() {
            if i.is_multiple_of(4096) {
                stop.check()?;
            }
            report.source_rows[row.source] += 1;
        }
    }
    progress.step("Príprava meraní", 30)?;
    let intervals = timing::windows(&c.time_windows)?;
    if paths.len() > 1 || !intervals.is_empty() || c.mobile_mode_enabled {
        timing::stamp(&mut table, freq);
        if paths.len() > 1 {
            table.rows.sort_by_key(|r| r.time.unwrap_or(i64::MAX));
        }
        if !intervals.is_empty() {
            ensure!(
                table.rows.iter().any(|r| r.time.is_some()),
                "V meraniach chýbajú použiteľné časové údaje."
            )
        }
    }
    if !freq {
        table.number_rows(c, paths.len() > 1)?;
    }
    progress.step("Filtre", 38)?;
    let rules = filters::load(filters)?;
    if !freq {
        filters::apply(&mut table, &rules, c.keep_original_rows, stop)?;
    }
    let synchronized_nr = if c.mobile_mode_enabled {
        progress.step("Synchronizácia NSA LTE", 45)?;
        Some(mobile::sync(&mut table, c, paths, nsa, &rules, progress)?)
    } else {
        None
    };
    progress.step("Transformácia GPS", 52)?;
    // Fill one slot per input row, keeping source order for ties. Filtering
    // afterwards avoids per-worker intermediate buffers on very long tracks.
    let mut samples = vec![Sample::default(); table.rows.len()];
    samples
        .par_iter_mut()
        .zip(&table.rows)
        .enumerate()
        .try_for_each(|(i, (slot, r))| -> Result<()> {
            if i.is_multiple_of(4096) {
                stop.check()?;
            }
            slot.index = usize::MAX;
            let m = table.map(r);
            let Some(rsrp) = number(r.get(m.rsrp)) else {
                return Ok(());
            };
            let (a, b) = (r.get(m.lon).trim(), r.get(m.lat).trim());
            if a.is_empty() || b.is_empty() {
                return Ok(());
            }
            let (Some(x), Some(y)) = (number(a), number(b)) else {
                bail!(
                    "{} · Neplatná súradnica v riadku {}. Skontrolujte stĺpce GPS.",
                    paths[r.source],
                    r.original
                )
            };
            ensure!(
                x.abs() <= 180. && y.abs() <= 90.,
                "{} · Súradnica mimo rozsahu na riadku {}",
                paths[r.source],
                r.original
            );
            let xy = projection::forward(Point(x, y));
            ensure!(
                xy.0.is_finite() && xy.1.is_finite(),
                "Chyba transformácie GPS"
            );
            let (u, v) = xy.cell(c.zone_size_m);
            *slot = Sample {
                index: i,
                datum: i,
                xy,
                zone: Zone(u, v),
                distance: 0.,
                rsrp,
                sinr: number(r.get(m.sinr)),
            };
            Ok(())
        })?;
    if let Some(report) = review {
        for (i, (sample, r)) in samples.iter().zip(&table.rows).enumerate() {
            if i.is_multiple_of(4096) {
                stop.check()?;
            }
            if sample.index != usize::MAX {
                continue;
            }
            let m = table.map(r);
            let failure = if number(r.get(m.rsrp)).is_none() {
                Rejection::new(
                    m.rsrp,
                    "chýba alebo je chybný výkon",
                    "Očakávame číselný výkon v dBm.",
                )
            } else {
                let col = if r.get(m.lat).trim().is_empty() {
                    m.lat
                } else {
                    m.lon
                };
                Rejection::new(
                    col,
                    "chýba poloha GPS",
                    "Na umiestnenie bodu treba obe súradnice.",
                )
            };
            let cols = if freq {
                &table.schemas[r.source].columns
            } else {
                &table.columns
            };
            failure.record(report, cols, paths, r);
            report.diagnostics.invalid += 1;
        }
    }
    samples.retain(|s| s.index != usize::MAX);
    let mut ds = Dataset {
        table,
        samples,
        points: Default::default(),
        headings: vec![],
    };
    progress.step("Rozdelenie trasy", 68)?;
    if c.zone_mode == "segments" {
        route::assign(&mut ds, c, stop)?;
    }
    timing::cut(&mut ds, c, &intervals, &mut summary);
    if c.zone_mode != "segments" {
        for s in &ds.samples {
            ds.points.entry(s.zone).or_insert_with(|| {
                if c.zone_mode == "original" {
                    s.xy
                } else {
                    let Point(x, y) = s.zone.corner(c);
                    Point(x + c.zone_size_m / 2., y + c.zone_size_m / 2.)
                }
            });
        }
    }
    progress.step("Vyhodnotenie zón", 80)?;
    Ok(Legacy {
        ds,
        rules,
        synchronized_nr,
        summary,
    })
}

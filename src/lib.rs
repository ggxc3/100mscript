//! Shared local processing engine. No GUI or external processes are required.
use anyhow::{Context, Result, bail, ensure};
use rayon::prelude::*;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
    sync::LazyLock,
};
#[doc(hidden)]
pub mod blood;
mod config;
mod coverage;
mod csv_output;
use csv_output::CsvStream;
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
mod job;
use job::plan;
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
pub use filters::{FilterCondition, Rule as FilterRule, inspect_filter};
#[doc(hidden)]
pub use input::ColumnNames;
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
    let x = blood::number(s.trim().as_bytes());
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
    flow: blood::Workflow,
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
    if plan.flow.coverage != 0 {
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
    if plan.flow.frequency != 0 {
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
    let freq = plan.flow.frequency != 0;
    let mut summary = Summary {
        include_empty_zones: c.include_empty_zones,
        ..Default::default()
    };
    progress.step("Načítanie meraní", 0)?;
    let mut table = load(paths, c, &mut summary, progress)?;
    if let Some(report) = &mut review {
        report.read = table.rows.len();
        let mut counts = vec![0; paths.len()];
        let mut sources = Vec::with_capacity(table.rows.len().min(4096));
        for chunk in table.rows.chunks(4096) {
            stop.check()?;
            sources.clear();
            sources.extend(chunk.iter().map(|r| r.source as u64));
            blood::review_sources(&sources, &mut counts);
        }
        report.source_rows = counts.into_iter().map(|v| v as usize).collect();
    }
    progress.step("Príprava meraní", 30)?;
    let intervals = timing::windows(&c.time_windows)?;
    if plan.flow.stamp != 0 {
        timing::stamp(&mut table, freq);
        if plan.flow.sort_rows != 0 {
            timing::sort(&mut table.rows);
        }
        if plan.flow.require_time != 0 {
            ensure!(
                table.rows.iter().any(|r| r.time.is_some()),
                "V meraniach chýbajú použiteľné časové údaje."
            )
        }
    }
    if plan.flow.number_rows != 0 {
        table.number_rows(c, plan.flow.sort_rows != 0)?;
    }
    progress.step("Filtre", 38)?;
    let rules = filters::load(filters)?;
    if plan.flow.apply_rules != 0 {
        filters::apply(&mut table, &rules, c.keep_original_rows, stop)?;
    }
    let synchronized_nr = if plan.flow.sync_lte != 0 {
        progress.step("Synchronizácia NSA LTE", 45)?;
        Some(mobile::sync(&mut table, c, paths, nsa, &rules, progress)?)
    } else {
        None
    };
    progress.step("Transformácia GPS", 52)?;
    let samples = standard::prepare_samples(&table, paths, c, freq, review, stop)?;
    let mut ds = Dataset {
        table,
        samples,
        points: Default::default(),
        headings: vec![],
    };
    progress.step("Rozdelenie trasy", 68)?;
    if plan.flow.segments != 0 {
        route::assign(&mut ds, c, stop)?;
    }
    timing::cut(&mut ds, c, &intervals, &mut summary);
    if plan.flow.segments == 0 {
        standard::place_squares(&mut ds, c);
    }
    progress.step("Vyhodnotenie zón", 80)?;
    Ok(Legacy {
        ds,
        rules,
        synchronized_nr,
        summary,
    })
}

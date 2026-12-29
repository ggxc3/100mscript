//! Coverage jobs share the existing CSV reader, operator rules, route,
//! time exclusions, map collector and file replacement transaction.
use super::*;
mod aggregate;
mod geometry;
pub(crate) mod grid;
mod output;
mod radio;
mod workbook;
use aggregate::Survey;
pub use radio::{PAIRS, suggest_coverage, validate_coverage_mapping};
type Network = (u16, u16);

/// A typed context lets the desktop highlight the offending input without
/// interpreting localized file names or matching error strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverageInput {
    Main,
    Lte,
    Gsm,
    Grid,
    Template,
}

impl std::fmt::Display for CoverageInput {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Self::Main => "Hlavné meranie",
            Self::Lte => "Doplnkové meranie LTE",
            Self::Gsm => "Meranie GSM",
            Self::Grid => "Mriežka územia",
            Self::Template => "Šablóna XLSX",
        })
    }
}

pub(super) fn prepare(c: &mut Config, paths: &[String]) -> Result<Vec<String>> {
    let task = c.task();
    let opt = &mut c.coverage;
    let tech = opt.technology;
    c.include_empty_zones = true;
    ensure!(
        !c.mobile_mode_enabled || tech == Technology::Nsa,
        "Synchronizácia LTE patrí k 5G NSA."
    );
    ensure!(c.mobile_time_tolerance_ms >= 0, "Neplatná tolerancia v ms.");
    ensure!(
        opt.antenna_db.is_finite()
            && opt.building_db.is_finite()
            && opt.max_speed_kmh.is_none_or(|v| v.is_finite() && v >= 0.),
        "Skontroluj korekcie a rýchlosť."
    );
    ensure!(
        task != Mode::Points || opt.radius_m.is_finite() && opt.radius_m > 0.,
        "Polomer musí byť kladné číslo v m."
    );
    ensure!(
        !opt.contiguous_files || task == Mode::Coverage && c.zone_mode == "segments",
        "Spájať časti jednej jazdy možno iba pri úsekoch trasy."
    );
    ensure!(
        opt.start_segment.is_none() && opt.end_segment.is_none()
            || task == Mode::Coverage
                && c.zone_mode == "segments"
                && opt.start_segment.unwrap_or(0) <= opt.end_segment.unwrap_or(u64::MAX),
        "Skontroluj rozsah úsekov od začiatku po koniec."
    );
    let mut extra = Vec::new();
    opt.grid_file_path = opt.grid_file_path.trim().into();
    opt.municipality_code = opt.municipality_code.trim().into();
    if task == Mode::Area {
        ensure!(
            !opt.grid_file_path.is_empty(),
            "Pridaj definičný súbor mriežky UTM 34N."
        );
        extra.push(opt.grid_file_path.clone());
    } else {
        ensure!(
            opt.grid_file_path.is_empty() && opt.municipality_code.is_empty(),
            "Mriežka UTM patrí k územiu."
        );
    }
    let old_lte = unique(&c.mobile_nsa_lte_file_paths, &c.mobile_nsa_lte_file_path);
    ensure!(
        old_lte.is_empty() || opt.lte.input_file_paths.is_empty(),
        "LTE súbory zadaj len raz."
    );
    if !old_lte.is_empty() {
        opt.lte.input_file_paths = old_lte;
    }
    // A ROMES recording contains the anchors for its own NR samples. Preserve
    // the order of the stations and never guess a pairing for mixed inputs.
    if opt.lte.input_file_paths.is_empty()
        && (tech == Technology::Nsa
            || tech == Technology::Sa && task == Mode::Area && !opt.template_path.trim().is_empty())
        && paths.iter().all(|p| is_sqc(p))
    {
        opt.lte.input_file_paths = paths.to_vec();
    }
    for list in [&mut opt.lte.input_file_paths, &mut opt.gsm.input_file_paths] {
        let cleaned = unique(list, "");
        ensure!(
            cleaned.len() == list.len(),
            "Duplicitný alebo prázdny vstupný súbor."
        );
        *list = cleaned;
    }
    let lte = &opt.lte.input_file_paths;
    let gsm = &opt.gsm.input_file_paths;
    if task == Mode::Points && tech == Technology::Nsa {
        ensure!(
            lte.is_empty() || lte.len() == paths.len(),
            "Stanovištia NSA potrebujú po jednom LTE súbore ku každému 5G súboru v rovnakom poradí."
        );
    }
    let xlsx = |path: &str| {
        Path::new(path)
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("xlsx"))
    };
    opt.template_path = opt.template_path.trim().into();
    opt.workbook_path = opt.workbook_path.trim().into();
    let report = !opt.template_path.is_empty();
    if report {
        ensure!(
            task != Mode::Coverage,
            "Šablóna patrí k územiu alebo stanovištiam."
        );
        ensure!(
            xlsx(&opt.template_path) && (opt.workbook_path.is_empty() || xlsx(&opt.workbook_path)),
            "Šablóna a výsledný zošit musia byť .xlsx."
        );
        extra.push(opt.template_path.clone());
        if task == Mode::Area {
            ensure!(
                tech != Technology::Gsm && !gsm.is_empty(),
                "Pre protokol obce vyber LTE alebo 5G a pridaj aj merania GSM."
            );
            ensure!(
                tech == Technology::Lte || !lte.is_empty(),
                "Pre protokol 5G pridaj merania LTE."
            );
            ensure!(
                !opt.db || tech != Technology::Lte,
                "Šablóna DB potrebuje priame meranie 5G."
            );
        } else {
            ensure!(
                !opt.db && tech != Technology::Gsm,
                "Pre bodovú šablónu vyber LTE alebo 5G."
            );
        }
    } else {
        ensure!(
            opt.workbook_path.is_empty() && !opt.db,
            "Pre výstup Excelu pridaj šablónu .xlsx."
        );
    }
    ensure!(
        gsm.is_empty() || task == Mode::Area && report,
        "Doplnkové GSM súbory sú určené pre protokol obce."
    );
    ensure!(
        lte.is_empty()
            || tech == Technology::Nsa
            || tech == Technology::Sa && task == Mode::Area && report,
        "Doplnkové LTE súbory patria k NSA alebo protokolu 5G."
    );
    // Only the two radio streams of the same recording can share a path.
    // The primary already protects the file from output collisions.
    extra.extend(
        lte.iter()
            .filter(|file| !(is_sqc(file) && paths.contains(file)))
            .chain(gsm)
            .cloned(),
    );
    let mut used = paths.to_vec();
    for file in &extra {
        for input in &used {
            ensure!(
                file != input
                    && !(Path::new(file).exists()
                        && Path::new(input).exists()
                        && export::same(file, input)?),
                "Rovnaký súbor je vybraný dvakrát: {file}"
            );
        }
        used.push(file.clone());
    }
    for tech in [tech, Technology::Lte, Technology::Gsm] {
        let p = radio::Profile::new(c, tech);
        ensure!(
            p.inside.is_finite() && p.outside.is_finite() && p.quality.is_none_or(f64::is_finite),
            "Neplatné prahy alebo korekcie."
        );
    }
    Ok(extra)
}

pub(super) struct Located {
    out: Summary,
    grid: Option<grid::Grid>,
    batch: radio::Batch,
    sites: geometry::Sites,
}

struct Prepared<'a> {
    main: Located,
    lte: Option<Survey<'a>>,
    gsm: Option<Survey<'a>>,
}

fn read<'a>(
    plan: &'a Plan,
    progress: &Reporter,
    with_map: bool,
    review: Option<(&mut Review, &[String])>,
) -> Result<Prepared<'a>> {
    let Plan {
        config: c,
        paths,
        filters,
        dest,
        ..
    } = plan;
    let stop = progress.stop;
    let mut out = Summary {
        include_empty_zones: true,
        diagnostics: Some(Diagnostics::default()),
        ..Default::default()
    };
    if plan.target != Target::Protocol {
        out.zones_file.clone_from(&dest[0]);
        out.stats_file.clone_from(&dest[1]);
    }
    let opt = &c.coverage;
    if !opt.template_path.is_empty() {
        out.workbook_file
            .clone_from(dest.last().context("Chýba cieľ protokolu.")?);
    }
    progress.step("Príprava pokrytia", 0)?;
    let rules = filters::load(filters).context("Pravidlá sietí")?;
    let grid = if c.task() == Mode::Area {
        progress.step("Mriežka UTM 34N", 1)?;
        progress.file(Some(&opt.grid_file_path))?;
        Some(
            grid::Grid::read(c, stop)
                .with_context(|| opt.grid_file_path.clone())
                .context(CoverageInput::Grid)?,
        )
    } else {
        None
    };
    progress.file(None)?;
    let loader = radio::Loader {
        c,
        rules: &rules,
        progress,
    };
    let reporting = !opt.template_path.is_empty() && c.task() == Mode::Area;
    let auxiliary = |tech, paths: &[String], stage, out: &mut Summary| -> Result<_> {
        let profile = radio::Profile::new(c, tech);
        let mut batch = loader.read(
            paths,
            profile,
            stage,
            out.diagnostics.as_mut().unwrap(),
            None,
        )?;
        let sites = geometry::locate(
            &mut batch,
            c,
            paths,
            grid.as_ref(),
            out,
            with_map && reporting,
            stop,
        )?;
        if reporting {
            ensure!(
                !sites.is_empty(),
                "{} · v mriežke nie sú platné merania pre protokol.",
                tech.label()
            );
        }
        Ok((profile, batch, sites))
    };
    let lte_paths = &opt.lte.input_file_paths;
    let lte = if !lte_paths.is_empty() && c.task() != Mode::Coverage {
        let (p, b, s) =
            auxiliary(Technology::Lte, lte_paths, (3, 20), &mut out).context(CoverageInput::Lte)?;
        Some(Survey::from_batch(c, p, lte_paths, b, s, None, stop)?)
    } else {
        None
    };
    let gsm = if reporting {
        let files = &opt.gsm.input_file_paths;
        let (p, b, s) =
            auxiliary(Technology::Gsm, files, (21, 35), &mut out).context(CoverageInput::Gsm)?;
        Some(Survey::from_batch(c, p, files, b, s, None, stop)?)
    } else {
        None
    };
    let profile = radio::Profile::new(c, opt.technology);
    let mut batch = loader
        .read(
            paths,
            profile,
            if reporting {
                (36, 60)
            } else if lte.is_some() {
                (21, 60)
            } else {
                (3, 40)
            },
            out.diagnostics.as_mut().unwrap(),
            review,
        )
        .context(CoverageInput::Main)?;
    let timed_nsa = c.task() == Mode::Coverage && opt.technology == Technology::Nsa;
    if timed_nsa {
        geometry::synchronize(
            &loader,
            &mut batch,
            lte_paths,
            out.diagnostics.as_mut().unwrap(),
        )?;
    }
    progress.step("Priradenie meraní", 62)?;
    let sites = geometry::locate(
        &mut batch,
        c,
        paths,
        grid.as_ref(),
        &mut out,
        with_map,
        stop,
    )?;
    // Only diagnose operators with a retained 5G measurement. A matching
    // LTE indication outside the selected route/time range must not hide this.
    if timed_nsa && !lte_paths.is_empty() {
        let mut confirmed = BTreeMap::<Network, bool>::new();
        for (i, s) in batch.ds.samples.iter().enumerate() {
            if i.is_multiple_of(4096) {
                stop.check()?;
            }
            let d = &batch.data[s.datum];
            *confirmed.entry(d.network).or_default() |= d.nr;
        }
        let warnings = &mut out.diagnostics.as_mut().unwrap().warnings;
        for ((mcc, mnc), ok) in confirmed {
            if !ok {
                warnings.push(format!(
                    "5G NSA · {mcc}/{mnc} · Ani jedno meranie 5G nemá v okne ±{} ms potvrdenie z LTE tej istej siete. Skontrolujte čas a príznak „5G NR“ v meraní LTE.",
                    c.mobile_time_tolerance_ms
                ));
            }
        }
    }
    Ok(Prepared {
        main: Located {
            out,
            grid,
            batch,
            sites,
        },
        lte,
        gsm,
    })
}

fn check_sites(plan: &Plan, sites: &geometry::Sites, out: &Summary) -> Result<()> {
    let c = &plan.config;
    let opt = &c.coverage;
    let paths = &plan.paths;
    if sites.is_empty() {
        let d = out.diagnostics.as_ref().unwrap();
        bail!(
            "Žiadne použiteľné merania. Chybné riadky {}, mimo mriežky {}, mimo obce {}, mimo polomeru {}. Skontroluj aj čas a rozsah. {}",
            d.invalid,
            d.outside_grid,
            d.outside_municipality,
            d.outside_radius,
            d.examples.join(" · ")
        );
    }
    if c.task() == Mode::Points {
        for (i, path) in paths.iter().enumerate() {
            ensure!(
                sites.contains_key(&Zone(i as i64 + 1, 0)),
                "Stanovište č. {} nemá platné meranie v polomere {} m ({path}).",
                i + 1,
                opt.radius_m
            );
        }
    }
    Ok(())
}

pub(super) fn inspect(
    plan: &Plan,
    inactive: &[String],
    progress: &Reporter,
    retain: bool,
) -> Result<(Review, Option<Located>)> {
    let mut review = Review::default();
    let template = &plan.config.coverage.template_path;
    if !template.is_empty() {
        progress.step("Kontrola šablóny XLSX", 0)?;
        progress.file(Some(template))?;
        workbook::check(&plan.config, plan.paths.len(), progress.stop)
            .with_context(|| template.clone())
            .context(CoverageInput::Template)?;
        progress.file(None)?;
    }
    // Auxiliary surveys already contain threshold-dependent winners. Never
    // reuse those when a user changes conditions after reviewing the data.
    let keep = retain
        && template.is_empty()
        && (plan.config.task() == Mode::Coverage
            || plan.config.coverage.lte.input_file_paths.is_empty());
    let Prepared { mut main, lte, gsm } =
        read(plan, progress, keep, Some((&mut review, inactive)))?;
    let Located {
        out, batch, sites, ..
    } = &mut main;
    review.blocked = check_sites(plan, sites, out).err().map(|e| e.to_string());
    review.sites = sites.len();
    review.assignments = batch.ds.samples.len();
    review.excluded = out.excluded_measurements;
    review.diagnostics = if keep {
        out.diagnostics.clone().unwrap()
    } else {
        out.diagnostics.take().unwrap()
    };
    if plan.config.coverage.technology == Technology::Nsa
        && plan.config.coverage.lte.input_file_paths.is_empty()
    {
        review.diagnostics.warnings.push("Chýba meranie LTE. Bez neho nevyhovie žiadne miesto pre 5G NSA, aj keď má silný signál 5G.".into());
    }
    for (i, s) in batch.ds.samples.iter().enumerate() {
        if i.is_multiple_of(4096) {
            progress.stop.check()?;
        }
        *review
            .networks
            .entry(batch.data[s.datum].network)
            .or_default() += 1;
    }
    review
        .suggestions
        .sort_by_key(|s| std::cmp::Reverse(s.recovered));
    let cache =
        (keep && lte.is_none() && gsm.is_none() && review.blocked.is_none()).then_some(main);
    Ok((review, cache))
}

pub(super) fn execute(
    plan: &Plan,
    progress: &Reporter,
    map: Option<&mut overview::Collector>,
    checked: Option<Located>,
) -> Result<(Summary, export::Files)> {
    let Plan {
        config: c, paths, ..
    } = plan;
    let opt = &c.coverage;
    let stop = progress.stop;
    let reporting = !opt.template_path.is_empty() && c.task() == Mode::Area;
    let lte_paths = &opt.lte.input_file_paths;
    let profile = radio::Profile::new(c, opt.technology);
    let Prepared { main, lte, gsm } = if let Some(mut main) = checked {
        main.out.zones_file.clone_from(&plan.dest[0]);
        main.out.stats_file.clone_from(&plan.dest[1]);
        Prepared {
            main,
            lte: None,
            gsm: None,
        }
    } else {
        read(plan, progress, map.is_some(), None)?
    };
    let Located {
        mut out,
        grid,
        batch,
        sites,
    } = main;
    check_sites(plan, &sites, &out)?;
    progress.step("Výber buniek", 73)?;
    let main = Survey::from_batch(c, profile, paths, batch, sites, lte.as_ref(), stop)?;
    out.unique_zones = main.sites.len();
    out.exported_zones = out.unique_zones;
    out.unique_operators = main.operators.len();
    out.total_zone_rows = main.winners.len();
    let diag = out.diagnostics.as_mut().unwrap();
    if opt.technology == Technology::Nsa {
        diag.missing_anchor = main.winners.values().filter(|w| !w.anchor.outside).count();
        if lte_paths.is_empty() {
            diag.warnings
                .push("Bez meraní LTE ostáva 5G NSA nepokryté.".into());
        }
    }
    progress.step("Vyhodnotenie pokrytia", 81)?;
    let mut surveys = vec![&main];
    if reporting {
        surveys.extend(lte.iter());
        surveys.extend(gsm.iter());
    }
    for survey in &surveys {
        survey.stats(false, grid.as_ref(), &mut out, stop)?;
    }
    if reporting && opt.technology == Technology::Lte {
        main.stats(true, grid.as_ref(), &mut out, stop)?;
    }
    out.operator_stats = out
        .coverage_stats
        .iter()
        .take(out.unique_operators)
        .map(|s| OperatorStats {
            mcc: s.mcc.to_string(),
            mnc: s.mnc.to_string(),
            good: s.outside,
            bad: s.zones - s.outside,
        })
        .collect();
    let mut files = plan.files()?;
    if let Some(plot) = map {
        let combined =
            plan.target != Target::Direct || c.coverage_export != CoverageExport::Operators;
        output::collect_map(
            &surveys,
            plot,
            combined,
            reporting && opt.technology == Technology::Lte,
            stop,
        )?;
    }
    if plan.target != Target::Protocol {
        progress.step("Export pre QGIS", 85)?;
        output::write(
            plan,
            &surveys,
            grid.as_ref(),
            &mut out,
            &mut files,
            progress,
        )?;
    }
    if !opt.template_path.is_empty() {
        progress.step("Vyplnenie Excelu", 94)?;
        progress.file(Some(&c.coverage.template_path))?;
        workbook::write(
            c,
            &surveys,
            &mut out,
            files.0.last_mut().context("Chýba výstupný zošit.")?,
            stop,
        )
        .with_context(|| opt.template_path.clone())
        .context(CoverageInput::Template)?;
        progress.file(None)?;
    }
    Ok((out, files))
}

/// Explain a selected average against the actual profile used in the run.
/// The same floating point boundary is used for classification and display.
#[derive(Clone, Copy, Debug)]
pub struct SignalLimits {
    pub max_speed_kmh: Option<f64>,
    pub power: f64,
    pub quality: Option<f64>,
}
impl SignalLimits {
    pub fn from_config(c: &Config, technology: Technology, indoor: bool) -> Self {
        let p = radio::Profile::new(c, technology);
        Self {
            max_speed_kmh: p.speed,
            power: if indoor { p.inside } else { p.outside },
            quality: p.quality,
        }
    }
    pub fn power_deficit(self, power: f64) -> Option<f64> {
        (!aggregate::reaches(power, self.power)).then_some(self.power - power)
    }
}
impl Summary {
    /// Detail rows and generated rows for an export choice. NR indication
    /// lives in columns on LTE rows and is not another physical measurement.
    pub fn coverage_csv_counts(&self, scope: CoverageExport) -> (usize, usize) {
        let by_network = self
            .coverage_stats
            .iter()
            .map(|s| &s.totals)
            .filter(|_| scope.includes(false));
        let combined = self
            .overall_coverage
            .iter()
            .filter(|_| scope.includes(true));
        by_network
            .chain(combined)
            .filter(|s| s.technology != aggregate::INDICATION)
            .fold((0, 0), |(rows, missing), s| {
                (rows + s.zones, missing + s.missing)
            })
    }
}

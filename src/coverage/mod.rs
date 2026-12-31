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

pub(super) fn check_files(
    c: &Config,
    paths: &[String],
    flow: &blood::Workflow,
) -> Result<Vec<String>> {
    let opt = &c.coverage;
    let tech = opt.technology;
    let lte = &opt.lte.input_file_paths;
    let gsm = &opt.gsm.input_file_paths;
    let mut extra = Vec::new();
    if flow.grid != 0 {
        extra.push(opt.grid_file_path.clone());
    }
    if flow.emit_xlsx != 0 {
        extra.push(opt.template_path.clone());
    }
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
            blood::review_thresholds(&p.limits, p.quality.is_some().into()) != 0,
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
    mut review: Option<(&mut Review, &[String])>,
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
    if plan.flow.emit_csv != 0 {
        out.zones_file.clone_from(&dest[0]);
        out.stats_file.clone_from(&dest[1]);
    }
    let opt = &c.coverage;
    if plan.flow.emit_xlsx != 0 {
        out.workbook_file
            .clone_from(dest.last().context("Chýba cieľ protokolu.")?);
    }
    progress.step("Príprava pokrytia", 0)?;
    let rules = filters::load(filters).context("Pravidlá sietí")?;
    let grid = if plan.flow.grid != 0 {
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
    let reporting = plan.flow.reporting != 0;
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
    let lte = if plan.flow.load_lte != 0 {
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
            (plan.flow.main_from.into(), plan.flow.main_to.into()),
            out.diagnostics.as_mut().unwrap(),
            review.as_mut().map(|(r, paths)| (&mut **r, *paths)),
        )
        .context(CoverageInput::Main)?;
    let timed_nsa = plan.flow.sync_lte != 0;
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
    if review.is_some() || plan.flow.diagnose_nsa != 0 {
        let warnings = &mut out.diagnostics.as_mut().unwrap().warnings;
        for group in batch.reviewed(stop)? {
            let (mcc, mnc) = aggregate::unpack(group.network);
            if let Some((r, _)) = &mut review {
                r.networks.insert((mcc, mnc), group.assignments as usize);
            }
            if plan.flow.diagnose_nsa != 0 && group.confirmed == 0 {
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
    let mut keys = vec![];
    let count = if plan.flow.stations != 0 {
        keys.extend(sites.keys().filter_map(|&Zone(i, b)| (b == 0).then_some(i)));
        paths.len()
    } else {
        0
    };
    match blood::review_sites(sites.len() as u64, count as u64, &keys) {
        -1 => {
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
        0 => (),
        i => bail!(
            "Stanovište č. {} nemá platné meranie v polomere {} m ({}).",
            i,
            opt.radius_m,
            paths[i as usize - 1]
        ),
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
    if plan.flow.emit_xlsx != 0 {
        progress.step("Kontrola šablóny XLSX", 0)?;
        progress.file(Some(template))?;
        workbook::check(&plan.config, plan.paths.len(), progress.stop)
            .with_context(|| template.clone())
            .context(CoverageInput::Template)?;
        progress.file(None)?;
    }
    // Auxiliary surveys already contain threshold-dependent winners. Never
    // reuse those when a user changes conditions after reviewing the data.
    let keep = retain && plan.flow.reusable != 0;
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
    if plan.flow.missing_lte != 0 {
        review.diagnostics.warnings.push("Chýba meranie LTE. Bez neho nevyhovie žiadne miesto pre 5G NSA, aj keď má silný signál 5G.".into());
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
    let reporting = plan.flow.reporting != 0;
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
    if plan.flow.count_anchors != 0 {
        diag.missing_anchor = main.winners.values().filter(|w| !w.anchor.outside).count();
        if plan.flow.missing_lte != 0 {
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
    if plan.flow.lte_report != 0 {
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
        let combined = plan.flow.combined_map != 0;
        output::collect_map(&surveys, plot, combined, plan.flow.lte_report != 0, stop)?;
    }
    if plan.flow.emit_csv != 0 {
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
    if plan.flow.emit_xlsx != 0 {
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

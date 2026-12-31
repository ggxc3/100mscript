//! QGIS result and statistic records are constructed and formatted in Blood.
//! File ownership and progress notifications stay on the processing thread.
use super::*;
use aggregate::{MISSING_GSM, MISSING_POWER, MISSING_QUALITY};
use blood::{ReportCell, ReportDatum, ReportSchema, ReportSite, ReportSource};
use input::ColumnNames;

struct Headers {
    layout: ReportSchema,
    columns: Vec<String>,
    sources: Vec<ReportSource>,
}

fn headers(
    surveys: &[&Survey],
    segments: bool,
    extended: bool,
    signals: &mut Vec<String>,
) -> Result<Headers> {
    let mut names = ColumnNames::from_iter(grid::LABELS.into_iter().chain(radio::PAIRS));
    let mut sources = Vec::new();
    for survey in surveys {
        for i in 0..survey.power_names.len() {
            names.push(&survey.power_names[i]);
            names.push(&survey.quality_names[i]);
            names.push(&survey.frequency_names[i]);
            sources.push(ReportSource {
                tech: survey.profile.tech.wire(),
                ..Default::default()
            });
        }
    }
    let mut layout = ReportSchema {
        power_missing: MISSING_POWER,
        quality_missing: MISSING_QUALITY,
        gsm_missing: MISSING_GSM,
        segmented: segments.into(),
        extended: extended.into(),
        ..Default::default()
    };
    // Two custom titles per source may need an additional "RSRP (...)" or
    // "SINR (...)" qualifier. The two fixed header sets take under 1 KiB.
    let mut text = vec![0; names.data.len() + 4096 + 16 * sources.len()];
    let mut ends = vec![0; 96 + 2 * sources.len()];
    let n = blood::report_schema(
        &surveys[0].profile.limits,
        &mut layout,
        &names.data,
        &names.ends,
        &mut sources,
        &mut text,
        &mut ends,
    );
    ensure!(n > 0, "Príliš veľa stĺpcov vo výstupe.");
    let names = std::str::from_utf8(&text[..n as usize])?;
    let mut start = 0;
    let columns = ends[..(layout.width + layout.stats) as usize]
        .iter()
        .map(|&end| {
            let value = &names[start..end as usize];
            start = end as usize;
            value.to_owned()
        })
        .collect::<Vec<_>>();
    for src in &sources {
        for i in [src.power, src.quality] {
            if i != 0 && !signals.contains(&columns[i as usize]) {
                signals.push(columns[i as usize].clone());
            }
        }
    }
    Ok(Headers {
        layout,
        columns,
        sources,
    })
}

fn plmn((a, b): Network) -> u32 {
    u32::from(a) * 1000 + u32::from(b)
}
fn mask(flags: aggregate::Conditions) -> u8 {
    u8::from(flags.outside) | (u8::from(flags.inside) << 1)
}

pub(super) fn write(
    plan: &Plan,
    surveys: &[&Survey],
    grid: Option<&grid::Grid>,
    out: &mut Summary,
    files: &mut export::Files,
    progress: &Reporter,
) -> Result<()> {
    let c = &plan.config;
    // Private drafts carry both scopes so later edits leave the inputs alone.
    let scope = if plan.target == Target::Preview {
        CoverageExport::Both
    } else {
        c.coverage_export
    };
    let extended = scope.includes(true);
    let Headers {
        layout,
        columns,
        sources,
    } = headers(
        surveys,
        c.zone_mode == "segments",
        extended,
        &mut out.signal_columns,
    )?;
    let (main_header, stats_header) = columns.split_at(layout.width as usize);
    let mut csv = CsvStream::new(&mut files.0[0]);
    csv.line(main_header.iter().map(String::as_str), false)?;
    let mut cells = vec![ReportCell::default(); main_header.len()];
    let total: usize = surveys
        .iter()
        .map(|s| s.sites.len() * s.operators.len())
        .sum();
    let mut processed = 0usize;
    let mut offset = 0;
    for &survey in surveys {
        let p = survey.profile;
        let files = survey
            .paths
            .iter()
            .map(|path| {
                Path::new(path)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
            })
            .collect::<Vec<_>>();
        let mut layers = blood::ReportDisplay::default();
        blood::report_map(
            p.tech.wire(),
            0,
            (layout.indication != 0).into(),
            &mut layers,
        );
        let mut extra = [f64::NAN; 12];
        for (i, (&zone, site)) in survey.sites.iter().enumerate() {
            if i.is_multiple_of(512) {
                progress.step("Export pre QGIS", 85 + 8 * processed / total.max(1))?;
            }
            processed += survey.operators.len();
            let id = if c.task() == Mode::Coverage {
                zone.label(c)
            } else {
                zone.0.to_string()
            };
            let mut location = ReportSite {
                x: site.xy.0,
                y: site.xy.1,
                latitude: site.gps.1,
                longitude: site.gps.0,
                ..Default::default()
            };
            let mut labels = [""; 5];
            if let (Some(grid), Some(cell)) = (grid, site.cell) {
                location.residents = cell.residents;
                (location.east, location.north) = cell.center;
                for (to, label) in labels.iter_mut().zip(grid.labels(cell)) {
                    *to = label;
                }
            }
            if layout.route != 0 {
                let (route, local) = out
                    .diagnostics
                    .as_ref()
                    .and_then(|d| d.route_segment(zone.0 as u64))
                    .context("Chýba začiatok trasy.")?;
                location.route = route as u64;
                location.local = local;
            }
            // Combined results retain the chosen operator's entire row.
            // No operator is fabricated for a segment with zero samples.
            let combined = extended.then(|| {
                let (counts, best) = survey.selection(zone, false);
                (best, Some(counts))
            });
            let networks = survey
                .operators
                .iter()
                .copied()
                .filter(|_| scope.includes(false))
                .map(|n| (Some(n), None));
            for (network, union) in combined.into_iter().chain(networks) {
                let mut row = ReportDatum {
                    network: network.map_or(0, plmn),
                    ..Default::default()
                };
                if let Some(a) = union {
                    row.combined = 1;
                    row.measured = a.measured as u64;
                    row.outside = a.outside as u64;
                    row.inside = a.inside as u64;
                }
                let winner = network.and_then(|n| survey.winners.get(&(zone, n)));
                if let Some(v) = winner {
                    row.pci = v.pci.map_or(0, |pci| u32::from(pci) + 1);
                    row.hz = v.hz.unwrap_or(f64::NAN);
                    row.frequency = v.frequency;
                    row.power = v.power;
                    row.quality = v.quality.unwrap_or(f64::NAN);
                    row.samples = v.count as u64;
                    row.row = v.stamp.row as u64;
                    row.nr = v.nr.into();
                    row.pass = mask(v.pass);
                    row.anchor = mask(v.anchor);
                    for (to, from) in extra.iter_mut().zip(&v.extra) {
                        *to = from.unwrap_or(f64::NAN);
                    }
                }
                if layers.derived != 0
                    && let Some(n) = network
                {
                    row.indication = mask(survey.indication((zone, n)));
                }
                let stamp = winner.map(|v| &v.stamp).or(site.first.as_ref());
                let source = stamp.map_or(site.signal_source, |v| v.source);
                blood::report_row(
                    &layout,
                    &p.limits,
                    &sources[offset + source],
                    &location,
                    &row,
                    &extra,
                    &mut cells,
                );
                csv.report(
                    &mut cells,
                    &[
                        &id,
                        p.tech.label(),
                        stamp.map_or("", |v| &v.date),
                        stamp.map_or("", |v| &v.time),
                        stamp.map_or("", |v| &files[v.source]),
                        &survey.power_names[source],
                        &survey.quality_names[source],
                        labels[0],
                        labels[1],
                        labels[2],
                        labels[3],
                        labels[4],
                    ],
                )?;
            }
        }
        offset += survey.power_names.len();
    }
    (out.exported_rows, out.generated_rows) = out.coverage_csv_counts(c.coverage_export);
    csv.flush()?;
    drop(csv);

    let mut stats = CsvStream::new(&mut files.0[1]);
    stats.line(stats_header.iter().map(String::as_str), false)?;
    cells.resize(stats_header.len(), ReportCell::default());
    let mut write_stats = |s: &CoverageTotals, network: u32, code: &str, scope: u8| -> Result<()> {
        blood::report_total(&layout, &blood::Totals::from(s), network, scope, &mut cells);
        stats.report(&mut cells, &[&s.technology, code])
    };
    if scope.includes(false) {
        for s in &out.coverage_stats {
            write_stats(s, plmn((s.mcc, s.mnc)), &c.coverage.municipality_code, 0)?;
        }
    }
    if extended {
        for s in &out.overall_coverage {
            let towns: Vec<_> = out
                .municipal_coverage
                .iter()
                .filter(|r| r.totals.technology == s.technology)
                .collect();
            let municipality = if towns.len() == 1 {
                &towns[0].code
            } else {
                &c.coverage.municipality_code
            };
            write_stats(s, 0, municipality, 1)?;
            if towns.len() > 1 {
                for town in towns {
                    progress.stop.check()?;
                    write_stats(&town.totals, 0, &town.code, 2)?;
                }
            }
        }
    }
    stats.flush()?;
    Ok(())
}

/// Collect the same radio decisions for CSV jobs and XLSX-only protocols.
/// A map exists independently of which columns will be kept on disk.
pub(super) fn collect_map(
    surveys: &[&Survey],
    plot: &mut overview::Collector,
    combined: bool,
    indication: bool,
    stop: &Cancellation,
) -> Result<()> {
    for survey in surveys {
        let tech = survey.profile.tech;
        let mut display = blood::ReportDisplay::default();
        blood::report_map(
            tech.wire(),
            combined.into(),
            indication.into(),
            &mut display,
        );
        let nsa = display.anchor != 0;
        for (i, (&zone, site)) in survey.sites.iter().enumerate() {
            if i.is_multiple_of(1024) {
                stop.check()?;
            }
            let area = site.cell.map(|cell| (cell.center, cell.residents));
            for &network in &survey.operators {
                let w = survey.winners.get(&(zone, network));
                let reading = w.map_or(Reading::Generated, |v| Reading::Coverage {
                    power: v.power,
                    sinr: v.quality,
                    outside: v.pass.outside,
                    inside: v.pass.inside,
                    lte: nsa.then_some((v.anchor.outside, v.anchor.inside)),
                });
                let marker = plot.record(
                    (&network.0.to_string(), &network.1.to_string()),
                    Some(tech.label()),
                    zone,
                    site.xy,
                    reading,
                );
                let heading = w.and_then(|v| v.stamp.heading);
                marker.heading = heading;
                marker.detail = MarkerDetail {
                    best_network: None,
                    source: w.map(|v| (v.stamp.source, v.stamp.row)),
                    radius_counts: site.radius_counts,
                    samples: w.map_or(0, |v| v.count),
                    frequency_hz: w.and_then(|v| v.hz),
                    pci: w.and_then(|v| v.pci),
                    nr: w.filter(|_| display.nr != 0).map(|v| v.nr),
                    area,
                };
                if display.derived != 0 {
                    // LTE's NR flag may be provided by a different LTE cell
                    // from the winning one. Do not assign it the winner's power.
                    let ok = survey.indication((zone, network));
                    let reading = if w.is_none() {
                        Reading::Generated
                    } else {
                        Reading::Indication {
                            outside: ok.outside,
                            inside: ok.inside,
                        }
                    };
                    let point = plot.record(
                        (&network.0.to_string(), &network.1.to_string()),
                        Some(aggregate::INDICATION),
                        zone,
                        site.xy,
                        reading,
                    );
                    point.heading = heading;
                    point.detail.area = area;
                }
            }
            for i in 0..display.combined {
                let via_lte = i != 0;
                let (a, best) = survey.selection(zone, via_lte);
                let reading = Reading::Combined {
                    measured: a.measured,
                    outside: a.outside,
                    inside: a.inside,
                };
                let label = if via_lte {
                    aggregate::INDICATION
                } else {
                    tech.label()
                };
                let marker = plot.record(("", ""), Some(label), zone, site.xy, reading);
                marker.heading = match best {
                    Some(network) => survey.winners[&(zone, network)].stamp.heading,
                    None => site.heading,
                };
                marker.detail.best_network = best;
                marker.detail.area = area;
            }
        }
    }
    Ok(())
}

impl From<&CoverageTotals> for blood::Totals {
    fn from(s: &CoverageTotals) -> Self {
        Self {
            zones: s.zones as u64,
            missing: s.missing as u64,
            outside: s.outside as u64,
            inside: s.inside as u64,
            people: s.residents,
            outside_people: s.residents_outside,
            inside_people: s.residents_inside,
            pct_out: s.outside_percent,
            pct_in: s.inside_percent,
            pct_out_people: s.residents_outside_percent.unwrap_or(f64::NAN),
            pct_in_people: s.residents_inside_percent.unwrap_or(f64::NAN),
        }
    }
}

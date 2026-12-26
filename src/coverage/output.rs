use super::*;
use aggregate::{MISSING_GSM, MISSING_POWER, MISSING_QUALITY};
fn yes(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}
fn decimal(n: Option<f64>) -> String {
    n.map(|v| format!("{v:.2}")).unwrap_or_default()
}
fn name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

// Resolve the actual signal once per input schema. The six standard NR
// pairs keep their existing positions. SS, NRSS and manually mapped names
// may require additional columns, including in mixed LTE/NR exports.
fn signal_column(
    header: &mut Vec<String>,
    first_pair: usize,
    metric: &str,
    name: &str,
) -> Option<usize> {
    if name.is_empty() {
        return None;
    }
    let key = token(name);
    if key == token(metric) {
        return header.iter().position(|v| v == metric);
    }
    if let Some(i) = header[first_pair..].iter().position(|v| token(v) == key) {
        return Some(first_pair + i);
    }
    // A custom input name must never overwrite e.g. ID or Scope.
    let label = if header[..first_pair].iter().any(|v| v == name) || EXTENDED.contains(&name) {
        format!("{metric} ({name})")
    } else {
        name.to_owned()
    };
    if let Some(i) = header.iter().position(|v| v == &label) {
        return Some(i);
    }
    header.push(label);
    Some(header.len() - 1)
}

const EXTENDED: [&str; 4] = [
    "Networks_measured",
    "Networks_outside",
    "Networks_inside",
    "Scope",
];

pub(super) fn write(
    plan: &Plan,
    surveys: &[&Survey],
    grid: Option<&grid::Grid>,
    out: &mut Summary,
    files: &mut export::Files,
    progress: &Reporter,
) -> Result<()> {
    let c = &plan.config;
    // Private drafts carry both scopes. Saving can change scope and columns
    // without re-reading the original measurements or modifying the draft.
    let scope = if plan.target == Target::Preview {
        CoverageExport::Both
    } else {
        c.coverage_export
    };
    let extended = scope != CoverageExport::Operators;
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(&mut files.0[0]);
    let mut header = vec![
        "ID",
        "Technology",
        "MCC",
        "MNC",
        "X_SJTSK",
        "Y_SJTSK",
        "Latitude",
        "Longitude",
        "PCI",
        "Frequency",
        "Channel",
        "RSRP",
        "SINR",
        "5G NR",
        "Samples",
        "Generated",
        "Outside",
        "Inside",
        "LTE_Outside",
        "LTE_Inside",
        "Date",
        "Time",
        "Source",
        "Row",
        "Power_column",
        "SINR_column",
        "Power_threshold",
        "SINR_threshold",
        "Antenna_dB",
        "Building_dB",
        "Use_SINR",
    ];
    let area = c.task() == Mode::Area;
    let segments = c.task() == Mode::Coverage && c.zone_mode == "segments";
    let indication = area && surveys.iter().any(|s| s.profile.tech == Technology::Lte);
    let gsm = surveys.iter().any(|s| s.profile.tech == Technology::Gsm);
    let nr = matches!(c.coverage.technology, Technology::Nsa | Technology::Sa);
    if area {
        header.extend(["POCET_OBYV", "X_UTM", "Y_UTM"]);
        header.extend(grid::LABELS);
    }
    if indication {
        header.extend(["NR_from_LTE_Outside", "NR_from_LTE_Inside"]);
    }
    if segments {
        header.extend(["Route", "Route_segment"]);
    }
    if gsm {
        header.extend(["TotalPower", "SCHPower", "GSM_dBm"]);
    }
    let mut fields = header.into_iter().map(str::to_owned).collect::<Vec<_>>();
    let first_pair = fields.len();
    if nr {
        for p in radio::PAIRS {
            fields.extend([format!("{p}-RSRP"), format!("{p}-SINR")]);
        }
    }
    let mut signals = Vec::with_capacity(surveys.len());
    for survey in surveys {
        let mut sources = Vec::with_capacity(survey.power_names.len());
        for (power, quality) in survey.power_names.iter().zip(&survey.quality_names) {
            let pair = [("RSRP", power), ("SINR", quality)].map(|(metric, name)| {
                if survey.profile.tech == Technology::Gsm {
                    return None;
                }
                let index = signal_column(&mut fields, first_pair, metric, name)?;
                if !out.signal_columns.contains(&fields[index]) {
                    out.signal_columns.push(fields[index].clone());
                }
                Some(index)
            });
            sources.push(pair);
        }
        signals.push(sources);
    }
    let normal = fields.len();
    if extended {
        fields.extend(EXTENDED.map(str::to_owned));
    }
    csv.write_record(&fields)?;
    let total: usize = surveys
        .iter()
        .map(|s| s.sites.len() * s.operators.len())
        .sum();
    let mut processed = 0usize;
    for (&survey, signals) in surveys.iter().zip(signals) {
        let p = survey.profile;
        let tech = p.tech;
        let is_gsm = tech == Technology::Gsm;
        let nsa = tech == Technology::Nsa;
        let is_nr = matches!(tech, Technology::Nsa | Technology::Sa);
        for (i, (&zone, site)) in survey.sites.iter().enumerate() {
            let id = if c.task() == Mode::Coverage {
                zone.label(c)
            } else {
                zone.0.to_string()
            };
            let Point(x, y) = site.xy;
            if i.is_multiple_of(512) {
                progress.step("Export pre QGIS", 85 + 8 * processed / total.max(1))?;
            }
            processed += survey.operators.len();
            // Write the same row for the chosen PLMN as in operator mode.
            // Only the counts and Scope identify the additional row. If
            // the entire segment is empty, do not invent an operator.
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
                let (mcc, mnc) = network
                    .map(|(a, b)| (a.to_string(), b.to_string()))
                    .unwrap_or_default();
                let w = network.and_then(|key| survey.winners.get(&(zone, key)));
                let missing = w.is_none();
                let pass = w.map(|v| v.pass).unwrap_or_default();
                let power =
                    w.map(|v| v.power)
                        .unwrap_or(if is_gsm { MISSING_GSM } else { MISSING_POWER });
                let quality = w.map_or(Some(MISSING_QUALITY), |v| v.quality);
                let stamp = w.map(|v| &v.stamp).or(site.first.as_ref());
                let source = stamp.map_or(site.signal_source, |v| v.source);
                let flags = |v: bool| {
                    if nsa && network.is_some() {
                        yes(v).to_owned()
                    } else {
                        String::new()
                    }
                };
                let nr_flag = if (nsa || tech == Technology::Lte) && network.is_some() {
                    yes(w.is_some_and(|v| v.nr)).to_owned()
                } else {
                    String::new()
                };
                let channel = matches!(
                    token(&survey.frequency_names[source]).as_str(),
                    "earfcn" | "nrarfcn" | "arfcn"
                );
                fields.clear();
                fields.extend([
                    id.clone(),
                    tech.label().into(),
                    mcc,
                    mnc,
                    format!("{x:.3}"),
                    format!("{y:.3}"),
                    format!("{:.8}", site.gps.1),
                    format!("{:.8}", site.gps.0),
                    w.and_then(|v| v.pci)
                        .map(|pci| pci.to_string())
                        .unwrap_or_default(),
                    w.and_then(|v| v.hz)
                        .map(|hz| hz.to_string())
                        .unwrap_or_default(),
                    w.filter(|_| channel)
                        .map(|v| v.frequency.to_string())
                        .unwrap_or_default(),
                    // Retain normalized averages for measured rows. Synthetic
                    // values go exclusively in the evaluated columns below.
                    decimal(w.filter(|_| !is_gsm).map(|v| v.power)),
                    decimal(w.and_then(|v| v.quality)),
                    nr_flag,
                    w.map_or(0, |v| v.count).to_string(),
                    yes(missing).into(),
                    yes(pass.outside).into(),
                    yes(pass.inside).into(),
                    flags(w.is_some_and(|v| v.anchor.outside)),
                    flags(w.is_some_and(|v| v.anchor.inside)),
                    stamp.map(|v| v.date.clone()).unwrap_or_default(),
                    stamp.map(|v| v.time.clone()).unwrap_or_default(),
                    stamp
                        .filter(|_| !missing || c.task() == Mode::Points)
                        .map(|v| name(&survey.paths[v.source]))
                        .unwrap_or_default(),
                    w.map(|v| v.stamp.row.to_string()).unwrap_or_default(),
                    survey.power_names[source].clone(),
                    survey.quality_names[source].clone(),
                    p.power.to_string(),
                    p.quality.map(|q| q.to_string()).unwrap_or_default(),
                    c.coverage.antenna_db.to_string(),
                    c.coverage.building_db.to_string(),
                    yes(p.quality.is_some()).into(),
                ]);
                if let (Some(grid), Some(cell)) = (grid, site.cell) {
                    fields.extend([
                        cell.residents.to_string(),
                        cell.center.0.to_string(),
                        cell.center.1.to_string(),
                    ]);
                    fields.extend(grid.labels(cell).iter().cloned());
                }
                if indication {
                    if tech == Technology::Lte {
                        let eligible = network
                            .map(|n| survey.indication((zone, n)))
                            .unwrap_or_default();
                        fields.extend([
                            yes(eligible.outside).to_owned(),
                            yes(eligible.inside).to_owned(),
                        ]);
                    } else {
                        fields.extend([String::new(), String::new()]);
                    }
                }
                if segments {
                    let (route, local) = out
                        .diagnostics
                        .as_ref()
                        .and_then(|d| d.route_segment(zone.0 as u64))
                        .context("Chýba začiatok trasy.")?;
                    fields.extend([route.to_string(), local.to_string()]);
                }
                if gsm {
                    for i in 0..2 {
                        fields.push(decimal(if !is_gsm {
                            None
                        } else {
                            w.map_or(Some(MISSING_GSM), |v| v.extra[i])
                        }));
                    }
                    fields.push(decimal(is_gsm.then_some(power)));
                }
                if nr {
                    for i in 0..12 {
                        fields.push(decimal(if is_nr {
                            w.and_then(|v| v.extra[i])
                        } else {
                            None
                        }));
                    }
                }
                fields.resize_with(normal, String::new);
                for (column, value) in signals[source].into_iter().zip([Some(power), quality]) {
                    if let Some(j) = column
                        && fields[j].is_empty()
                    {
                        fields[j] = decimal(value);
                    }
                }
                if let Some(a) = union {
                    fields.extend([
                        a.measured.to_string(),
                        a.outside.to_string(),
                        a.inside.to_string(),
                        "any_network".into(),
                    ]);
                } else if extended {
                    fields.extend([
                        String::new(),
                        String::new(),
                        String::new(),
                        "operator".into(),
                    ]);
                }
                csv.write_record(&fields)?;
            }
        }
    }
    (out.exported_rows, out.generated_rows) = out.coverage_csv_counts(c.coverage_export);
    csv.flush()?;
    drop(csv);
    let mut stats = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(&mut files.0[1]);
    let mut names = vec![
        "Technology",
        "MCC",
        "MNC",
        "Zones",
        "Missing",
        "Outside",
        "Outside_uncovered",
        "Outside_percent",
        "Inside",
        "Inside_uncovered",
        "Inside_percent",
        "Residents",
        "Residents_outside",
        "Residents_outside_uncovered",
        "Residents_outside_percent",
        "Residents_inside",
        "Residents_inside_uncovered",
        "Residents_inside_percent",
    ];
    if extended {
        names.extend(["KOD_OBEC", "Scope"]);
    }
    stats.write_record(names)?;
    let mut write_stats =
        |s: &CoverageTotals, network: Option<Network>, code: &str, scope: &str| -> Result<()> {
            let people = |n: u64| if area { n.to_string() } else { String::new() };
            let mut row = vec![
                s.technology.clone(),
                network.map(|n| n.0.to_string()).unwrap_or_default(),
                network.map(|n| n.1.to_string()).unwrap_or_default(),
                s.zones.to_string(),
                s.missing.to_string(),
                s.outside.to_string(),
                (s.zones - s.outside).to_string(),
                decimal(Some(s.outside_percent)),
                s.inside.to_string(),
                (s.zones - s.inside).to_string(),
                decimal(Some(s.inside_percent)),
                people(s.residents),
                people(s.residents_outside),
                people(s.residents - s.residents_outside),
                decimal(s.residents_outside_percent),
                people(s.residents_inside),
                people(s.residents - s.residents_inside),
                decimal(s.residents_inside_percent),
            ];
            if extended {
                row.extend([code.to_owned(), scope.to_owned()]);
            }
            stats.write_record(row)?;
            Ok(())
        };
    if scope.includes(false) {
        for s in &out.coverage_stats {
            write_stats(
                s,
                Some((s.mcc, s.mnc)),
                &c.coverage.municipality_code,
                "operator",
            )?;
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
            write_stats(s, None, municipality, "any_network")?;
            if towns.len() > 1 {
                for town in towns {
                    progress.stop.check()?;
                    write_stats(&town.totals, None, &town.code, "municipality")?;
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
        let nsa = tech == Technology::Nsa;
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
                    nr: w.filter(|_| nsa || tech == Technology::Lte).map(|v| v.nr),
                    area,
                };
                if indication && tech == Technology::Lte {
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
            if combined {
                for via_lte in [false, true] {
                    if via_lte && !(indication && tech == Technology::Lte) {
                        continue;
                    }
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
    }
    Ok(())
}

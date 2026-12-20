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

pub(super) fn write(
    c: &Config,
    surveys: &[&Survey],
    grid: Option<&grid::Grid>,
    out: &mut Summary,
    files: &mut export::Files,
    progress: &Reporter,
    mut map: Option<&mut overview::Collector>,
) -> Result<()> {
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
    if nr {
        for p in radio::PAIRS {
            fields.extend([format!("{p}-RSRP"), format!("{p}-SINR")]);
        }
    }
    csv.write_record(&fields)?;
    let total: usize = surveys
        .iter()
        .map(|s| s.sites.len() * s.operators.len())
        .sum();
    for &survey in surveys {
        let p = survey.profile;
        let tech = p.tech;
        let is_gsm = tech == Technology::Gsm;
        let nsa = tech == Technology::Nsa;
        let is_nr = matches!(tech, Technology::Nsa | Technology::Sa);
        for (&zone, site) in &survey.sites {
            let id = if c.task() == Mode::Coverage {
                zone.label(c)
            } else {
                zone.0.to_string()
            };
            let Point(x, y) = site.xy;
            for &network in &survey.operators {
                if out.exported_rows.is_multiple_of(2048) {
                    progress.step("Export pre QGIS", 85 + 8 * out.exported_rows / total.max(1))?;
                }
                let (mcc, mnc) = (network.0.to_string(), network.1.to_string());
                let w = survey.winners.get(&(zone, network));
                let missing = w.is_none();
                let power =
                    w.map(|v| v.power)
                        .unwrap_or(if is_gsm { MISSING_GSM } else { MISSING_POWER });
                let quality = w.map_or(Some(MISSING_QUALITY), |v| v.quality);
                let pass = w.map(|v| v.pass).unwrap_or_default();
                let stamp = w.map(|v| &v.stamp).or(site.first.as_ref());
                let source = stamp.map_or(0, |v| v.source);
                let flags = |v: bool| {
                    if nsa {
                        yes(v).to_owned()
                    } else {
                        String::new()
                    }
                };
                let nr_flag = if nsa || tech == Technology::Lte {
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
                    mcc.clone(),
                    mnc.clone(),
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
                    decimal((!is_gsm).then_some(power)),
                    if is_gsm {
                        String::new()
                    } else {
                        decimal(quality)
                    },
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
                        let eligible = survey.indication((zone, network));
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
                csv.write_record(&fields)?;
                if let Some(plot) = map.as_deref_mut() {
                    let reading = if let Some(w) = w {
                        Reading::Coverage {
                            power,
                            sinr: quality,
                            outside: pass.outside,
                            inside: pass.inside,
                            lte: nsa.then_some((w.anchor.outside, w.anchor.inside)),
                        }
                    } else {
                        Reading::Generated
                    };
                    let marker =
                        plot.record((&mcc, &mnc), Some(tech.label()), zone, site.xy, reading);
                    marker.detail = MarkerDetail {
                        source: w.map(|v| (v.stamp.source, v.stamp.row)),
                        radius_counts: site.radius_counts,
                        samples: w.map_or(0, |v| v.count),
                        frequency_hz: w.and_then(|v| v.hz),
                        pci: w.and_then(|v| v.pci),
                        nr: w.filter(|_| nsa || tech == Technology::Lte).map(|v| v.nr),
                        area: site.cell.map(|cell| (cell.center, cell.residents)),
                    };
                }
                out.exported_rows += 1;
                out.generated_rows += usize::from(missing);
            }
        }
    }
    csv.flush()?;
    drop(csv);
    let mut stats = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(&mut files.0[1]);
    stats.write_record([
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
    ])?;
    for s in &out.coverage_stats {
        let people = |n: u64| if area { n.to_string() } else { String::new() };
        stats.write_record([
            s.technology.clone(),
            s.mcc.to_string(),
            s.mnc.to_string(),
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
        ])?;
    }
    stats.flush()?;
    Ok(())
}

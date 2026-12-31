use super::*;
use std::io::Write;
pub(super) fn prepare(
    t: &mut Table,
    c: &Config,
    out: &mut Summary,
    stop: &Cancellation,
) -> Result<()> {
    let mut plmn = vec![];
    for (schema, f) in t.schemas.iter().zip(&c.frequency_inputs) {
        let mut cols = vec![];
        for name in &schema.columns {
            match blood::channel_role(
                name.as_bytes(),
                token(name).as_bytes(),
                f.plmn_column.as_bytes(),
            ) {
                0 => {}
                1 => cols.push(find(&schema.columns, &[name]) as u64),
                2 => bail!("Rezervovaný názov stĺpca {name}"),
                _ => unreachable!(),
            }
        }
        ensure!(
            f.plmn_column.is_empty() || !cols.is_empty(),
            "V {} chýba stĺpec PLMN",
            f.file_path
        );
        plmn.push(cols);
    }
    let mut valid = vec![false; t.schemas.len()];
    let mut changes = Vec::with_capacity(3);
    for (i, r) in t.rows.iter_mut().enumerate() {
        if i.is_multiple_of(4096) {
            stop.check()?;
        }
        let m = &t.maps[r.source];
        let f = &c.frequency_inputs[r.source];
        let mut fields = blood::FrequencyFields::default();
        let indices = [m.mcc, m.mnc, m.pci, m.freq, m.lat, m.lon].map(|i| i as u64);
        let code = r.data.fields(|text, ends, wide| {
            blood::frequency_fields(
                text,
                ends,
                wide,
                &indices,
                &plmn[r.source],
                (!f.plmn_column.is_empty()).into(),
                &mut fields,
            )
        });
        match code {
            0 => {}
            1 => bail!(
                "Neplatná hodnota PLMN {} v {} na riadku {}",
                r.get(fields.invalid as usize).trim(),
                f.file_path,
                r.original
            ),
            2 => bail!(
                "Rôzne PLMN na riadku {}. Vyber konkrétny stĺpec.",
                r.original
            ),
            3 => bail!(
                "Neplatná súradnica v {} na riadku {}",
                f.file_path,
                r.original
            ),
            _ => unreachable!("Unknown frequency status"),
        }
        out.corrected_mnc += usize::from(fields.corrected);
        valid[r.source] |= fields.valid != 0;
        if fields.change != 0 {
            changes.clear();
            for (j, (idx, x)) in [
                (m.mcc, fields.mcc),
                (m.mnc, fields.mnc),
                (m.pci, fields.pci),
            ]
            .into_iter()
            .enumerate()
            {
                if fields.change & (1 << j) == 0 {
                    continue;
                }
                let value = if x.is_finite() {
                    x.to_string()
                } else {
                    String::new()
                };
                if value != r.get(idx) {
                    changes.push((idx, value));
                }
            }
            if !changes.is_empty() {
                r.set(&changes);
            }
        }
    }
    for (ok, f) in valid.iter().zip(&c.frequency_inputs) {
        ensure!(*ok, "{} neobsahuje platnú frekvenciu v Hz", f.file_path)
    }
    Ok(())
}
pub(super) fn save(
    ds: &Dataset,
    c: &Config,
    rules: &[Rule],
    out: &mut Summary,
    files: &mut export::Files,
    progress: &Reporter,
    mut map: Option<&mut overview::Collector>,
) -> Result<()> {
    let t = &ds.table;
    // The browser's in/<id>/ prefix distinguishes separate File handles
    // inside one worker. Only the original user-facing name belongs in CSV.
    let sources: Vec<_> = c
        .frequency_inputs
        .iter()
        .map(|input| {
            let path = input.file_path.as_str();
            if cfg!(target_os = "wasi") && path.starts_with("in/") {
                path.rsplit('/').next().unwrap_or(path)
            } else {
                path
            }
        })
        .collect();
    let compiled = t
        .maps
        .iter()
        .enumerate()
        .map(|(i, _)| filters::Rules::new(t, rules, Some(i)))
        .collect::<Result<Vec<_>>>()?;
    let mut strings = blood::Strings::default();
    let mut summary = blood::ChannelSummary::default();
    let mut rows = Vec::new();
    let mut others = Vec::new();
    {
        const STEP: usize = 4096;
        let index = blood::Local::new(blood::channel_open(), blood::channel_close);
        let mut batch = Vec::with_capacity(STEP.min(ds.samples.len()));
        for (page, chunk) in ds.samples.chunks(STEP).enumerate() {
            let base = page * STEP;
            progress.step("Vyhodnotenie zón", 80 + 8 * base / ds.samples.len())?;
            batch.clear();
            batch.extend(chunk.iter().enumerate().map(|(i, s)| {
                let r = &t.rows[s.index];
                let m = t.map(r);
                blood::ChannelRow {
                    x: s.zone.0,
                    y: s.zone.1,
                    mcc: strings.id(r.get(m.mcc)),
                    mnc: strings.id(r.get(m.mnc)),
                    pci: strings.id(r.get(m.pci)),
                    tech: u32::from(c.frequency_inputs[r.source].technology == "lte"),
                    hz: number(r.get(m.freq)).unwrap_or(f64::NAN),
                    power: s.rsrp,
                    index: (base + i) as u64,
                    ..Default::default()
                }
            }));
            blood::channel_push(index.handle(), &batch, &mut summary);
        }
        progress.stop.check()?;
        rows.resize(summary.channels as usize, blood::ChannelRow::default());
        others.resize(summary.pcis as usize, 0);
        blood::channel_finish(index.handle(), &strings.labels(), &mut rows, &mut others);
    }
    out.total_zone_rows = rows.len();
    out.unique_zones = summary.zones as usize;
    out.exported_zones = out.unique_zones;
    out.exported_rows = rows.len();
    out.unique_operators = summary.operators as usize;

    // Pass normalized ordinals to Blood but keep the exact display labels
    // and borrowed original source columns for serialization.
    let zone = if c.zone_mode == "segments" {
        "Usek"
    } else {
        "Zona"
    };
    let lat_label = format!("{zone}_latitude");
    let lon_label = format!("{zone}_longitude");
    let extra = [
        "Frekvencia_Hz",
        zone,
        &lat_label,
        &lon_label,
        "Zdrojovy_subor",
        "original_excel_row",
        "Pocet_merani",
        "Operator_sedi",
        "Operator_sedi_BW",
        "Ostatne_PCI",
    ];
    let names: Vec<_> = t
        .schemas
        .iter()
        .flat_map(|s| s.columns.iter().map(String::as_str))
        .collect();
    let keys: Vec<_> = names.iter().map(|s| token(s)).collect();
    let reserved = extra.map(token);
    let mut labels = blood::Strings::default();
    let extra_ids = reserved.each_ref().map(|s| labels.id(s));
    let mut columns = Vec::with_capacity(keys.len());
    let mut offsets = Vec::with_capacity(t.schemas.len());
    for (input, schema) in c.frequency_inputs.iter().zip(&t.schemas) {
        let start = columns.len();
        offsets.push(start as u64);
        let tech = u32::from(input.technology == "lte");
        columns.extend(keys[start..start + schema.columns.len()].iter().map(|s| {
            blood::ChannelColumn {
                token: labels.id(s),
                tech,
            }
        }));
    }

    let mut zones = HashMap::new();
    let split = rows.partition_point(|r| r.tech == 0);
    for (tech, (name, section)) in [("5g", &rows[..split]), ("lte", &rows[split..])]
        .into_iter()
        .enumerate()
    {
        progress.step("Export CSV", 90 + tech * 5)?;
        let mut order = vec![0; columns.len()];
        let width = blood::channel_header(&columns, &extra_ids, tech as u32, &mut order);
        ensure!(
            width >= 0,
            "Rezervovaný výstupný stĺpec {}",
            extra[(-1 - width) as usize]
        );
        order.truncate(width as usize);
        let indices: Vec<_> = t
            .schemas
            .iter()
            .zip(&offsets)
            .map(|(s, &start)| {
                let mut indices = vec![0; order.len()];
                blood::channel_columns(
                    &columns,
                    &order,
                    start,
                    s.columns.len() as u64,
                    &mut indices,
                );
                indices
            })
            .collect();

        let file = &mut files.0[tech];
        file.write_all(b"\n")?;
        let mut writer = CsvStream::new(file);
        writer.line(order.iter().map(|&i| names[i as usize]).chain(extra), false)?;
        let bw = blood::channel_width(tech as u32, c.frequency_5g_bv_mhz, c.frequency_lte_bv_mhz);
        let mut totals = blood::ChannelTotals::default();
        let mut status = Vec::with_capacity(section.len().min(1024));
        let mut other = String::new();
        for chunk in section.chunks(1024) {
            progress.stop.check()?;
            status.clear();
            for v in chunk {
                let s = &ds.samples[v.index as usize];
                let r = &t.rows[s.index];
                let (zone_label, lat, lon) = zones.entry(s.zone).or_insert_with(|| {
                    let Point(x, y) = projection::inverse(ds.points[&s.zone]);
                    (
                        s.zone.label(c),
                        projection::coordinate(y),
                        projection::coordinate(x),
                    )
                });
                let (center, wide) = compiled[r.source].bandwidth(r, v.hz, bw);
                status.push(u8::from(center) + u8::from(wide));
                if let Some(map) = &mut map {
                    map.channel(
                        (strings.name(v.mcc), strings.name(v.mnc)),
                        name,
                        s.zone,
                        ds.points[&s.zone],
                        ds.heading(s.index),
                        Channel {
                            hz: v.hz,
                            power: v.power,
                            samples: v.count as usize,
                            matching: center,
                            matching_bw: wide,
                        },
                    );
                }
                let at = v.other_at as usize;
                other.clear();
                for &id in &others[at + 1..at + 1 + others[at] as usize] {
                    if !other.is_empty() {
                        other.push_str(", ");
                    }
                    other.push_str(strings.name(id));
                }
                let freq = v.hz.to_string();
                let original = r.original.to_string();
                let count = v.count.to_string();
                let extra: [&str; 10] = [
                    &freq,
                    zone_label,
                    lat,
                    lon,
                    sources[r.source],
                    &original,
                    &count,
                    if center { "yes" } else { "no" },
                    if wide { "yes" } else { "no" },
                    &other,
                ];
                writer.channel(&indices[r.source], r, extra)?;
            }
            blood::channel_totals(&status, &mut totals);
        }
        writer.flush()?;
        out.frequency_stats.push(FrequencyStats {
            technology: name.to_owned(),
            rows: totals.rows as usize,
            matching: totals.matching as usize,
            matching_bw: totals.wide as usize,
        });
    }
    Ok(())
}

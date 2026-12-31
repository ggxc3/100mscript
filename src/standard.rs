use super::*;
use std::io::Write;

/// Keep exactly one slot per table row while Rayon workers parse. Source
/// order is significant for ties, for metadata and for track construction.
pub(super) fn prepare_samples(
    table: &Table,
    paths: &[String],
    c: &Config,
    freq: bool,
    review: Option<&mut Review>,
    stop: &Cancellation,
) -> Result<Vec<Sample>> {
    let mut projection = blood::Krovak::default();
    blood::projection(&mut projection);
    let columns: Vec<_> = table
        .maps
        .iter()
        .map(|m| [m.rsrp, m.lat, m.lon, m.sinr].map(|i| i as u64))
        .collect();
    let mut samples = vec![Sample::default(); table.rows.len()];
    samples
        .par_iter_mut()
        .zip(&table.rows)
        .enumerate()
        .try_for_each(|(i, (slot, r))| -> Result<()> {
            if i.is_multiple_of(4096) {
                stop.check()?;
            }
            let mut p = blood::LegacyFix::default();
            let code = r.data.fields(|text, ends, wide| {
                blood::legacy_sample(
                    text,
                    ends,
                    wide,
                    &columns[r.source],
                    &projection,
                    c.zone_size_m,
                    &mut p,
                )
            });
            match code {
                0 => {
                    *slot = Sample {
                        index: i,
                        datum: i,
                        xy: Point(p.x, p.y),
                        zone: Zone(p.a, p.b),
                        rsrp: p.power,
                        sinr: p.quality.is_finite().then_some(p.quality),
                        ..Default::default()
                    }
                }
                1..=3 => {
                    slot.index = usize::MAX;
                    slot.datum = usize::from(code - 1);
                }
                4 => bail!(
                    "{} · Neplatná súradnica v riadku {}. Skontrolujte stĺpce GPS.",
                    paths[r.source],
                    r.original
                ),
                5 => bail!(
                    "{} · Súradnica mimo rozsahu na riadku {}",
                    paths[r.source],
                    r.original
                ),
                6 => bail!("Chyba transformácie GPS"),
                _ => unreachable!(),
            }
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
            let index = columns[r.source][sample.datum] as usize;
            let failure = if sample.datum == 0 {
                Rejection::new(
                    index,
                    "chýba alebo je chybný výkon",
                    "Očakávame číselný výkon v dBm.",
                )
            } else {
                Rejection::new(
                    index,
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
    Ok(samples)
}
pub(super) fn place_squares(ds: &mut Dataset, c: &Config) {
    let original = u8::from(c.zone_mode == "original");
    for s in &ds.samples {
        ds.points.entry(s.zone).or_insert_with(|| {
            let mut p = s.xy;
            blood::survey_marker(
                s.zone.0,
                s.zone.1,
                c.zone_size_m,
                original,
                &mut p.0,
                &mut p.1,
            );
            p
        });
    }
}

struct ZoneExport<'a> {
    strings: blood::Strings<'a>,
    rows: Vec<blood::LegacyRow>,
    order: Vec<blood::LegacyChoice>,
    areas: Vec<blood::LegacyArea>,
    operators: Vec<blood::LegacyOperator>,
    totals: blood::LegacyReport,
    projection: blood::Krovak,
}

fn prepare_export<'a>(
    ds: &'a Dataset,
    c: &'a Config,
    nr: usize,
    progress: &Reporter,
) -> Result<ZoneExport<'a>> {
    let t = &ds.table;
    let mut strings = blood::Strings::default();
    let mut rows = Vec::with_capacity(ds.samples.len());
    for (i, s) in ds.samples.iter().enumerate() {
        if i.is_multiple_of(4096) {
            progress.step("Vyhodnotenie zón", 80 + 8 * i / ds.samples.len())?;
        }
        let r = &t.rows[s.index];
        let m = t.map(r);
        let [mcc, mnc, pci, channel] =
            [m.mcc, m.mnc, m.pci, m.freq].map(|i| strings.id(r.get(i).trim()));
        rows.push(blood::LegacyRow {
            x: s.zone.0,
            y: s.zone.1,
            mcc,
            mnc,
            pci,
            channel,
            power: s.rsrp,
            quality: s.sinr.unwrap_or(f64::NAN),
            nr: (mobile::nr(r.get(nr)) == "yes").into(),
            ..Default::default()
        });
    }
    let custom: Vec<_> = c
        .custom_operators
        .iter()
        .map(|o| blood::LegacyOperator {
            mcc: strings.id(o.mcc.trim()),
            mnc: strings.id(o.mnc.trim()),
            pci: strings.id(o.pci.trim()),
            ..Default::default()
        })
        .collect();
    let labels = strings.labels();
    let mut totals = blood::LegacyReport {
        fill: c.include_empty_zones.into(),
        add_custom: c.add_custom_operators.into(),
        segments: u8::from(c.zone_mode == "segments"),
        original: u8::from(c.zone_mode == "original"),
        mobile: c.mobile_mode_enabled.into(),
        ..Default::default()
    };
    blood::zones(
        &mut rows,
        &labels,
        c.rsrp_threshold,
        c.sinr_threshold,
        &mut totals,
    );

    // Keep the exact legacy zone spelling (including scientific notation).
    // No per-sample strings or per-group list of original row numbers.
    let mut text = Vec::new();
    let mut order = Vec::with_capacity(totals.measured as usize);
    for (i, v) in rows.iter().enumerate() {
        if i.is_multiple_of(4096) {
            progress.stop.check()?;
        }
        if v.count == 0 {
            continue;
        }
        let begin = text.len() as u64;
        write!(
            &mut text,
            "{}\0{}_{}",
            Zone(v.x, v.y).label(c),
            strings.name(v.mcc),
            strings.name(v.mnc)
        )?;
        order.push(blood::LegacyChoice {
            index: i as u64,
            begin,
            end: text.len() as u64,
            ..Default::default()
        });
    }
    let mut operators = vec![blood::LegacyOperator::default(); totals.networks as usize];
    operators.extend(custom);
    let mut areas = if totals.fill != 0 && totals.segments != 0 {
        ds.points
            .keys()
            .map(|&Zone(x, y)| blood::LegacyArea { x, y, head: 0 })
            .collect()
    } else {
        vec![blood::LegacyArea::default(); order.len().min(ds.points.len())]
    };
    blood::legacy_plan(
        &rows,
        &labels,
        &text,
        &mut order,
        &mut areas,
        &mut operators,
        &mut totals,
    );
    areas.truncate(totals.sites as usize);
    operators.truncate((totals.networks + totals.extra) as usize);
    let mut projection = blood::Krovak::default();
    blood::projection(&mut projection);
    Ok(ZoneExport {
        strings,
        rows,
        order,
        areas,
        operators,
        totals,
        projection,
    })
}

fn integer(s: &str) -> String {
    number(s).map_or_else(|| s.trim().into(), |n| n.to_string())
}

impl ZoneExport<'_> {
    fn integer(&self, id: u32) -> String {
        if id == 0 {
            String::new()
        } else {
            integer(self.strings.name(id))
        }
    }
    fn marker(
        &self,
        area: blood::LegacyArea,
        original: Option<Point>,
        ds: &Dataset,
        c: &Config,
    ) -> blood::LegacyMarker {
        let Point(cell_x, cell_y) = ds.points[&Zone(area.x, area.y)];
        let Point(x, y) = original.unwrap_or_default();
        let mut point = blood::LegacyMarker {
            x,
            y,
            cell_x,
            cell_y,
            ..Default::default()
        };
        blood::legacy_marker(
            &self.projection,
            &self.totals,
            &area,
            c.zone_size_m,
            original.is_none().into(),
            &mut point,
        );
        point
    }

    fn summary(&self, c: &Config, out: &mut Summary) {
        let t = self.totals;
        out.unique_zones = t.unique as usize;
        out.unique_operators = self.operators.len();
        out.total_zone_rows = (t.measured + t.extra) as usize;
        out.generated_rows = t.generated as usize;
        out.exported_rows = (t.measured + t.generated) as usize;
        out.exported_zones = if out.exported_rows == 0 {
            0
        } else {
            self.areas.len()
        };
        if t.unique == 0 || t.segments != 0 {
            return;
        }
        let mut b = blood::LegacyBounds::default();
        blood::legacy_bounds(&self.areas, c.zone_size_m, &mut b);
        out.min_x = Some(b.x0);
        out.max_x = Some(b.x1);
        out.min_y = Some(b.y0);
        out.max_y = Some(b.y1);
        out.range_x_m = Some(b.width);
        out.range_y_m = Some(b.height);
        out.theoretical_total_zones = Some(b.cells);
        out.coverage_percent = Some(b.percentage);
    }

    fn stats_file(&self, file: &mut impl Write, c: &Config) -> Result<Vec<OperatorStats>> {
        if self.operators.is_empty() {
            writeln!(file)?;
            return Ok(vec![]);
        }
        let mut good = format!("RSRP >= {}", c.rsrp_threshold);
        let mut bad = format!("RSRP < {}", c.rsrp_threshold);
        if self.totals.quality != 0 {
            good += &format!(" a SINR >= {}", c.sinr_threshold);
            bad += &format!(" alebo SINR < {}", c.sinr_threshold);
        }
        if self.totals.mobile != 0 {
            good += " a 5G NR = yes";
            bad += " alebo 5G NR != yes";
        }
        writeln!(file, "MNC;MCC;{good};{bad}")?;
        let mut result = vec![
            OperatorStats {
                mcc: String::new(),
                mnc: String::new(),
                good: 0,
                bad: 0
            };
            self.operators.len()
        ];
        for op in &self.operators {
            result[op.stat as usize] = OperatorStats {
                mcc: self.integer(op.mcc),
                mnc: self.integer(op.mnc),
                good: op.good as usize,
                bad: op.bad as usize,
            };
        }
        let mut writer = CsvStream::new(file);
        for op in &result {
            writer.line(
                [
                    op.mnc.as_str(),
                    &op.mcc,
                    &op.good.to_string(),
                    &op.bad.to_string(),
                ],
                false,
            )?;
        }
        writer.flush()?;
        Ok(result)
    }
}

fn output_layout(t: &Table, nr: usize) -> (Vec<String>, Vec<blood::LegacyColumn>) {
    let m = &t.maps[0];
    let mut names = blood::Strings::default();
    let all: Vec<_> = t.columns.iter().map(|s| names.id(s)).collect();
    let mut header = t.export_columns.clone();
    let requested: Vec<_> = header.iter().map(|s| names.id(s)).collect();
    let indices = [m.mcc, m.mnc, m.pci, m.rsrp, m.sinr, m.lat, m.lon, nr].map(|i| i as u64);
    let mut columns = vec![blood::LegacyColumn::default(); header.len() + 1];
    let n = blood::legacy_columns(&all, &requested, &indices, &mut columns) as usize;
    columns.truncate(n);
    if n > header.len() {
        header.push(t.columns[nr].clone());
    }
    let tokens = header
        .iter()
        .map(|s| token(s))
        .collect::<Vec<_>>()
        .join("|");
    let mut suffixes = vec![0; header.len()];
    blood::legacy_annotation_names(tokens.as_bytes(), &mut suffixes);
    for (name, suffix) in header.iter_mut().zip(suffixes) {
        if suffix != 0 {
            name.push_str(&format!("_{suffix}"));
        }
    }
    header.extend(["Riadky_v_zone".into(), "Frekvencie_v_zone".into()]);
    (header, columns)
}

pub(super) fn save(
    ds: &Dataset,
    c: &Config,
    synchronized_nr: Option<usize>,
    out: &mut Summary,
    files: &mut export::Files,
    progress: &Reporter,
    mut map: Option<&mut overview::Collector>,
) -> Result<()> {
    use std::fmt::Write as _;
    let t = &ds.table;
    let m = &t.maps[0];
    let nr = synchronized_nr
        .unwrap_or_else(|| find(&t.columns, &[&c.mobile_nr_column_name, "5G NR", "NR"]));
    let data = prepare_export(ds, c, nr, progress)?;
    let (header, columns) = output_layout(t, nr);
    progress.step("Export zón", 90)?;
    let mut stream = CsvStream::new(&mut files.0[0]);
    stream.line(header.iter().map(String::as_str), true)?;
    let mut ids = String::new();
    for (i, q) in data.order.iter().enumerate() {
        if i.is_multiple_of(1024) {
            progress.step("Export zón", 90 + 4 * i / data.order.len())?;
        }
        let first = q.index as usize;
        let s = &ds.samples[first];
        let r = &t.rows[s.index];
        let v = &data.rows[first];
        let area = blood::LegacyArea {
            x: v.x,
            y: v.y,
            head: 0,
        };
        let point = data.marker(area, Some(s.xy), ds, c);
        let mcc = integer(r.get(m.mcc));
        let mnc = integer(r.get(m.mnc));
        let pci = integer(r.get(m.pci));
        let power = format!("{:.2}", v.power);
        let sinr = (!v.quality.is_nan()).then_some(v.quality);
        let quality = sinr.map_or_else(|| r.get(m.sinr).trim().to_owned(), |q| format!("{q:.2}"));
        let (lat, lon) = if point.raw != 0 {
            (integer(r.get(m.lat)), integer(r.get(m.lon)))
        } else {
            (
                projection::coordinate(point.lat),
                projection::coordinate(point.lon),
            )
        };
        let flag = if v.nr != 0 { "yes" } else { "no" };
        if let Some(map) = &mut map {
            let marker = map.record(
                (&mcc, &mnc),
                None,
                s.zone,
                Point(point.x, point.y),
                Reading::Signal {
                    rsrp: v.power,
                    sinr,
                    good: v.pass & 1 != 0,
                },
            );
            marker.heading = ds.heading(s.index);
            marker.detail.samples = v.count as usize;
            marker.detail.pci = pci.trim().parse().ok();
            marker.detail.nr = (nr < t.columns.len()).then_some(v.nr != 0);
        }
        ids.clear();
        let mut j = first;
        for row in 0..v.count {
            if row != 0 {
                ids.push(',');
            }
            write!(ids, "{}", t.rows[ds.samples[j].index].original)?;
            j = data.rows[j].next as usize;
        }
        let detail = format!("{} # Meraní: {}", r.get(m.freq).trim(), v.count);
        stream.legacy(
            &columns,
            r,
            [
                &mcc, &mnc, &pci, &power, &quality, &lat, &lon, flag, &ids, &detail,
            ],
            false,
        )?;
    }
    let totals = data.totals;
    if totals.fill != 0 {
        progress.step("Export zón", 94)?;
    }
    if totals.generated != 0 {
        let power = totals.empty_power.to_string();
        let quality = totals.empty_quality.to_string();
        let (measured, custom) = data.operators.split_at(totals.networks as usize);
        let mut emitted = 0u64;
        for (manual, ops) in [(false, measured), (true, custom)] {
            if ops.is_empty() {
                continue;
            }
            let comment = match (totals.segments != 0, manual) {
                (true, false) => " # Prázdny úsek - automaticky vygenerovaný",
                (true, true) => " # Prázdny úsek - vlastný operátor",
                (false, false) => " # Prázdna zóna - automaticky vygenerovaná",
                (false, true) => " # Prázdna zóna - vlastný operátor",
            };
            let templates: Vec<_> = ops
                .iter()
                .map(|op| {
                    let s = &ds.samples[op.template as usize];
                    let r = &t.rows[s.index];
                    let pci = if manual {
                        data.integer(op.pci)
                    } else {
                        integer(r.get(m.pci))
                    };
                    (r, data.integer(op.mcc), data.integer(op.mnc), pci)
                })
                .collect();
            let step = (32768 / ops.len()).clamp(1, 1024).min(data.areas.len());
            let mut mask = vec![0; step * ops.len()];
            for sites in data.areas.chunks(step) {
                progress.stop.check()?;
                blood::legacy_gaps(
                    sites,
                    &data.order,
                    ops.len() as u64,
                    manual.into(),
                    &mut mask,
                );
                for (&site, flags) in sites.iter().zip(mask.chunks_exact(ops.len())) {
                    if !flags.contains(&1) {
                        continue;
                    }
                    let point = data.marker(site, None, ds, c);
                    let lat = projection::coordinate(point.lat);
                    let lon = projection::coordinate(point.lon);
                    for ((r, mcc, mnc, pci), &missing) in templates.iter().zip(flags) {
                        if missing == 0 {
                            continue;
                        }
                        if let Some(map) = &mut map {
                            map.record(
                                (mcc, mnc),
                                None,
                                Zone(site.x, site.y),
                                Point(point.x, point.y),
                                Reading::Generated,
                            );
                        }
                        stream.legacy(
                            &columns,
                            r,
                            [
                                mcc, mnc, pci, &power, &quality, &lat, &lon, "no", "", comment,
                            ],
                            true,
                        )?;
                        emitted += 1;
                    }
                }
            }
        }
        ensure!(
            emitted == totals.generated,
            "Nesúhlasí počet riadkov prázdnych zón."
        );
        if !custom.is_empty() {
            stream.newline()?;
        }
    }
    stream.flush()?;
    drop(stream);
    data.summary(c, out);
    progress.step("Export štatistík", 97)?;
    out.operator_stats = data.stats_file(&mut files.0[1], c)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ss_measurements_and_custom_gaps_keep_the_other_radio_columns() {
        let temp = tempfile::tempdir().unwrap();
        let input = temp.path().join("drive.csv");
        let header = "Latitude;Longitude;MCC;MNC;PCI;EARFCN;RSRP;SINR;SS-RSRP;SS-SINR;Note";
        fs::write(
            &input,
            format!(
                "{header}\n\
            48.14;17.10;231;01;7;1200;-55;20;-97;3;\"číslo; \"\"1\"\"\"\n\
            48.14;17.10;231;1;07;1200;-56;21;-103;5;B\n"
            ),
        )
        .unwrap();
        let mut mapping = suggest(&header.split(';').map(String::from).collect::<Vec<_>>());
        mapping.insert("rsrp".into(), "SS-RSRP".into());
        mapping.insert("sinr".into(), "SS-SINR".into());
        let config = Config {
            file_path: input.to_string_lossy().into(),
            filter_paths: Some(vec![]),
            column_mapping_names: mapping,
            zone_mode: "original".into(),
            include_empty_zones: true,
            add_custom_operators: true,
            custom_operators: ["1.0", "03", "3"]
                .map(|mnc| CustomOperator {
                    mcc: "231".into(),
                    mnc: mnc.into(),
                    pci: "42".into(),
                })
                .to_vec(),
            ..Default::default()
        };
        let report = run(&config, &|_, _| {}).unwrap();
        assert_eq!((report.exported_rows, report.generated_rows), (2, 1));
        let raw = fs::read_to_string(report.zones_file).unwrap();
        let rows: Vec<Names> = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_reader(raw.as_bytes())
            .deserialize()
            .map(Result::unwrap)
            .collect();
        for row in &rows {
            assert_eq!(row["RSRP"], "-55");
            assert_eq!(row["SINR"], "20");
            assert_eq!(row["Note"], "číslo; \"1\"");
        }
        assert_eq!(rows[0]["SS-RSRP"], "-100.00");
        assert_eq!(rows[0]["SS-SINR"], "4.00");
        assert_eq!(rows[1]["SS-RSRP"], "-174");
        assert_eq!(rows[1]["SS-SINR"], "-50");
        assert_eq!(rows[1]["PCI"], "42");
        assert_eq!(rows[1]["MNC"], "3");
    }
}

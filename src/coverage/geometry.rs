use super::*;
use geographiclib_rs::{Geodesic, InverseGeodesic};
use radio::Batch;

#[derive(Default)]
pub(super) struct Site {
    pub xy: Point,
    pub gps: Point,
    pub cell: Option<grid::Cell>,
    pub first: Option<Stamp>,
    /// Schema for a gap in a multi-file drive. It supplies column names
    /// only, never a fabricated timestamp, source row or measurement.
    pub signal_source: usize,
    pub heading: Option<Heading>,
    pub radius_counts: Option<(usize, usize)>,
}
#[derive(Clone, Default)]
pub(super) struct Stamp {
    pub date: String,
    pub time: String,
    pub source: usize,
    pub row: usize,
    pub heading: Option<Heading>,
}
impl Stamp {
    pub fn from(batch: &Batch, sample: &Sample) -> Self {
        let row = &batch.ds.table.rows[sample.index];
        let col = &batch.columns[row.source];
        let date = row.get(col.date).trim();
        let time = row.get(col.time).trim();
        let [date, time] = if let Some(ms) = row.time
            && timing::local(date, time).is_none()
            && let Ok(parts) = timing::local_fields(ms)
        {
            parts
        } else {
            [date.to_owned(), time.to_owned()]
        };
        Self {
            date,
            time,
            source: row.source,
            row: row.original,
            heading: batch.ds.heading(sample.index),
        }
    }
}
impl Site {
    fn new(gps: Point) -> Self {
        Self {
            gps,
            xy: projection::forward(gps),
            ..Self::default()
        }
    }
}
pub(super) type Sites = BTreeMap<Zone, Site>;

/// Keep only one time span per (segment, file) and the original source
/// order. Prepare it before cuts so gaps can inherit the proper schema.
fn segment_spans(ds: &Dataset, stop: &Cancellation) -> Result<Vec<blood::SurveySpan>> {
    let mut spans = Vec::new();
    for chunk in ds.samples.chunks(8192) {
        stop.check()?;
        let base = spans.len();
        spans.extend(chunk.iter().map(|s| {
            let row = &ds.table.rows[s.index];
            blood::SurveySpan {
                id: s.zone.0,
                source: row.source as u64,
                // Reversed bounds mean no timestamp. A measured segment
                // without a clock must not be reported as a coverage gap.
                first: row.time.unwrap_or(i64::MAX),
                last: row.time.unwrap_or(i64::MIN),
            }
        }));
        let n = blood::survey_spans(&mut spans[base..], 0);
        spans.truncate(base + n as usize);
    }
    let n = blood::survey_spans(&mut spans, 1);
    spans.truncate(n as usize);
    Ok(spans)
}

fn segment_sites(
    ds: &mut Dataset,
    c: &Config,
    windows: &[(i64, i64)],
    out: &mut Summary,
    sites: &mut Sites,
    stop: &Cancellation,
) -> Result<()> {
    let spans = segment_spans(ds, stop)?;
    timing::cut(ds, c, windows, out);
    if c.coverage.start_segment.is_some() || c.coverage.end_segment.is_some() {
        let start = c.coverage.start_segment.unwrap_or_default();
        let end = c.coverage.end_segment.unwrap_or(u64::MAX);
        let selected = |z: Zone| blood::survey_selected(z.0, start, end) != 0;
        let (n, m) = (ds.samples.len(), ds.points.len());
        ds.points.retain(|z, _| selected(*z));
        ds.samples.retain(|s| selected(s.zone));
        out.excluded_zones += m - ds.points.len();
        out.excluded_measurements += n - ds.samples.len();
    }
    let mut points = ds.points.iter();
    let mut cursor = blood::SurveyCursor::default();
    let mut chunk = Vec::with_capacity(ds.points.len().min(4096));
    while points.len() > 0 {
        stop.check()?;
        chunk.clear();
        chunk.extend(
            points
                .by_ref()
                .take(4096)
                .map(|(&Zone(id, _), &Point(x, y))| blood::SurveySegment {
                    id,
                    x,
                    y,
                    ..Default::default()
                }),
        );
        blood::survey_segments(&spans, &mut chunk, &mut cursor);
        for point in &chunk {
            sites.insert(
                Zone(point.id, 0),
                Site {
                    xy: Point(point.x, point.y),
                    gps: Point(point.lon, point.lat),
                    signal_source: point.source as usize,
                    ..Default::default()
                },
            );
            for span in &spans[point.span_at as usize..(point.span_at + point.count) as usize] {
                if span.first <= span.last {
                    out.segment_times
                        .entry(span.id)
                        .or_default()
                        .insert(span.source as usize, (span.first, span.last));
                }
            }
        }
    }
    let diag = out.diagnostics.as_mut().unwrap();
    diag.empty_segments = cursor.empty as usize;
    diag.longest_empty_range = (cursor.empty > 0).then_some([cursor.best_begin, cursor.best_end]);
    Ok(())
}

pub(super) fn locate(
    batch: &mut Batch,
    c: &Config,
    paths: &[String],
    grid: Option<&grid::Grid>,
    out: &mut Summary,
    with_map: bool,
    stop: &Cancellation,
) -> Result<Sites> {
    let mut sites = Sites::new();
    let ds = &mut batch.ds;
    let windows = timing::windows(&c.time_windows)?;
    if !windows.is_empty() && !ds.samples.is_empty() {
        ensure!(
            ds.samples
                .iter()
                .any(|s| ds.table.rows[s.index].time.is_some()),
            "V meraniach chýbajú použiteľné časové údaje."
        );
    }
    let line = c.task() == Mode::Coverage && c.zone_mode == "segments";
    if !line && !windows.is_empty() {
        let windows = timing::intervals(&windows);
        let before = ds.samples.len();
        ds.samples.retain(|s| {
            ds.table.rows[s.index]
                .time
                .is_some_and(|t| blood::in_window(&windows, t) == 0)
        });
        out.excluded_measurements += before - ds.samples.len();
    }
    let diag = out.diagnostics.as_mut().unwrap();
    match c.task() {
        Mode::Area => {
            let grid = grid.context("Chýba definičný súbor.")?;
            let mut last_rejected = u64::MAX;
            let mut keep = 0;
            let mut fixes = Vec::with_capacity(ds.samples.len().min(4096));
            for base in (0..ds.samples.len()).step_by(4096) {
                stop.check()?;
                fixes.clear();
                fixes.extend(
                    ds.samples[base..]
                        .iter()
                        .take(4096)
                        .map(|s| blood::GridSample {
                            lon: s.xy.0,
                            lat: s.xy.1,
                            row: s.index as u64,
                            ..Default::default()
                        }),
                );
                grid.match_samples(&mut fixes, &mut last_rejected);
                for (offset, &fix) in fixes.iter().enumerate() {
                    let i = base + offset;
                    let s = &mut ds.samples[i];
                    let Some(cell) = grid.cell(fix) else {
                        match fix.reject {
                            1 => {
                                let r = &ds.table.rows[s.index];
                                diag.outside_grid += 1;
                                diag.note(&paths[r.source], r.original, "mimo mriežky UTM 34N");
                            }
                            2 => diag.outside_municipality += 1,
                            _ => {}
                        }
                        continue;
                    };
                    s.zone = Zone(i64::from(cell.id), 0);
                    sites.entry(s.zone).or_insert_with(|| Site {
                        cell: Some(cell),
                        ..Site::new(cell.location())
                    });
                    ds.samples.swap(i, keep);
                    keep += 1;
                }
            }
            ds.samples.truncate(keep);
        }
        Mode::Points => {
            let mut stations = vec![blood::Station::default(); paths.len()];
            let mut points = Vec::with_capacity(ds.samples.len().min(2048));
            let load = |s: &Sample| blood::StationSample {
                lon: s.xy.0,
                lat: s.xy.1,
                source: ds.table.rows[s.index].source as u64,
                row: s.index as u64,
                ..Default::default()
            };
            for batch in ds.samples.chunks(2048) {
                stop.check()?;
                points.clear();
                points.extend(batch.iter().map(load));
                blood::station_centers(&points, &mut stations, 0);
            }
            blood::station_centers(&[], &mut stations, 1);
            let mut last_accepted = u64::MAX;
            let mut last_rejected = u64::MAX;
            let geodesic = Geodesic::wgs84();
            let mut keep = 0;
            for base in (0..ds.samples.len()).step_by(2048) {
                stop.check()?;
                points.clear();
                points.extend(ds.samples[base..].iter().take(2048).map(load));
                for p in &mut points {
                    let center = &stations[p.source as usize];
                    p.distance = geodesic.inverse(center.lat, center.lon, p.lat, p.lon);
                }
                blood::station_zones(
                    &mut points,
                    &mut stations,
                    c.coverage.radius_m,
                    &mut last_accepted,
                    &mut last_rejected,
                );
                for (offset, p) in points.iter().enumerate() {
                    let i = base + offset;
                    if p.zone == 0 {
                        if p.report != 0 {
                            let r = &ds.table.rows[ds.samples[i].index];
                            diag.outside_radius += 1;
                            diag.note(&paths[r.source], r.original, "mimo polomeru stanovišťa");
                        }
                        continue;
                    }
                    ds.samples[i].zone = Zone(p.zone, 0);
                    sites.entry(ds.samples[i].zone).or_insert_with(|| {
                        let center = &stations[p.source as usize];
                        Site::new(Point(center.lon, center.lat))
                    });
                    ds.samples.swap(i, keep);
                    keep += 1;
                }
            }
            ds.samples.truncate(keep);
            for (Zone(id, _), site) in &mut sites {
                let s = &stations[*id as usize - 1];
                site.radius_counts = Some((s.accepted as usize, s.rejected as usize));
            }
        }
        Mode::Coverage => {
            ds.samples
                .par_chunks_mut(2048)
                .try_for_each(|chunk| -> Result<()> {
                    stop.check()?;
                    let mut points: Vec<_> = chunk
                        .iter()
                        .map(|s| blood::SurveyPosition {
                            x: s.xy.0,
                            y: s.xy.1,
                            ..Default::default()
                        })
                        .collect();
                    ensure!(
                        blood::survey_project(&mut points, c.zone_size_m, line.into()) != 0,
                        "Chyba transformácie GPS."
                    );
                    for (s, p) in chunk.iter_mut().zip(points) {
                        s.xy = Point(p.x, p.y);
                        if !line {
                            s.zone = Zone(p.a, p.b);
                        }
                    }
                    Ok(())
                })?;
            if line {
                let starts = route::assign(ds, c, stop)?;
                if starts.len() > 1 {
                    diag.warnings.push(format!(
                        "Podľa GPS vznikli samostatné trasy ({}). Vzdialenosť medzi nimi sa nezapočítala. Ak ide o rozdelený záznam, skontroluj poradie a zapni Časti jednej jazdy.",
                        starts.len()
                    ));
                }
                diag.route_starts = starts;
                segment_sites(ds, c, &windows, out, &mut sites, stop)?;
            } else {
                for s in &ds.samples {
                    ds.points.entry(s.zone).or_insert_with(|| {
                        let mut marker = s.xy;
                        blood::survey_marker(
                            s.zone.0,
                            s.zone.1,
                            c.zone_size_m,
                            u8::from(c.zone_mode == "original"),
                            &mut marker.0,
                            &mut marker.1,
                        );
                        marker
                    });
                }
                for (&z, &xy) in &ds.points {
                    sites.insert(
                        z,
                        Site {
                            xy,
                            gps: projection::inverse(xy),
                            ..Default::default()
                        },
                    );
                }
            }
        }
        _ => unreachable!(),
    }
    if with_map {
        ds.orient_map(c, stop)?;
    }
    for s in &batch.ds.samples {
        let site = sites.get_mut(&s.zone).unwrap();
        site.first.get_or_insert_with(|| Stamp::from(batch, s));
        if site.heading.is_none() {
            site.heading = batch.ds.heading(s.index);
        }
    }
    Ok(sites)
}

/// A line can have sparse LTE sidecar files containing only timestamp,
/// MCC/MNC and the NR flag. No GPS interpolation across technologies.
pub(super) fn synchronize(
    loader: &radio::Loader<'_>,
    batch: &mut Batch,
    paths: &[String],
    diag: &mut Diagnostics,
) -> Result<()> {
    let c = loader.c;
    if paths.is_empty() {
        return Ok(());
    }
    let mut t = read_files(
        paths,
        c,
        Some(Technology::Lte),
        loader.progress,
        ("Synchronizácia NSA LTE", 41, 55),
    )?;
    timing::stamp(&mut t, true);
    let mut flags = Vec::new();
    let names = &c.coverage.lte.column_mapping_names;
    for (s, path) in t.schemas.iter().zip(paths) {
        let locate = |key: &str, aliases: &[&str]| {
            names
                .get(key)
                .map_or_else(|| find(&s.columns, aliases), |v| find(&s.columns, &[v]))
        };
        let m = Mapping {
            mcc: locate("mcc", &["MCC"]),
            mnc: locate("mnc", &["MNC"]),
            freq: locate("frequency", &["Frequency", "SSRef"]),
            lat: locate("latitude", &["Latitude"]),
            lon: locate("longitude", &["Longitude"]),
            rsrp: locate("rsrp", &["RSRP"]),
            sinr: locate("sinr", &["SINR"]),
            pci: locate("pci", &["PCI"]),
        };
        let nr = locate("nr", &[&c.mobile_nr_column_name, "5G NR", "NR"]);
        if nr == usize::MAX {
            ensure!(
                !names.contains_key("nr"),
                "{path} · chýba vybraný stĺpec príznaku NR."
            );
            diag.warnings.push(format!(
                "{path} · chýba príznak NR. Súbor nemôže potvrdiť 5G NSA."
            ));
        }
        ensure!(
            m.mcc != usize::MAX && m.mnc != usize::MAX,
            "{path} potrebuje MCC a MNC."
        );
        flags.push(nr);
        t.maps.push(m);
    }
    let rules = (0..paths.len())
        .map(|i| filters::Rules::new(&t, loader.rules, Some(i)))
        .collect::<Result<Vec<_>>>()?;
    let network = |(mcc, mnc): Network| u32::from(mcc) * 1000 + u32::from(mnc);
    let mut anchors = Vec::new();
    let mut targets = Vec::new();
    diag.read += t.rows.len();
    for (i, r) in t.rows.iter().enumerate() {
        if i.is_multiple_of(4096) {
            loader.progress.stop.check()?;
        }
        let m = t.map(r);
        let flag = mobile::nr(r.get(flags[r.source]));
        let Some(time) = r.time else {
            diag.reject(Technology::Lte, &paths[r.source], r.original, "chýba čas");
            continue;
        };
        if flag.is_empty() {
            diag.reject(
                Technology::Lte,
                &paths[r.source],
                r.original,
                "chýba alebo je chybný príznak NR",
            );
            continue;
        }
        radio::networks(
            r,
            m,
            &rules[r.source],
            number(r.get(m.freq)),
            c.keep_original_rows,
            &mut targets,
        )?;
        if targets.is_empty() {
            diag.reject(
                Technology::Lte,
                &paths[r.source],
                r.original,
                "chýba platný operátor",
            );
        }
        anchors.extend(targets.iter().map(|&op| blood::SurveyAnchor {
            ms: time,
            network: network(op),
            yes: u8::from(flag == "yes"),
            timed: 1,
        }));
    }
    loader.progress.stop.check()?;
    let n = blood::survey_anchors(&mut anchors);
    anchors.truncate(n as usize);
    let mut missing_time = 0;
    let mut queries = Vec::with_capacity(batch.ds.samples.len().min(4096));
    for chunk in batch.ds.samples.chunks(4096) {
        loader.progress.stop.check()?;
        queries.clear();
        queries.extend(chunk.iter().map(|s| {
            let time = batch.ds.table.rows[s.index].time;
            blood::SurveyAnchor {
                ms: time.unwrap_or_default(),
                timed: time.is_some().into(),
                yes: 0,
                network: network(batch.data[s.datum].network),
            }
        }));
        missing_time += blood::survey_sync(&anchors, &mut queries, c.mobile_time_tolerance_ms);
        for (s, v) in chunk.iter().zip(&queries) {
            batch.data[s.datum].nr = v.yes != 0;
        }
    }
    if missing_time > 0 {
        diag.warnings.push(format!(
            "Bez času nemožno overiť NSA cez LTE pre {missing_time} meraní 5G."
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interleaved_files_keep_first_schema_times_and_gap_runs_across_batches() {
        let stop = Cancellation::default();
        let mut ds = Dataset {
            table: Table::default(),
            samples: Vec::new(),
            headings: Vec::new(),
            points: (0..=4210)
                .filter(|&i| i != 108)
                .map(|id| (Zone(id, 0), Point(-573686.657, -1280322.097)))
                .collect(),
        };
        let mut expected = BTreeMap::<i64, BTreeMap<usize, (i64, i64)>>::new();
        let mut first = BTreeMap::new();
        for index in 0..25001 {
            let id = [21, 90, 90, 121, 4140, 90, 4195, 4210][index % 8];
            let source = (index * 13 + 2) % 5;
            let time = (id != 121 && index % 7 != 0).then_some((index as i64 * 7919) % 100_003);
            first.entry(id).or_insert(source);
            if let Some(t) = time
                && (22..=4195).contains(&id)
            {
                let span = expected
                    .entry(id)
                    .or_default()
                    .entry(source)
                    .or_insert((t, t));
                span.0 = span.0.min(t);
                span.1 = span.1.max(t);
            }
            ds.table.rows.push(Row {
                source,
                time,
                ..Default::default()
            });
            ds.samples.push(Sample {
                index,
                zone: Zone(id, 0),
                ..Default::default()
            });
        }
        let mut c = Config {
            mode: Some(Mode::Coverage),
            ..Default::default()
        };
        c.coverage.start_segment = Some(22);
        c.coverage.end_segment = Some(4195);
        let mut out = Summary {
            diagnostics: Some(Diagnostics::default()),
            ..Default::default()
        };
        let mut sites = Sites::new();
        segment_sites(&mut ds, &c, &[], &mut out, &mut sites, &stop).unwrap();
        assert_eq!(out.segment_times, expected);
        for (&Zone(id, _), site) in &sites {
            assert_eq!(
                site.signal_source,
                *first.range(..=id).next_back().unwrap().1,
                "zone {id}"
            );
        }
        let d = out.diagnostics.unwrap();
        assert_eq!(sites.len(), 4195 - 22);
        assert_eq!(d.empty_segments, sites.len() - 4);
        assert_eq!(d.longest_empty_range, Some([122, 4139]));
        assert!(!sites.contains_key(&Zone(108, 0)));
        assert_eq!(sites[&Zone(22, 0)].signal_source, 2);
        assert_eq!(sites[&Zone(90, 0)].signal_source, 0);
    }
}

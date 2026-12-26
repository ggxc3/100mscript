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
        let before = ds.samples.len();
        ds.samples.retain(|s| {
            ds.table.rows[s.index]
                .time
                .is_some_and(|t| !windows.iter().any(|&(a, b)| a <= t && t <= b))
        });
        out.excluded_measurements += before - ds.samples.len();
    }
    let diag = out.diagnostics.as_mut().unwrap();
    match c.task() {
        Mode::Area => {
            let grid = grid.context("Chýba definičný súbor.")?;
            let code = c.coverage.municipality_code.trim();
            let mut last_rejected = None;
            let mut keep = 0;
            for i in 0..ds.samples.len() {
                if i.is_multiple_of(4096) {
                    stop.check()?;
                }
                let s = &mut ds.samples[i];
                let r = &ds.table.rows[s.index];
                let Some(cell) = grid.lookup(s.xy) else {
                    if last_rejected != Some(s.index) {
                        diag.outside_grid += 1;
                        diag.note(&paths[r.source], r.original, "mimo mriežky UTM 34N");
                        last_rejected = Some(s.index);
                    }
                    continue;
                };
                if !code.is_empty() && grid.labels(cell)[1] != code {
                    if last_rejected != Some(s.index) {
                        diag.outside_municipality += 1;
                        last_rejected = Some(s.index);
                    }
                    continue;
                }
                s.zone = Zone(i64::from(cell.id), 0);
                sites.entry(s.zone).or_insert_with(|| Site {
                    cell: Some(cell),
                    ..Site::new(cell.location())
                });
                ds.samples.swap(i, keep);
                keep += 1;
            }
            ds.samples.truncate(keep);
        }
        Mode::Points => {
            // As in Zóny, filtering (including sharing) precedes the GPS
            // average. LTE and 5G centres are computed independently.
            let mut sums = vec![(0., 0., 0usize); paths.len()];
            for s in &ds.samples {
                let (lon, lat, n) = &mut sums[ds.table.rows[s.index].source];
                *lon += s.xy.0;
                *lat += s.xy.1;
                *n += 1;
            }
            let mut radius_counts = vec![(0usize, 0usize); paths.len()];
            let mut last_accepted = None;
            let geodesic = Geodesic::wgs84();
            let mut keep = 0;
            let mut last_rejected = None;
            for i in 0..ds.samples.len() {
                if i.is_multiple_of(2048) {
                    stop.check()?;
                }
                let s = &mut ds.samples[i];
                let r = &ds.table.rows[s.index];
                let (lon, lat, n) = sums[r.source];
                let center = Point(lon / n as f64, lat / n as f64);
                s.zone = Zone(r.source as i64 + 1, 0);
                let d: f64 = geodesic.inverse(center.1, center.0, s.xy.1, s.xy.0);
                if !d.is_finite() || d > c.coverage.radius_m {
                    if last_rejected != Some(s.index) {
                        radius_counts[r.source].1 += 1;
                        diag.outside_radius += 1;
                        diag.note(&paths[r.source], r.original, "mimo polomeru stanovišťa");
                        last_rejected = Some(s.index);
                    }
                    continue;
                }
                if last_accepted != Some(s.index) {
                    radius_counts[r.source].0 += 1;
                    last_accepted = Some(s.index);
                }
                sites.entry(s.zone).or_insert_with(|| Site::new(center));
                ds.samples.swap(i, keep);
                keep += 1;
            }
            ds.samples.truncate(keep);
            for (Zone(id, _), site) in &mut sites {
                site.radius_counts = Some(radius_counts[*id as usize - 1]);
            }
        }
        Mode::Coverage => {
            let mut segment_sources = BTreeMap::new();
            ds.samples
                .par_iter_mut()
                .enumerate()
                .try_for_each(|(i, s)| -> Result<()> {
                    if i.is_multiple_of(4096) {
                        stop.check()?;
                    }
                    s.xy = projection::forward(s.xy);
                    ensure!(
                        s.xy.0.is_finite() && s.xy.1.is_finite(),
                        "Chyba transformácie GPS."
                    );
                    if !line {
                        let (u, v) = s.xy.cell(c.zone_size_m);
                        s.zone = Zone(u, v);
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
                if paths.len() > 1 {
                    // Each route starts with a measured segment. Retain the
                    // local schema even after excluding times or a route prefix.
                    for s in &ds.samples {
                        segment_sources
                            .entry(s.zone)
                            .or_insert(ds.table.rows[s.index].source);
                    }
                }
                timing::cut(ds, c, &windows, out);
                let start = c.coverage.start_segment.unwrap_or_default();
                let end = c.coverage.end_segment.unwrap_or(u64::MAX);
                let selected = |z: Zone| (start..=end).contains(&(z.0 as u64));
                let (n, m) = (ds.samples.len(), ds.points.len());
                ds.points.retain(|z, _| selected(*z));
                ds.samples.retain(|s| selected(s.zone));
                out.excluded_zones += m - ds.points.len();
                out.excluded_measurements += n - ds.samples.len();
                for s in &ds.samples {
                    if let Some(t) = ds.table.rows[s.index].time {
                        let span = out
                            .segment_times
                            .entry(s.zone.0)
                            .or_default()
                            .entry(ds.table.rows[s.index].source)
                            .or_insert((t, t));
                        span.0 = span.0.min(t);
                        span.1 = span.1.max(t);
                    }
                }
            } else {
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
            for (&z, &xy) in &ds.points {
                sites.insert(
                    z,
                    Site {
                        xy,
                        gps: projection::inverse(xy),
                        signal_source: segment_sources
                            .range(..=z)
                            .next_back()
                            .map_or(0, |(_, &i)| i),
                        ..Default::default()
                    },
                );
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
    if line {
        // Keep fully empty segments distinct from a single absent network.
        // A cut in the route must also break the run of empty segments.
        let diag = out.diagnostics.as_mut().unwrap();
        let mut run: Option<[u64; 2]> = None;
        for (&Zone(id, _), site) in &sites {
            if site.first.is_some() {
                run = None;
                continue;
            }
            diag.empty_segments += 1;
            let end = id as u64;
            let start = match run {
                Some([first, previous]) if previous + 1 == end => first,
                _ => end,
            };
            run = Some([start, end]);
            if diag
                .longest_empty_range
                .is_none_or(|[a, b]| end - start > b - a)
            {
                diag.longest_empty_range = run;
            }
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
    let mut lookup = HashMap::<Network, mobile::Lookup>::new();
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
        for &op in &targets {
            lookup.entry(op).or_default().add(time, flag == "yes");
        }
    }
    for v in lookup.values_mut() {
        v.sort();
    }
    let mut missing_time = 0;
    for (i, s) in batch.ds.samples.iter().enumerate() {
        if i.is_multiple_of(4096) {
            loader.progress.stop.check()?;
        }
        let d = &mut batch.data[s.datum];
        let time = batch.ds.table.rows[s.index].time;
        missing_time += usize::from(time.is_none());
        d.nr = time.and_then(|time| {
            lookup
                .get(&d.network)?
                .check(time, c.mobile_time_tolerance_ms)
        }) == Some(true);
    }
    if missing_time > 0 {
        diag.warnings.push(format!(
            "Bez času nemožno overiť NSA cez LTE pre {missing_time} meraní 5G."
        ));
    }
    Ok(())
}

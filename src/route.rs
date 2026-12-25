//! Fit each CSV track onto a common distance axis. A junction alone must
//! never be enough to collapse two different legs onto the same segments.
use super::*;
const EPS: f64 = 1e-9;
const MAX: usize = 2000;
const TOL: f64 = 75.;
#[derive(Clone, Copy, Default)]
struct Placement {
    offset: f64,
    reverse: bool,
}
#[derive(Clone, Copy)]
struct Vertex {
    row: usize,
    xy: Point,
    d: f64,
}
#[derive(Default)]
struct Track {
    v: Vec<Vertex>,
    length: f64,
    samples: Vec<Vertex>,
}
impl Track {
    // The overlap search is incremental. Where chronology cannot decide
    // between simultaneous recordings, use the longest available baseline.
    // Tie-break using the geometry itself, never a path or a source index.
    fn geometry_order(&self, other: &Self) -> std::cmp::Ordering {
        other.length.total_cmp(&self.length).then_with(|| {
            self.v
                .iter()
                .zip(&other.v)
                .map(|(a, b)| {
                    a.xy.0
                        .total_cmp(&b.xy.0)
                        .then_with(|| a.xy.1.total_cmp(&b.xy.1))
                })
                .find(|o| !o.is_eq())
                .unwrap_or_else(|| self.v.len().cmp(&other.v.len()))
        })
    }

    fn push(&mut self, row: usize, xy: Point) {
        if let Some(p) = self.v.last() {
            self.length += xy.distance(p.xy)
        }
        self.v.push(Vertex {
            row,
            xy,
            d: self.length,
        });
    }
    fn at(&self, d: f64) -> Point {
        let i = self.v.partition_point(|p| p.d < d);
        if i == 0 {
            return self.v[0].xy;
        }
        let a = self.v[i - 1];
        let Some(b) = self.v.get(i) else { return a.xy };
        if b.d - a.d <= EPS {
            return b.xy;
        }
        a.xy.lerp(b.xy, (d - a.d) / (b.d - a.d))
    }
    fn global(&self, p: Placement, d: f64) -> f64 {
        p.offset + if p.reverse { self.length - d } else { d }
    }
    fn sample(&mut self) {
        let n = self.v.len().min(MAX);
        if n == 1 || self.length <= EPS {
            self.samples.push(self.v[0]);
            return;
        }
        for i in 0..n {
            let target = self.length * i as f64 / (n - 1) as f64;
            let mut j = self
                .v
                .partition_point(|p| p.d < target)
                .min(self.v.len() - 1);
            if j > 0 && (self.v[j - 1].d - target).abs() < (self.v[j].d - target).abs() {
                j -= 1
            }
            let v = self.v[j];
            if self
                .samples
                .last()
                .is_none_or(|p| (p.d - v.d).abs() > EPS || p.xy.distance(v.xy) > EPS)
            {
                self.samples.push(v);
            }
        }
    }
    fn overlaps(&self, p: Placement, t: &Self, q: Placement) -> bool {
        let start = p.offset.max(q.offset);
        let end = (p.offset + self.length).min(q.offset + t.length);
        if end <= start + EPS {
            return true;
        }
        let n = (((end - start) / TOL).ceil() as usize + 1).clamp(2, MAX);
        let mut good = 0;
        for i in 0..n {
            let d = start + (end - start) * i as f64 / (n - 1) as f64;
            let xy = |t: &Self, p: Placement| {
                let a = d - p.offset;
                t.at(if p.reverse { t.length - a } else { a })
            };
            let error = xy(self, p).distance(xy(t, q));
            if error > 4. * TOL {
                return false;
            }
            if error <= 2. * TOL {
                good += 1
            }
        }
        good * 10 >= n * 9
    }
    fn align(&self, p: Placement, t: &Self) -> Option<Fit> {
        let mut bins: HashMap<_, Vec<Vertex>> = HashMap::new();
        for &v in &self.samples {
            bins.entry(v.xy.cell(TOL)).or_default().push(v)
        }
        let mut deltas = [vec![], vec![]];
        let mut left = HashSet::new();
        let mut right = HashSet::new();
        for a in &t.samples {
            let (x, y) = a.xy.cell(TOL);
            for i in x - 1..=x + 1 {
                for j in y - 1..=y + 1 {
                    let Some(list) = bins.get(&(i, j)) else {
                        continue;
                    };
                    for b in list {
                        if a.xy.distance(b.xy) > TOL {
                            continue;
                        }
                        left.insert(a.row);
                        right.insert(b.row);
                        let known = self.global(p, b.d);
                        deltas[0].push(known - a.d);
                        deltas[1].push(known - (t.length - a.d));
                    }
                }
            }
        }
        let needed = self.samples.len().min(t.samples.len()).min(2);
        if left.len().min(right.len()) < needed {
            return None;
        }
        let mut best = None;
        for (i, d) in deltas.iter_mut().enumerate() {
            let offset = median(d);
            for v in d.iter_mut() {
                *v = (*v - offset).abs()
            }
            let fit = Fit {
                place: Placement {
                    offset,
                    reverse: i == 1,
                },
                count: d.len(),
                mad: median(d),
            };
            if fit.mad <= TOL && self.overlaps(p, t, fit.place) && fit.better(&best) {
                best = Some(fit)
            }
        }
        best
    }
}
fn median(d: &mut [f64]) -> f64 {
    let m = d.len() / 2;
    let even = d.len().is_multiple_of(2);
    let (left, x, _) = d.select_nth_unstable_by(m, f64::total_cmp);
    if even {
        (left.iter().copied().fold(f64::NEG_INFINITY, f64::max) + *x) / 2.
    } else {
        *x
    }
}
struct Fit {
    place: Placement,
    count: usize,
    mad: f64,
}
impl Fit {
    fn better(&self, best: &Option<Self>) -> bool {
        best.as_ref()
            .is_none_or(|b| self.count > b.count || self.count == b.count && self.mad < b.mad)
    }
}
fn fits(tracks: &[Track], t: &Track, p: Placement, known: &[Option<Placement>]) -> bool {
    tracks
        .iter()
        .zip(known)
        .all(|(k, q)| q.is_none_or(|q| k.overlaps(q, t, p)))
}

/// Fit one group of mutually consistent recordings, leaving other drives
/// unplaced. The longest drive in the group provides the reference axis.
fn align(
    tracks: &[Track],
    candidates: &[usize],
    stop: &Cancellation,
) -> Result<Vec<Option<Placement>>> {
    let mut placed = vec![None; tracks.len()];
    let mut seed = candidates[0];
    for &i in candidates {
        if tracks[i].length > tracks[seed].length {
            seed = i
        }
    }
    placed[seed] = Some(Placement::default());
    loop {
        let mut changed = false;
        for &i in candidates {
            if placed[i].is_some() {
                continue;
            }
            let t = &tracks[i];
            let mut best = None;
            for &j in candidates {
                stop.check()?;
                if let Some(q) = placed[j]
                    && let Some(f) = tracks[j].align(q, t)
                    && f.better(&best)
                    && fits(tracks, t, f.place, &placed)
                {
                    best = Some(f)
                }
            }
            if let Some(f) = best {
                placed[i] = Some(f.place);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    Ok(placed)
}

/// For coverage, do not manufacture a drive from the end of one recording
/// to the start of another. Each unconnected group starts a fresh segment,
/// while global IDs stay unique for map selection and time exclusions.
fn coverage_positions(
    tracks: &[Track],
    size: f64,
    stop: &Cancellation,
) -> Result<(Vec<Placement>, Vec<u64>)> {
    let mut remaining = (0..tracks.len()).collect::<Vec<_>>();
    let mut groups = Vec::new();
    while !remaining.is_empty() {
        stop.check()?;
        let placed = align(tracks, &remaining, stop)?;
        remaining.retain(|&i| placed[i].is_none());
        let group = placed
            .into_iter()
            .enumerate()
            .filter_map(|(i, p)| Some((i, p?)))
            .collect::<Vec<_>>();
        groups.push(group);
    }
    groups.sort_by_key(|group| group[0].0);
    let mut starts = Vec::with_capacity(groups.len());
    let mut places = vec![Placement::default(); tracks.len()];
    let mut first = 0;
    for group in groups {
        // Orient the axis in the direction of the first recording even if
        // a longer reference drive travelled in the opposite direction.
        let flip = group
            .iter()
            .find(|(i, _)| tracks[*i].length > EPS)
            .is_some_and(|(_, p)| p.reverse);
        let left = group.iter().map(|(_, p)| p.offset).fold(0., f64::min);
        let right = group
            .iter()
            .map(|(i, p)| p.offset + tracks[*i].length)
            .fold(0., f64::max);
        let origin = first as f64 * size;
        starts.push(first);
        for (i, mut p) in group {
            let local = if flip {
                p.reverse = !p.reverse;
                right - (p.offset + tracks[i].length)
            } else {
                p.offset - left
            };
            p.offset = origin + local;
            places[i] = p;
        }
        let last = id(origin + (right - left), size).0;
        ensure!(last < i64::MAX, "Neplatná dĺžka trasy.");
        first = last as u64 + 1;
    }
    Ok((places, starts))
}

fn positions(tracks: &[Track], size: f64, stop: &Cancellation) -> Result<Vec<Placement>> {
    let mut placed = align(tracks, &(0..tracks.len()).collect::<Vec<_>>(), stop)?;
    // No continuous overlap. Try both orientations at every free endpoint.
    for (i, t) in tracks.iter().enumerate() {
        stop.check()?;
        if placed[i].is_some() {
            continue;
        }
        let mut min = f64::INFINITY;
        let mut best = None;
        let mut last = f64::NEG_INFINITY;
        for (k, q) in tracks.iter().zip(&placed) {
            let Some(q) = *q else { continue };
            last = last.max(q.offset + k.length);
            for reverse in [false, true] {
                for (end, a) in [k.v[0], k.v[k.v.len() - 1]].iter().enumerate() {
                    let after = (end == 1) ^ (q.reverse && k.length > 0.);
                    for b in [t.v[0], t.v[t.v.len() - 1]] {
                        let d = if reverse { t.length - b.d } else { b.d };
                        if (after && d.abs() > EPS) || (!after && (d - t.length).abs() > EPS) {
                            continue;
                        }
                        let dist = a.xy.distance(b.xy);
                        if dist >= min {
                            continue;
                        }
                        let candidate = Placement {
                            reverse,
                            offset: k.global(q, a.d) - d + if after { dist } else { -dist },
                        };
                        if fits(tracks, t, candidate, &placed) {
                            min = dist;
                            best = Some(candidate)
                        }
                    }
                }
            }
        }
        placed[i] = best.or(Some(Placement {
            reverse: false,
            offset: last + size,
        }));
    }
    let origin = placed
        .iter()
        .flatten()
        .map(|p| p.offset)
        .fold(f64::INFINITY, f64::min);
    Ok(placed
        .into_iter()
        .flatten()
        .map(|mut p| {
            p.offset -= origin;
            p
        })
        .collect())
}
pub(super) fn id(d: f64, size: f64) -> Zone {
    Zone(((d + EPS) / size).floor() as i64, 0)
}
fn boundaries(
    a: Vertex,
    b: Vertex,
    size: f64,
    points: &mut BTreeMap<Zone, Point>,
    stop: &Cancellation,
) -> Result<()> {
    if a.d == b.d {
        return Ok(());
    }
    let low = id(a.d.min(b.d), size).0;
    let high = id(a.d.max(b.d), size).0;
    ensure!(
        high < i64::MAX && high - low <= 10_000_000,
        "Priveľa úsekov medzi bodmi. Skontroluj GPS a veľkosť úseku."
    );
    for n in low + 1..=high {
        if n & 4095 == 0 {
            stop.check()?;
        }
        points.entry(Zone(n, 0)).or_insert_with(|| {
            a.xy.lerp(b.xy, ((n as f64 * size - a.d) / (b.d - a.d)).clamp(0., 1.))
        });
    }
    Ok(())
}
pub(super) fn assign(ds: &mut Dataset, c: &Config, stop: &Cancellation) -> Result<Vec<u64>> {
    if ds.samples.is_empty() {
        return Ok(Vec::new());
    }
    let mut tracks: Vec<Track> = vec![];
    let mut seen = HashMap::new();
    for (i, s) in ds.samples.iter().enumerate() {
        let index = *seen
            .entry(c.track_index(ds.table.rows[s.index].source))
            .or_insert_with(|| {
                tracks.push(Track::default());
                tracks.len() - 1
            });
        tracks[index].push(i, s.xy)
    }
    // Rows retain their original ordering for provenance and signal ties.
    // Only the order used to fit the separate paths is affected here.
    let start = |t: &Track| ds.table.rows[ds.samples[t.v[0].row].index].time;
    let coverage = c.task() == Mode::Coverage;
    if coverage {
        tracks.sort_by_key(|t| start(t).unwrap_or(i64::MAX));
    }
    for batch in tracks.chunk_by_mut(|a, b| start(a) == start(b)) {
        if batch.len() > 1 && start(&batch[0]).is_some() {
            batch.sort_by(Track::geometry_order);
        }
    }
    for t in &mut tracks {
        t.sample()
    }
    let size = c.zone_size_m;
    let (places, starts) = if coverage {
        coverage_positions(&tracks, size, stop)?
    } else {
        (positions(&tracks, size, stop)?, Vec::new())
    };
    let mut all = vec![];
    for (t, p) in tracks.iter().zip(places) {
        // boundaries() crosses positive multiples of the segment length.
        // Distance zero is itself a boundary. On a reversed track, the first
        // sample encountered in segment 0 can be almost a full segment away.
        let origin_zone = id(p.offset, size);
        if p.offset == 0.
            || starts.binary_search(&(origin_zone.0 as u64)).is_ok()
                && (p.offset - origin_zone.0 as f64 * size).abs() <= EPS
        {
            let origin = if p.reverse { t.v.len() - 1 } else { 0 };
            ds.points.entry(origin_zone).or_insert(t.v[origin].xy);
        }
        let mut prev = None;
        for v in &t.v {
            if v.row.is_multiple_of(4096) {
                stop.check()?;
            }
            let now = Vertex {
                d: t.global(p, v.d),
                ..*v
            };
            if let Some(a) = prev {
                boundaries(a, now, size, &mut ds.points, stop)?
            }
            if tracks.len() > 1 && c.include_empty_zones && !coverage {
                all.push(now)
            }
            prev = Some(now);
            let s = &mut ds.samples[v.row];
            s.distance = now.d;
            s.zone = id(now.d, size);
        }
    }
    all.sort_unstable_by(|a, b| {
        a.d.total_cmp(&b.d)
            .then(a.xy.0.total_cmp(&b.xy.0))
            .then(a.xy.1.total_cmp(&b.xy.1))
    });
    for pair in all.windows(2) {
        boundaries(pair[0], pair[1], size, &mut ds.points, stop)?
    }
    for t in tracks {
        for v in t.v {
            ds.points.entry(ds.samples[v.row].zone).or_insert(v.xy);
        }
    }
    Ok(starts)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(a: Point, b: Point) -> Vec<Point> {
        (0..=50).map(|i| a.lerp(b, i as f64 / 50.)).collect()
    }
    fn route(paths: &[Vec<Point>], empty: bool) -> Dataset {
        recordings(paths, empty, false)
    }

    fn recordings(paths: &[Vec<Point>], empty: bool, timestamped: bool) -> Dataset {
        let mut ds = Dataset {
            table: Table::default(),
            samples: vec![],
            points: BTreeMap::new(),
            headings: vec![],
        };
        for (source, vertices) in paths.iter().enumerate() {
            for (i, &xy) in vertices.iter().enumerate() {
                ds.samples.push(Sample {
                    index: ds.table.rows.len(),
                    xy,
                    ..Default::default()
                });
                ds.table.rows.push(Row {
                    source,
                    time: timestamped.then_some(i as i64),
                    ..Default::default()
                });
            }
        }
        let c = Config {
            include_empty_zones: empty,
            ..Default::default()
        };
        assign(&mut ds, &c, &Cancellation::default()).unwrap();
        ds
    }

    #[test]
    fn simultaneous_devices_fit_the_same_segments_in_any_file_order() {
        let paths = [
            line(Point(0., 0.), Point(2300., 0.)),
            line(Point(3750., 2.), Point(1000., 3.)),
            line(Point(300., 5.), Point(1950., 4.)),
            line(Point(4200., 9.), Point(3420., 1.)),
        ];
        let expected = recordings(&paths, true, true);
        let length = paths[0].len();
        for i in 0..4 {
            for j in (0..4).filter(|&j| j != i) {
                for k in (0..4).filter(|&k| k != i && k != j) {
                    let order = [i, j, k, 6 - i - j - k];
                    let inputs = order.map(|idx| paths[idx].clone());
                    let output = recordings(&inputs, true, true);
                    assert_eq!(output.points, expected.points);
                    for (group, id) in output.samples.chunks_exact(length).zip(order) {
                        for (a, b) in group.iter().zip(&expected.samples[id * length..]) {
                            assert_eq!((a.zone, a.distance, a.xy), (b.zone, b.distance, b.xy));
                        }
                    }
                }
            }
        }
    }

    fn assert_span(ds: &Dataset, min: f64) {
        let mut groups = HashMap::<_, Vec<Point>>::new();
        let mut last: f64 = 0.;
        for s in &ds.samples {
            last = last.max(s.distance);
            let near = groups.entry(s.zone).or_default();
            assert!(
                near.iter().all(|p| s.xy.distance(*p) <= 250.),
                "segment {:?} contains remote locations",
                s.zone
            );
            near.push(s.xy);
        }
        assert!(last >= min, "route folded to {last} m");
    }

    #[test]
    fn perpendicular_continuations_are_never_folded() {
        let a = line(Point(0., 0.), Point(1000., 0.));
        let b = line(Point(1000., 0.), Point(1000., 1000.));
        assert_span(&route(&[a, b], false), 1900.);
    }
    #[test]
    fn closed_loop_keeps_all_four_legs_in_every_order() {
        let corners = [
            Point(0., 0.),
            Point(1200., 0.),
            Point(1200., 1000.),
            Point(0., 1000.),
        ];
        let leg = |i| line(corners[i], corners[(i + 1) % 4]);
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    if a == b || b == c || a == c {
                        continue;
                    }
                    let d = 6 - a - b - c;
                    let mut paths = [leg(a), leg(b), leg(c), leg(d)];
                    for _ in 0..2 {
                        assert_span(&route(&paths, false), 4200.);
                        paths[1].reverse();
                    }
                }
            }
        }
    }

    #[test]
    fn reversed_overlapping_tracks_share_identical_segment_numbers() {
        let a = line(Point(0., 0.), Point(800., 0.));
        let mut b = a.clone();
        b.reverse();
        let n = a.len();
        let ds = route(&[a, b], false);
        for (a, b) in ds.samples[..n].iter().zip(ds.samples[n..].iter().rev()) {
            assert_eq!(a.zone, b.zone);
        }
        assert_eq!(ds.points.len(), 9);
    }

    #[test]
    fn a_reversed_extension_uses_the_physical_start_of_segment_zero() {
        let main = line(Point(1000., 0.), Point(4000., 0.));
        let extension = line(Point(2050., 0.), Point(0., 0.));
        for empty in [true, false] {
            for paths in [
                [main.clone(), extension.clone()],
                [extension.clone(), main.clone()],
            ] {
                let ds = route(&paths, empty);
                let start = ds.samples.iter().find(|s| s.xy == Point(0., 0.)).unwrap();
                assert_eq!(start.distance, 0.);
                assert_eq!(ds.points[&Zone(0, 0)], start.xy);
                assert!((ds.points[&Zone(1, 0)].0 - 100.).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn distance_inside_a_gap_survives_without_fabricated_rows() {
        let paths = [
            line(Point(0., 0.), Point(1000., 0.)),
            line(Point(2000., 0.), Point(3000., 0.)),
        ];
        let measured = route(&paths, false);
        assert_span(&measured, 3000.);
        assert!(!measured.points.contains_key(&Zone(15, 0)));
        let full = route(&paths, true);
        assert_eq!(full.samples.len(), measured.samples.len());
        assert_eq!(full.points[&Zone(15, 0)], Point(1500., 0.));
        assert_eq!(full.points.len(), 31);
    }

    #[test]
    fn a_short_diversion_cannot_hide_behind_a_long_shared_route() {
        let track = |vertices: Vec<Point>| {
            let mut t = Track::default();
            for (i, p) in vertices.into_iter().enumerate() {
                t.push(i, p);
            }
            t.sample();
            t
        };
        let a = track(line(Point(0., 0.), Point(100_000., 0.)));
        let mut branch = line(Point(0., 0.), Point(98_000., 0.));
        branch.extend(line(Point(98_000., 0.), Point(98_000., 2000.)));
        let b = track(branch);
        assert!(!a.overlaps(Placement::default(), &b, Placement::default()));
    }
    #[test]
    fn segment_boundary_is_inclusive_despite_rounding_noise() {
        assert_eq!(id(100. - 1e-10, 100.), Zone(1, 0));
        assert_eq!(id(99.999, 100.), Zone(0, 0));
        assert_eq!(id(100., 100.), Zone(1, 0));
    }
}

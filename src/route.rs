//! The host supplies acquisition order and restores the original row indices.
//! Blood owns track alignment, distance, clipping boundaries and gap filling.
use super::*;

pub(super) fn assign(ds: &mut Dataset, c: &Config, stop: &Cancellation) -> Result<Vec<u64>> {
    let mut rows = Vec::with_capacity(ds.samples.len());
    let mut sources = 0;
    for (i, s) in ds.samples.iter().enumerate() {
        if i.is_multiple_of(4096) {
            stop.check()?;
        }
        let row = &ds.table.rows[s.index];
        let source = c.track_index(row.source);
        sources = sources.max(source + 1);
        rows.push(blood::RoutePoint {
            x: s.xy.0,
            y: s.xy.1,
            time: row.time.unwrap_or(i64::MAX),
            source: source as u64,
            ..Default::default()
        });
    }
    let mut starts = vec![0; sources];
    let mut count = 0;
    let mut knots = vec![blood::Knot::default(); rows.len().clamp(256, 65536)];
    loop {
        stop.check()?;
        let n = stop.with_poll(|| {
            blood::route(
                &mut rows,
                c.zone_size_m,
                u8::from(c.task() == Mode::Coverage),
                c.include_empty_zones.into(),
                &mut knots,
                &mut starts,
                &mut count,
            )
        });
        stop.check()?;
        ensure!(n != -1, "Neplatná dĺžka trasy.");
        ensure!(
            n >= 0,
            "Priveľa úsekov medzi bodmi. Skontroluj GPS a veľkosť úseku."
        );
        let n = usize::try_from(n)?;
        if n <= knots.len() {
            knots.truncate(n);
            break;
        }
        knots.try_reserve_exact(n - knots.len())?;
        knots.resize(n, blood::Knot::default());
    }
    stop.check()?;
    for (s, r) in ds.samples.iter_mut().zip(rows) {
        s.zone = Zone(r.id, 0);
        s.distance = r.distance;
    }
    ds.points
        .extend(knots.into_iter().map(|k| (Zone(k.id, 0), Point(k.x, k.y))));
    starts.truncate(usize::try_from(count)?);
    Ok(starts.into_iter().map(|s| s as u64).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_is_visible_inside_the_solver_and_scoped_to_one_job() {
        let run = || {
            let mut rows = [blood::RoutePoint::default(); 2];
            rows[1].x = 250.;
            blood::route(
                &mut rows,
                100.,
                1,
                0,
                &mut [blood::Knot::default(); 3],
                &mut [0],
                &mut 0,
            )
        };
        let outer = Cancellation::default();
        let other = Cancellation::default();
        outer.with_poll(|| {
            assert_eq!(run(), 3);
            assert!(outer.cancel());
            assert_eq!(run(), -3);
            assert_eq!(other.with_poll(run), 3);
            assert_eq!(run(), -3);
            assert_eq!(std::thread::spawn(run).join().unwrap(), 3);
        });
        assert_eq!(run(), 3);
    }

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
        let a = line(Point(0., 0.), Point(100_000., 0.));
        let mut b = line(Point(0., 0.), Point(98_000., 0.));
        b.extend(line(Point(98_000., 0.), Point(98_000., 2000.)));
        let ds = route(&[a, b], false);
        // Both recordings touch at the same endpoint. The original engine
        // puts them on different sides of it, so their interiors never overlap.
        assert_eq!(ds.samples[0].zone, Zone(1000, 0));
        assert_eq!(ds.samples[51].zone, Zone(1000, 0));
        assert_eq!(ds.samples[50].zone, Zone(2000, 0));
        assert_eq!(ds.samples.last().unwrap().zone, Zone(0, 0));
    }
    #[test]
    fn segment_boundary_is_inclusive_despite_rounding_noise() {
        for (d, expected) in [(100. - 1e-10, 1), (99.999, 0), (100., 1)] {
            let ds = route(&[vec![Point(0., 0.), Point(d, 0.)]], false);
            assert_eq!(ds.samples[1].zone, Zone(expected, 0));
        }
    }
}

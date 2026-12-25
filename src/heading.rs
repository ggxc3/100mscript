//! Direction is a map attribute. Determine it while we still know acquisition
//! order, before grouping, sorting by cell, clipping or thinning the map.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heading {
    /// Unit vector in the same east/north projection as the displayed track.
    pub east: f32,
    pub north: f32,
}

impl Heading {
    fn unit(x: f64, y: f64) -> Option<Self> {
        let d = x.hypot(y);
        if !d.is_finite() || d <= 1e-6 {
            return None;
        }
        Some(Self {
            east: (x / d) as f32,
            north: (y / d) as f32,
        })
    }

    fn tangent(incoming: Option<Self>, outgoing: Option<Self>) -> Option<Self> {
        // Equal weights keep an isolated long GPS step from dominating the
        // direction at a bend. At a reversal use the departing bearing.
        match (incoming, outgoing) {
            (Some(a), Some(b)) => {
                Self::unit(f64::from(a.east + b.east), f64::from(a.north + b.north)).or(Some(b))
            }
            _ => incoming.or(outgoing),
        }
    }
}

/// All co-located fixes in a run get the same tangent. Work stays linear
/// even for thousands of radio observations from a single stationary fix.
pub(super) fn orient<T>(
    track: &mut [T],
    fix: impl Fn(&T) -> (Point, Option<i64>),
    mut set: impl FnMut(&mut T, Option<Heading>),
    cuts: &[(i64, i64)],
    stop: &Cancellation,
) -> Result<()> {
    let Some(first) = track.first() else {
        return Ok(());
    };
    let (mut at, mut time) = fix(first);
    let mut start = 0;
    let mut incoming = None;
    for i in 1..track.len() {
        if i.is_multiple_of(4096) {
            stop.check()?;
        }
        let (next, t) = fix(&track[i]);
        // Beam timestamps within one GPS fix can be out of order. They
        // share a direction unless a user-selected cut separates them.
        let split = time.zip(t).is_some_and(|(a, b)| {
            (next != at && b < a)
                || cuts
                    .iter()
                    .any(|&(from, to)| a.min(b) < from && to < a.max(b))
        });
        if !split && next == at {
            time = t.or(time);
            continue;
        }
        let outgoing = if split {
            None
        } else {
            Heading::unit(next.0 - at.0, next.1 - at.1)
        };
        let direction = Heading::tangent(incoming, outgoing);
        for item in &mut track[start..i] {
            set(item, direction);
        }
        incoming = outgoing;
        start = i;
        at = next;
        time = t;
    }
    for item in &mut track[start..] {
        set(item, incoming);
    }
    stop.check()
}

impl Dataset {
    /// Samples from several drives can be interleaved by timestamp. Keep
    /// separate tracks unless they explicitly form one continuous route.
    pub(super) fn orient_map(&mut self, c: &Config, stop: &Cancellation) -> Result<()> {
        if c.task() == Mode::Points {
            // A station is static, even when its GPS fixes drift.
            return Ok(());
        }
        let mut tracks: Vec<Vec<&Sample>> = vec![vec![]; self.table.schemas.len()];
        for (i, sample) in self.samples.iter().enumerate() {
            if i.is_multiple_of(4096) {
                stop.check()?;
            }
            let source = self.table.rows[sample.index].source;
            let file = if c.zone_mode == "segments" {
                c.track_index(source)
            } else {
                source
            };
            let track = &mut tracks[file];
            if track.last().is_none_or(|s| s.index != sample.index) {
                track.push(sample);
            }
        }
        let cuts = timing::windows(&c.time_windows)?;
        self.headings.resize(self.table.rows.len(), None);
        for track in &mut tracks {
            orient(
                track,
                |sample| {
                    let xy = sample.xy;
                    let point = if c.task() == Mode::Area {
                        projection::forward(xy)
                    } else {
                        xy
                    };
                    (point, self.table.rows[sample.index].time)
                },
                |sample, direction| self.headings[sample.index] = direction,
                &cuts,
                stop,
            )?;
        }
        Ok(())
    }

    pub(super) fn heading(&self, row: usize) -> Option<Heading> {
        self.headings.get(row).copied().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beam_times_can_go_backwards_at_a_single_gps_fix_but_cuts_still_apply() {
        // A 5G scan can report several beams out of time order at the
        // same position. An excluded interval can also start and end there.
        let fixes = [
            (0., 0., 1000),
            (1., 0., 2020),
            (1., 0., 2000),
            (1., 0., 2060),
            (1., 0., 2040),
            (1., 1., 3000),
        ];
        let bearings = |cuts: &[(i64, i64)]| {
            let mut rows = fixes.map(|(x, y, t)| (Point(x, y), Some(t), None));
            orient(
                &mut rows,
                |p| (p.0, p.1),
                |p, h| p.2 = h,
                cuts,
                &Cancellation::default(),
            )
            .unwrap();
            rows.map(|p| p.2)
        };
        let east = Heading::unit(1., 0.);
        let north = Heading::unit(0., 1.);
        let turn = Heading::unit(1., 1.);
        assert_eq!(bearings(&[]), [east, turn, turn, turn, turn, north]);
        assert_eq!(
            bearings(&[(2025, 2035)]),
            [east, east, east, north, north, north]
        );
    }

    #[test]
    fn tangents_skip_repeated_fixes_and_break_at_cuts_and_time_resets() {
        let positions = [
            (0., 0., 0),
            (0., 0., 1),
            (12., 0., 2),
            (12., 0., 2),
            (12., 4., 3),
            (30., 0., 7),
            (20., 0., 8),
            (30., 0., 9),
            (40., 20., 0),
            (40., 20., 1),
        ];
        let mut fixes = positions.map(|(x, y, t)| (Point(x, y), Some(t), None));
        orient(
            &mut fixes,
            |p| (p.0, p.1),
            |p, h| p.2 = h,
            &[(4, 6)],
            &Cancellation::default(),
        )
        .unwrap();
        let east = Some(Heading {
            east: 1.,
            north: 0.,
        });
        let west = Some(Heading {
            east: -1.,
            north: 0.,
        });
        let north = Some(Heading {
            east: 0.,
            north: 1.,
        });
        let ne = Heading::unit(1., 1.);
        assert_eq!(
            fixes.map(|p| p.2),
            [east, east, ne, ne, north, west, east, east, None, None]
        );
    }
}

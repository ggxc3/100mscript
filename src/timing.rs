use super::*;
use jiff::{
    civil::{Date, DateTime},
    tz::TimeZone,
};
static LOCAL: LazyLock<TimeZone> =
    LazyLock::new(|| TimeZone::get("Europe/Bratislava").expect("bundled IANA time zone"));

pub fn local_fields(ms: i64) -> Result<[String; 2]> {
    format_fields(ms, false)
}

/// The two occurrences of 02:xx during the autumn change of clock are
/// different GPS fixes. Keep the UTC offset in the editor in that hour.
/// ISO date + offset is already understood by the window parser.
pub fn interval_fields(ms: i64) -> Result<[String; 2]> {
    format_fields(ms, true)
}

fn format_fields(ms: i64, unambiguous: bool) -> Result<[String; 2]> {
    let t = jiff::Timestamp::from_millisecond(ms)?.to_zoned_datetime(LOCAL.clone());
    let mut time = format!("{}.{:03}", t.strftime("%H:%M:%S"), ms.rem_euclid(1000));
    if unambiguous && LOCAL.to_ambiguous_timestamp(t.datetime()).is_ambiguous() {
        time.push_str(&t.strftime("%:z").to_string());
        return Ok([t.strftime("%Y-%m-%d").to_string(), time]);
    }
    Ok([t.strftime("%d.%m.%Y").to_string(), time])
}

// All civil-time parsing and validation is in Blood. Jiff supplies the
// Bratislava zone transitions and the ISO parser for offset-aware strings.
// Reuse each second's zone lookup for a burst of millisecond measurements.
#[derive(Default)]
struct LocalZone(Option<(blood::WallClock, i64)>);
impl LocalZone {
    fn resolve(&mut self, mut clock: blood::WallClock) -> Option<i64> {
        let offset = i64::from(std::mem::take(&mut clock.ms));
        if let Some((cached, base)) = self.0
            && clock == cached
        {
            return Some(base + offset);
        }
        let dt = DateTime::new(
            clock.year,
            clock.month,
            clock.day,
            clock.hour,
            clock.minute,
            clock.second,
            0,
        )
        .ok()?;
        let base = LOCAL
            .to_ambiguous_timestamp(dt)
            .later()
            .ok()?
            .as_millisecond();
        self.0 = Some((clock, base));
        Some(base + offset)
    }
    fn local(&mut self, date: &str, time: &str) -> Option<i64> {
        let mut clock = blood::WallClock::default();
        if blood::local_clock(date.as_bytes(), time.as_bytes(), &mut clock) == 0 {
            return None;
        }
        self.resolve(clock)
    }
}

fn datetime(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(ts) = s.parse::<jiff::Timestamp>() {
        return Some(ts.as_millisecond());
    }
    let mut clock = blood::WallClock::default();
    if blood::split_clock(s.as_bytes(), &mut clock) == 0 {
        return None;
    }
    LocalZone::default().resolve(clock)
}

/// Dates used by the device exports and by the interval editor.
pub fn local_date(date: &str) -> Option<Date> {
    let mut day = blood::WallClock::default();
    if blood::date(date.as_bytes(), &mut day) == 0 {
        return None;
    }
    Date::new(day.year, day.month, day.day).ok()
}
pub(super) fn local(date: &str, time: &str) -> Option<i64> {
    LocalZone::default().local(date, time)
}
pub(super) fn utc(s: &str) -> Option<i64> {
    match blood::utc(s.as_bytes()) {
        i64::MIN => datetime(s),
        t => Some(t),
    }
}
pub(super) fn stamp(t: &mut Table, per_source: bool) {
    let locate = |columns: &[String]| {
        let names = ColumnNames::new(columns);
        let mut ids = [u64::MAX; 3];
        blood::time_fields(&names.data, &names.ends, &mut ids);
        ids.map(|id| id as usize)
    };
    let indices: Vec<_> = if per_source {
        t.schemas.iter().map(|s| locate(&s.columns)).collect()
    } else {
        vec![locate(&t.columns); t.schemas.len()]
    };
    t.rows.par_chunks_mut(4096).for_each(|rows| {
        let mut zone = LocalZone::default();
        for r in rows {
            // Keep the UTC instant supplied by SQC, including both occurrences
            // of 02:xx during the autumn clock change.
            if r.time.is_some() {
                continue;
            }
            let [date, time, utc_col] = indices[r.source];
            r.time = zone
                .local(r.get(date), r.get(time))
                .or_else(|| utc(r.get(utc_col)));
        }
    });
}

// Reorder owned CSV buffers in place using the stable permutation from
// Blood. Passing the buffers themselves across the ABI would copy strings.
pub(super) fn sort(rows: &mut [Row]) {
    let mut order = rows
        .iter()
        .enumerate()
        .map(|(i, r)| blood::TimeOrder {
            time: r.time.unwrap_or(i64::MAX),
            index: i as u64,
        })
        .collect::<Vec<_>>();
    blood::chronology(&mut order);
    for start in 0..rows.len() {
        let mut at = start;
        loop {
            let from = order[at].index as usize;
            order[at].index = at as u64;
            if from == start {
                break;
            }
            rows.swap(at, from);
            at = from;
        }
    }
}

type Span = (i64, i64);
pub(super) fn windows(windows: &[TimeWindow]) -> Result<Vec<Span>> {
    windows
        .iter()
        .map(|w| {
            let a = datetime(&w.start)
                .with_context(|| format!("Neplatný začiatok intervalu „{}“", w.start))?;
            let end = datetime(&w.end)
                .with_context(|| format!("Neplatný koniec intervalu „{}“", w.end))?;
            let b = blood::window_end(w.end.as_bytes(), end);
            ensure!(b >= a, "Koniec intervalu musí byť po začiatku.");
            Ok((a, b))
        })
        .collect()
}
pub(super) fn intervals(windows: &[Span]) -> Vec<blood::Interval> {
    windows
        .iter()
        .map(|&(start, end)| blood::Interval { start, end })
        .collect()
}
pub(super) fn cut(ds: &mut Dataset, c: &Config, windows: &[Span], out: &mut Summary) {
    if windows.is_empty() {
        return;
    }
    let windows = intervals(windows);
    let before = ds.samples.len();
    let rows = &ds.table.rows;
    if c.zone_mode != "segments" {
        let cells = ds
            .samples
            .iter()
            .map(|s| blood::TimedCell {
                x: s.zone.0,
                y: s.zone.1,
                time: rows[s.index].time.unwrap_or(i64::MIN),
            })
            .collect::<Vec<_>>();
        let mut mask = vec![0; cells.len()];
        out.excluded_zones = blood::cut_cells(&cells, &windows, &mut mask) as usize;
        let mut removed = mask.into_iter();
        ds.samples.retain(|_| removed.next() == Some(0));
    } else {
        let mut tracks = vec![vec![]; ds.table.schemas.len()];
        for s in &ds.samples {
            let r = &rows[s.index];
            if let Some(t) = r.time {
                tracks[c.track_index(r.source)].push(blood::DistanceTime {
                    time: t,
                    distance: s.distance,
                });
            }
        }
        let mut zones = ds
            .points
            .keys()
            .map(|z| blood::CutZone {
                x: z.0,
                y: z.1,
                blocked: 0,
            })
            .collect::<Vec<_>>();
        for track in tracks.iter_mut().filter(|v| !v.is_empty()) {
            blood::clip(track, &windows, c.zone_size_m, &mut zones);
        }
        let blocked = zones
            .into_iter()
            .filter(|z| z.blocked != 0)
            .map(|z| Zone(z.x, z.y))
            .collect::<HashSet<_>>();
        ds.samples.retain(|s| !blocked.contains(&s.zone));
        ds.points.retain(|z, _| !blocked.contains(z));
        out.excluded_zones = blocked.len();
    }
    out.excluded_measurements = before - ds.samples.len();
}
#[test]
fn time_formats() {
    let ms = datetime("2026-09-10T12:05:06.123Z").unwrap();
    assert_eq!(local("10.9.2026", "14:05:06,123"), Some(ms));
    for k in [0.001, 1., 1e3, 1e6] {
        assert_eq!(utc(&(ms as f64 * k).to_string()), Some(ms))
    }
}
#[test]
fn picked_fixes_round_trip_to_the_exact_millisecond_even_when_clocks_repeat() {
    for timestamp in [
        "2026-10-25T00:05:06.041Z",
        "2026-10-25T01:05:06.041Z",
        "2026-10-25T02:05:06.000Z",
    ] {
        let ms = datetime(timestamp).unwrap();
        let [date, time] = interval_fields(ms).unwrap();
        assert!(local_date(&date).is_some());
        let start = format!("{date} {time}");
        assert_eq!(
            windows(&[TimeWindow {
                start: start.clone(),
                end: start
            }])
            .unwrap(),
            [(ms, ms)]
        );
    }
}
#[test]
fn malformed_local_timestamps_do_not_override_valid_utc() {
    for (date, time) in [
        ("12.12.26", "12:30:00"),
        ("31.2.2026", "14:30:00"),
        ("10.09.2026", "12:30:10.123junk"),
        ("2026-09-10", "17:32:00."),
        ("2026.09-10", "11:31"),
        ("10.09.2026", "13:12:07.1234567890"),
    ] {
        assert!(local(date, time).is_none());
    }
}

#[test]
fn burst_clock_offsets_follow_jiff_through_repeat_and_gap() {
    let mut zone = LocalZone::default();
    for (year, month, day) in [(1965, 2, 28), (2026, 3, 29), (2026, 10, 25)] {
        for ms in [0, 1, 7, 128, 999] {
            let dt = DateTime::new(year, month, day, 2, 12, 30, ms * 1_000_000).unwrap();
            let expected = LOCAL
                .to_ambiguous_timestamp(dt)
                .later()
                .unwrap()
                .as_millisecond();
            let date = format!("\u{202f}{day}.{month}.{year}\u{00a0}");
            let time = format!(" 02:12:30,{ms:03}987654\u{2009}");
            assert_eq!(zone.local(&date, &time), Some(expected));
        }
    }
}

#[test]
fn drive_timestamp_sort_preserves_all_equal_and_missing_rows() {
    let mut rows = (0..4097)
        .map(|i| Row {
            data: Default::default(),
            source: i % 3,
            original: i,
            time: (i % 7 != 0).then_some((13 - (i * 11) % 13) as i64),
        })
        .collect::<Vec<_>>();
    let mut expected = rows
        .iter()
        .map(|r| (r.original, r.time))
        .collect::<Vec<_>>();
    expected.sort_by_key(|r| r.1.unwrap_or(i64::MAX));
    sort(&mut rows);
    assert_eq!(
        rows.iter()
            .map(|r| (r.original, r.time))
            .collect::<Vec<_>>(),
        expected
    );
}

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

fn datetime(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(ts) = s.parse::<jiff::Timestamp>() {
        return Some(ts.as_millisecond());
    }
    let (date, time) = s.split_once([' ', 'T'])?;
    local(date, time)
}
/// Dates used by the device exports and by the interval editor.
pub fn local_date(date: &str) -> Option<Date> {
    let date = date.trim();
    let european = date.contains('.');
    let mut d = date.split(if european { '.' } else { '-' });
    let (a, month, b) = (d.next()?, d.next()?, d.next()?);
    let (year, day) = if european { (b, a) } else { (a, b) };
    if d.next().is_some()
        || year.len() != 4
        || month.len() > 2
        || day.len() > 2
        || ![year, month, day]
            .iter()
            .all(|v| v.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Date::new(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?).ok()
}
pub(super) fn local(date: &str, time: &str) -> Option<i64> {
    let date = local_date(date)?;
    let mut t = time.trim().split(':');
    let h = t.next()?;
    let min = t.next()?;
    let sec = t.next().unwrap_or("00");
    if t.next().is_some() {
        return None;
    }
    let (sec, frac) = match sec.split_once(['.', ',']) {
        Some((_, "")) => return None,
        Some(pair) => pair,
        None => (sec, ""),
    };
    if h.len() > 2
        || min.len() != 2
        || sec.len() != 2
        || frac.len() > 9
        || ![h, min, sec, frac]
            .iter()
            .all(|v| v.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let mut ms = 0;
    for b in frac.bytes().take(3) {
        ms = ms * 10 + i32::from(b - b'0');
    }
    ms *= 10_i32.pow(3 - frac.len().min(3) as u32);
    let dt = DateTime::new(
        date.year(),
        date.month(),
        date.day(),
        h.parse().ok()?,
        min.parse().ok()?,
        sec.parse().ok()?,
        ms * 1_000_000,
    )
    .ok()?;
    LOCAL
        .to_ambiguous_timestamp(dt)
        .later()
        .ok()
        .map(|t| t.as_millisecond())
}
pub(super) fn utc(s: &str) -> Option<i64> {
    if let Some(n) = number(s) {
        let v = match n.abs() {
            a if a >= 1e17 => n / 1e6,
            a if a >= 1e14 => n / 1e3,
            a if a >= 1e11 => n,
            _ => n * 1e3,
        };
        return (v.abs() <= 9.22e18).then(|| v.round() as i64);
    }
    datetime(s)
}
pub(super) fn stamp(t: &mut Table, per_source: bool) {
    let locate = |columns: &[String]| ["Date", "Time", "UTC"].map(|s| find(columns, &[s]));
    let indices: Vec<_> = if per_source {
        t.schemas.iter().map(|s| locate(&s.columns)).collect()
    } else {
        vec![locate(&t.columns); t.schemas.len()]
    };
    t.rows.par_iter_mut().for_each(|r| {
        // SQC already supplied the original UTC instant including milliseconds.
        // Parsing its display clock again would merge both autumn 02:xx hours.
        if r.time.is_some() {
            return;
        }
        let [date, time, utc_col] = indices[r.source];
        r.time = local(r.get(date), r.get(time)).or_else(|| utc(r.get(utc_col)));
    });
}
type Span = (i64, i64);
pub(super) fn windows(windows: &[TimeWindow]) -> Result<Vec<Span>> {
    windows
        .iter()
        .map(|w| {
            let a = datetime(&w.start)
                .with_context(|| format!("Neplatný začiatok intervalu „{}“", w.start))?;
            let mut b = datetime(&w.end)
                .with_context(|| format!("Neplatný koniec intervalu „{}“", w.end))?;
            if !w
                .end
                .rsplit(['T', ' '])
                .next()
                .unwrap_or("")
                .contains(['.', ','])
            {
                b += 999
            }
            ensure!(b >= a, "Koniec intervalu musí byť po začiatku.");
            Ok((a, b))
        })
        .collect()
}
fn distance(samples: &[(i64, f64)], t: i64) -> f64 {
    if t <= samples[0].0 {
        return samples[0].1;
    }
    let last = samples[samples.len() - 1];
    if t >= last.0 {
        return last.1;
    }
    let i = samples.partition_point(|p| p.0 < t);
    let (a, x) = samples[i - 1];
    let (b, y) = samples[i];
    x + ((t as f64 - a as f64) / (b as f64 - a as f64)) * (y - x)
}
pub(super) fn cut(ds: &mut Dataset, c: &Config, windows: &[Span], out: &mut Summary) {
    if windows.is_empty() {
        return;
    }
    let before = ds.samples.len();
    let rows = &ds.table.rows;
    if c.zone_mode != "segments" {
        let mut gone: HashSet<_> = ds.samples.iter().map(|s| s.zone).collect();
        ds.samples.retain(|s| {
            !rows[s.index]
                .time
                .is_some_and(|t| windows.iter().any(|&(a, b)| a <= t && t <= b))
        });
        for s in &ds.samples {
            gone.remove(&s.zone);
        }
        out.excluded_zones = gone.len();
    } else {
        let mut tracks = vec![vec![]; ds.table.schemas.len()];
        for s in &ds.samples {
            let r = &rows[s.index];
            if let Some(t) = r.time {
                tracks[c.track_index(r.source)].push((t, s.distance));
            }
        }
        let mut blocked = HashSet::new();
        for v in tracks.iter_mut().filter(|v| !v.is_empty()) {
            v.sort_by_key(|p| p.0);
            for &(a, b) in windows {
                let (a, b) = (a.max(v[0].0), b.min(v[v.len() - 1].0));
                if a > b {
                    continue;
                }
                let (x, y) = (distance(v, a), distance(v, b));
                let mut low = x.min(y);
                let mut high = x.max(y);
                for &(_, d) in &v[v.partition_point(|p| p.0 < a)..v.partition_point(|p| p.0 <= b)] {
                    low = low.min(d);
                    high = high.max(d);
                }
                let zone = |x| route::id(x, c.zone_size_m);
                blocked.extend(ds.points.range(zone(low)..=zone(high)).map(|(z, _)| *z));
            }
        }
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

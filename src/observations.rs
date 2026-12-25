//! GPS observations before any radio rules, grouping, averaging or time cuts.
//! A map must still be usable when the only known columns are longitude and
//! latitude. Loading it never plans an export or writes to the input drive.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapInput {
    pub path: String,
    pub encoding: Encoding,
    pub names: Names,
    pub technology: Option<Technology>,
}

#[derive(Clone, Copy, Debug)]
pub struct Observation {
    pub row: usize,
    pub east: f64,
    pub north: f64,
    pub heading: Option<Heading>,
    pub latitude: f64,
    pub longitude: f64,
    pub time: Option<i64>,
    pub network: Option<(u16, u16)>,
    pub power: Option<f32>,
    pub sinr: Option<f32>,
    pub pci: Option<u16>,
    pub frequency: Option<f64>,
}

impl Observation {
    pub fn cell(&self, size_m: f64) -> (i64, i64) {
        Point(self.east, self.north).cell(size_m)
    }
    pub fn outline(&self, size_m: f64) -> [(f64, f64); 4] {
        overview::square_outline(self.cell(size_m), size_m)
    }
}

#[derive(Debug, Default)]
pub struct Observations {
    pub technology: &'static str,
    pub power_column: String,
    pub frequency_column: String,
    pub points: Vec<Observation>,
    pub skipped_gps: usize,
}

pub fn read_observations(input: &MapInput, stop: &Cancellation) -> Result<Observations> {
    stop.check()?;
    let schema = match input.technology {
        Some(tech) => preview_for(&input.path, input.encoding, tech)?,
        None => preview_as(&input.path, input.encoding)?,
    };
    let columns = &schema.columns;
    let inferred = match schema.technology.as_str() {
        "gsm" => Some(Technology::Gsm),
        "lte" => Some(Technology::Lte),
        "5g" => Some(Technology::Sa),
        _ => None,
    };
    let tech = input.technology.or(inferred);
    let suggested = suggest_coverage(columns, tech.unwrap_or_default());
    let index = |key| {
        let resolve = |name: &String| find(columns, &[name]);
        // A shared form can name a different power column in a second file.
        // Fall back to the source-local suggestion for optional radio fields.
        // Never silently substitute other coordinates for an explicit mapping.
        let explicit = input.names.get(key).map(resolve);
        if matches!(key, "latitude" | "longitude")
            && let Some(i) = explicit
        {
            return i;
        }
        explicit
            .filter(|&i| i != usize::MAX)
            .or_else(|| suggested.get(key).map(resolve))
            .unwrap_or(usize::MAX)
    };
    let [lat, lon, mcc, mnc, power, quality, pci, freq] = [
        "latitude",
        "longitude",
        "mcc",
        "mnc",
        "rsrp",
        "sinr",
        "pci",
        "frequency",
    ]
    .map(index);
    ensure!(
        lat != usize::MAX && lon != usize::MAX && lat != lon,
        "Chýbajú dva rôzne stĺpce GPS. Skontroluj šírku a dĺžku v Mapovaní."
    );
    let [date, time, utc] = ["Date", "Time", "UTC"].map(|s| find(columns, &[s]));
    let mut data = Observations {
        technology: match (input.technology, inferred) {
            (Some(t), _) => t.label(),
            (None, Some(Technology::Sa)) => "5G",
            (None, Some(t)) => t.label(),
            _ => "CSV",
        },
        frequency_column: columns.get(freq).cloned().unwrap_or_default(),
        power_column: columns.get(power).cloned().unwrap_or_default(),
        ..Default::default()
    };
    visit_rows(
        &input.path,
        input.encoding,
        tech.unwrap_or_default(),
        stop,
        |r| {
            let gps = number(r.get(lon))
                .zip(number(r.get(lat)))
                .filter(|&(x, y)| x.abs() <= 180. && y.abs() <= 90. && (x, y) != (0., 0.));
            let Some((longitude, latitude)) = gps else {
                data.skipped_gps += 1;
                return;
            };
            let Point(east, north) = projection::forward(Point(longitude, latitude));
            if !east.is_finite() || !north.is_finite() {
                data.skipped_gps += 1;
                return;
            }
            let integer = |i| r.get(i).trim().parse::<u16>().ok();
            let radio = |i| number(r.get(i)).map(|n| n as f32).filter(|n| n.is_finite());
            data.points.push(Observation {
                row: r.original,
                east,
                north,
                heading: None,
                latitude,
                longitude,
                time: r
                    .time
                    .or_else(|| timing::local(r.get(date), r.get(time)))
                    .or_else(|| timing::utc(r.get(utc))),
                network: integer(mcc).zip(integer(mnc)),
                power: radio(power),
                sinr: radio(quality),
                pci: integer(pci),
                frequency: number(r.get(freq)),
            });
        },
    )?;
    heading::orient(
        &mut data.points,
        |p| (Point(p.east, p.north), p.time),
        |p, direction| p.heading = direction,
        &[],
        stop,
    )?;
    Ok(data)
}

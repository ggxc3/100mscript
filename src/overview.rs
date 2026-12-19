//! Optional plot data collected from the actual export decisions, with one
//! marker per operator, technology and area. No raw CSV records are retained.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reading {
    Signal {
        rsrp: f64,
        sinr: Option<f64>,
        good: bool,
    },
    Coverage {
        power: f64,
        sinr: Option<f64>,
        outside: bool,
        inside: bool,
        /// Qualifying LTE anchor outside and inside. Only present for NSA.
        lte: Option<(bool, bool)>,
    },
    Generated,
    Frequencies {
        strongest: f64,
        channels: usize,
        matching: usize,
        matching_bw: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    /// Segment number and zero, or the two grid cell indices.
    pub cell: (i64, i64),
    /// S-JTSK / Krovak east-north, in metres.
    pub east: f64,
    pub north: f64,
    pub reading: Reading,
}

impl Marker {
    /// WGS84 latitude and longitude, rounded for the desktop inspector.
    pub fn coordinates(&self) -> (String, String) {
        let Point(lon, lat) = projection::inverse(Point(self.east, self.north));
        (projection::coordinate(lat), projection::coordinate(lon))
    }
}

#[derive(Debug)]
pub struct MapLayer {
    pub mcc: String,
    pub mnc: String,
    /// Absent in standard mode, where technology is not a grouping key.
    pub technology: Option<&'static str>,
    pub points: Vec<Marker>,
}

#[derive(Default)]
pub(super) struct Collector {
    layers: HashMap<(String, String, Option<&'static str>), Vec<Marker>>,
}
impl Collector {
    pub(super) fn record(
        &mut self,
        network: (&str, &str),
        technology: Option<&'static str>,
        Zone(a, b): Zone,
        Point(east, north): Point,
        reading: Reading,
    ) {
        let points = self
            .layers
            .entry((network.0.to_owned(), network.1.to_owned(), technology))
            .or_default();
        // Frequencies are emitted in zone order. Collapse channels only for
        // the map, keeping exact counts for the centre and the full band.
        if let Reading::Frequencies {
            strongest,
            matching,
            matching_bw,
            ..
        } = reading
            && let Some(last) = points.last_mut()
            && last.cell == (a, b)
            && let Reading::Frequencies {
                strongest: best,
                channels,
                matching: center,
                matching_bw: wide,
            } = &mut last.reading
        {
            *best = best.max(strongest);
            *channels += 1;
            *center += matching;
            *wide += matching_bw;
            return;
        }
        points.push(Marker {
            cell: (a, b),
            east,
            north,
            reading,
        });
    }

    pub(super) fn finish(self) -> Vec<MapLayer> {
        let mut result = self
            .layers
            .into_iter()
            .map(|((mcc, mnc, technology), mut points)| {
                // Generated cells are written after all measured entries in CSV.
                points.sort_unstable_by_key(|point| point.cell);
                MapLayer {
                    mcc,
                    mnc,
                    technology,
                    points,
                }
            })
            .collect::<Vec<_>>();
        result.sort_unstable_by(|a, b| {
            a.technology
                .cmp(&b.technology)
                .then_with(|| numeric(&a.mcc, &b.mcc))
                .then_with(|| numeric(&a.mnc, &b.mnc))
        });
        result
    }
}

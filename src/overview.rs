//! Optional plot data collected from the actual export decisions, with one
//! marker per operator, technology and area. No raw CSV records are retained.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(target_os = "wasi", derive(serde::Serialize))]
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
    /// A qualifying LTE cell carrying the NR indication in this network.
    Indication {
        outside: bool,
        inside: bool,
    },
    /// Numbers of distinct networks, with no synthetic power or radio identity.
    Combined {
        measured: usize,
        outside: usize,
        inside: usize,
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
    /// Local direction of travel, when the source track provides it.
    pub heading: Option<Heading>,
    pub reading: Reading,
    pub detail: MarkerDetail,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(target_os = "wasi", derive(serde::Serialize))]
pub struct MarkerDetail {
    /// Measured network selected for the single-row coverage export.
    pub best_network: Option<(u16, u16)>,
    /// Index in the technology's source list and original CSV row for the
    /// first sample of the winning group. Missing cells have no source.
    pub source: Option<(usize, usize)>,
    /// Distinct accepted observations inside and outside this site's radius.
    pub radius_counts: Option<(usize, usize)>,
    pub samples: usize,
    pub pci: Option<u16>,
    pub frequency_hz: Option<f64>,
    pub nr: Option<bool>,
    /// Definition centre in UTM 34N and population, also for generated rows.
    pub area: Option<((i32, i32), u32)>,
}

#[derive(Debug)]
#[cfg_attr(target_os = "wasi", derive(serde::Serialize))]
pub struct Channel {
    pub hz: f64,
    pub power: f64,
    pub matching: bool,
    pub matching_bw: bool,
    pub samples: usize,
}

impl Marker {
    /// Corners in the same coordinates as the map, independent of whether
    /// the export chose the cell centre or the first observation.
    pub fn outline(&self, size_m: f64) -> [(f64, f64); 4] {
        if let Some((center, _)) = self.detail.area {
            return coverage::grid::outline(center);
        }
        square_outline(self.cell, size_m)
    }

    /// WGS84 latitude and longitude, rounded for the desktop inspector.
    pub fn coordinates(&self) -> (String, String) {
        let Point(lon, lat) = projection::inverse(Point(self.east, self.north));
        (projection::coordinate(lat), projection::coordinate(lon))
    }
}

pub(super) fn square_outline(cell: (i64, i64), size_m: f64) -> [(f64, f64); 4] {
    let mut corners = [0.; 8];
    blood::square(cell.0, cell.1, size_m, &mut corners);
    std::array::from_fn(|i| (corners[2 * i], corners[2 * i + 1]))
}

#[derive(Debug, Default)]
pub struct MapLayer {
    pub mcc: String,
    pub mnc: String,
    /// Absent in standard mode, where technology is not a grouping key.
    pub technology: Option<&'static str>,
    pub points: Vec<Marker>,
    pub channels: BTreeMap<(i64, i64), Vec<Channel>>,
}
impl MapLayer {
    pub fn combined(&self) -> bool {
        self.points
            .first()
            .is_some_and(|p| matches!(p.reading, Reading::Combined { .. }))
    }
}

#[derive(Default)]
pub(super) struct Collector {
    layers: HashMap<(String, String, Option<&'static str>), MapLayer>,
}
impl Collector {
    pub(super) fn record(
        &mut self,
        network: (&str, &str),
        technology: Option<&'static str>,
        Zone(a, b): Zone,
        Point(east, north): Point,
        reading: Reading,
    ) -> &mut Marker {
        let points = &mut self
            .layers
            .entry((network.0.to_owned(), network.1.to_owned(), technology))
            .or_default()
            .points;
        points.push(Marker {
            cell: (a, b),
            east,
            north,
            reading,
            detail: MarkerDetail::default(),
            heading: None,
        });
        points.last_mut().unwrap()
    }

    pub(super) fn channel(
        &mut self,
        network: (&str, &str),
        technology: &'static str,
        Zone(a, b): Zone,
        Point(east, north): Point,
        heading: Option<Heading>,
        channel: Channel,
    ) {
        let layer = self
            .layers
            .entry((network.0.to_owned(), network.1.to_owned(), Some(technology)))
            .or_default();
        let points = &mut layer.points;
        // The channel writer traverses the zones in order.
        let mut state = blood::ChannelReading::default();
        let existing = points.last_mut().filter(|m| m.cell == (a, b));
        if let Some(marker) = existing.as_deref()
            && let Reading::Frequencies {
                strongest,
                channels,
                matching,
                matching_bw,
            } = marker.reading
        {
            state = blood::ChannelReading {
                power: strongest,
                count: channels as u64,
                center: matching as u64,
                bandwidth: matching_bw as u64,
                samples: marker.detail.samples as u64,
            };
        }
        let replace = blood::add_channel(
            &mut state,
            channel.power,
            channel.samples as u64,
            channel.matching.into(),
            channel.matching_bw.into(),
        ) != 0;
        layer.channels.entry((a, b)).or_default().push(channel);
        let reading = Reading::Frequencies {
            strongest: state.power,
            channels: state.count as usize,
            matching: state.center as usize,
            matching_bw: state.bandwidth as usize,
        };
        if let Some(marker) = existing
            && state.count > 1
        {
            if replace {
                marker.heading = heading;
            }
            marker.reading = reading;
            marker.detail.samples = state.samples as usize;
        } else {
            points.push(Marker {
                cell: (a, b),
                east,
                north,
                heading,
                reading,
                detail: MarkerDetail {
                    samples: state.samples as usize,
                    ..Default::default()
                },
            });
        }
    }

    pub(super) fn finish(self) -> Vec<MapLayer> {
        let mut result = self
            .layers
            .into_iter()
            .map(|((mcc, mnc, technology), mut layer)| {
                // Generated cells are written after all measured entries in CSV.
                layer.points.sort_unstable_by_key(|point| point.cell);
                MapLayer {
                    mcc,
                    mnc,
                    technology,
                    ..layer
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

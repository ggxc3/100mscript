//! Freemap V5 Slovakia. All scales, including hill shading, ship inside
//! the executable. Decode only tiles intersecting the current viewport.
use super::*;
use std::io::{Cursor, Read};

mod controls;
mod format;
mod relief;
mod style;
pub(super) use controls::credit;
use format::{ARCHIVES, KINDS, Kind, Kind::*, SIZE, TileId, UNITS};

const NATIONAL_SCALE: f64 = 0.0105;
const DATA: [&[u8]; ARCHIVES] = [
    include_bytes!("../../../assets/freemap/freemap-0.zip"),
    include_bytes!("../../../assets/freemap/freemap-1.zip"),
    include_bytes!("../../../assets/freemap/freemap-2.zip"),
    include_bytes!("../../../assets/freemap/freemap-3.zip"),
    include_bytes!("../../../assets/freemap/freemap-4.zip"),
    include_bytes!("../../../assets/freemap/freemap-5.zip"),
    include_bytes!("../../../assets/freemap/freemap-6.zip"),
    include_bytes!("../../../assets/freemap/freemap-7.zip"),
    include_bytes!("../../../assets/freemap/freemap-8.zip"),
];

struct Feature {
    kind: Kind,
    name: Box<str>,
    path: Box<[XY]>,
    extent: Extent,
}

fn read<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N]> {
    let mut chunk = [0; N];
    bytes.read_exact(&mut chunk)?;
    Ok(chunk)
}

// At most 16 bits of magnitude and a sign. Reject broken continuations
// rather than accidentally consuming the next record in the tile.
fn delta(bytes: &mut &[u8]) -> Result<i32> {
    let mut z = 0;
    for shift in [0, 7, 14] {
        let b = read::<1>(bytes)?[0];
        z |= i32::from(b & 127) << shift;
        if b & 128 == 0 {
            return Ok((z >> 1) ^ -(z & 1));
        }
    }
    bail!("Neplatná súradnica podkladu.")
}

fn decode((level, x, y): TileId, mut bytes: &[u8]) -> Result<Vec<Feature>> {
    let size = SIZE[level];
    let units = UNITS[level];
    let unit = size / units as f64;
    let mut features = Vec::new();
    while !bytes.is_empty() {
        let [kind, len, lo, hi] = read::<4>(&mut bytes)?;
        let count = u16::from_le_bytes([lo, hi]) as usize;
        let kind = *KINDS.get(kind as usize).context("Neznámy typ podkladu.")?;
        ensure!(
            count > 0 && bytes.len() >= len as usize + 2 + 2 * count,
            "Neplatná geometria podkladu."
        );
        let (label, rest) = bytes.split_at(len as usize);
        bytes = rest;
        let name = std::str::from_utf8(label)?.into();
        let mut extent = Extent::default();
        let mut path = Vec::with_capacity(count);
        let mut e = i32::from(u16::from_le_bytes(read(&mut bytes)?));
        let mut n = i32::from(u16::from_le_bytes(read(&mut bytes)?));
        for i in 0..count {
            if i > 0 {
                e += delta(&mut bytes)?;
                n += delta(&mut bytes)?;
            }
            ensure!(
                (0..=units).contains(&e) && (0..=units).contains(&n),
                "Bod mimo dlaždice."
            );
            let xy = (
                x as f64 * size + e as f64 * unit,
                y as f64 * size + n as f64 * unit,
            );
            path.push(xy);
            extent.add(xy);
        }
        features.push(Feature {
            kind,
            name,
            path: path.into(),
            extent,
        });
    }
    Ok(features)
}

/// Occupied screen cells let the label layout keep names off the survey,
/// without comparing every candidate label against every measurement.
pub(super) struct Symbols {
    frame: Frame,
    columns: usize,
    occupied: Vec<bool>,
}

impl Symbols {
    const STEP: f32 = 10.;

    pub fn new(frame: Frame) -> Self {
        let columns = (f32::from(frame.size.width) / Self::STEP) as usize + 1;
        let rows = (f32::from(frame.size.height) / Self::STEP) as usize + 1;
        Self {
            frame,
            columns,
            occupied: vec![false; columns * rows],
        }
    }

    fn cell(&self, at: Screen) -> (usize, usize) {
        let relative = at - self.frame.origin;
        (
            (f32::from(relative.x) / Self::STEP) as usize,
            (f32::from(relative.y) / Self::STEP) as usize,
        )
    }

    pub fn mark(&mut self, at: Screen) {
        if self.frame.contains(&at) {
            let (x, y) = self.cell(at);
            self.occupied[y * self.columns + x] = true;
        }
    }

    pub(super) fn intersects(&self, bounds: Frame) -> bool {
        let (left, top) = self.cell(bounds.origin);
        let (right, bottom) = self.cell(point(bounds.right(), bounds.bottom()));
        let rows = self.occupied.len() / self.columns;
        (top..=bottom.min(rows - 1)).any(|y| {
            let offset = y * self.columns;
            self.occupied[offset + left.min(self.columns)..offset + (right + 1).min(self.columns)]
                .contains(&true)
        })
    }
}

#[derive(Default)]
pub(super) struct Atlas {
    archives: [Option<zip::ZipArchive<Cursor<&'static [u8]>>>; ARCHIVES],
    relief: relief::Shading,
    tiles: HashMap<TileId, Vec<Feature>>,
    drawing: Option<style::Drawing>,
}

impl Atlas {
    fn read_tile(&mut self, key: TileId) -> Result<Vec<u8>> {
        let (z, x, y) = key;
        let idx = format::archive(key);
        let archive = &mut self.archives[idx];
        if archive.is_none() {
            *archive = Some(zip::ZipArchive::new(Cursor::new(DATA[idx]))?);
        }
        let mut f = archive.as_mut().unwrap().by_name(&format!("{z}/{x}/{y}"))?;
        let mut bytes = Vec::with_capacity(f.size() as usize);
        f.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn keys(area: Extent, level: usize, side: f64) -> impl Iterator<Item = TileId> {
        let country = Extent::SK.pad(50_000.);
        // Clip to Slovakia before iterating even at extreme zoom or far abroad.
        let idx = |v: f64| (v / side).floor() as i32;
        let xs = idx(area.min.0.max(country.min.0))..=idx(area.max.0.min(country.max.0));
        let ys = idx(area.min.1.max(country.min.1))..=idx(area.max.1.min(country.max.1));
        xs.flat_map(move |x| ys.clone().map(move |y| (level, x, y)))
    }

    fn visible(&mut self, view: View) -> Vec<TileId> {
        let area = view.extent();
        let levels: &[usize] = if view.scale < NATIONAL_SCALE {
            &[0]
        } else if view.scale < 0.065 {
            &[1]
        } else if view.scale < 0.22 {
            &[2]
        } else if view.scale < 0.32 {
            &[2, 3]
        } else {
            &[2, 3, 4]
        };
        let ids = levels
            .iter()
            .flat_map(|&z| Self::keys(area, z, SIZE[z]))
            .collect::<Vec<_>>();
        if self.tiles.len() > 48 {
            self.tiles.retain(|key, _| ids.contains(key));
        }
        for &key in &ids {
            if !self.tiles.contains_key(&key) {
                let features = self
                    .read_tile(key)
                    .and_then(|b| decode(key, &b))
                    .unwrap_or_default();
                self.tiles.insert(key, features);
            }
        }
        ids
    }

    pub fn paint(&mut self, view: View, p: Palette, window: &mut Window) {
        // A pressed button, selected point or a blinking cursor should not
        // rebuild thousands of street and building outlines.
        if self
            .drawing
            .as_ref()
            .is_none_or(|d| d.view != view || d.dark != p.dark)
        {
            self.prepare_relief(view, p.dark);
            let ids = self.visible(view);
            let features = ids.iter().flat_map(|key| self.tiles[key].iter());
            self.drawing = Some(style::Drawing::build(view, features, p));
        }
        if let Some(drawing) = &self.drawing {
            drawing.paint(&self.relief, p, window);
        }
    }

    pub fn paint_labels(
        &self,
        symbols: &Symbols,
        reserved: impl Iterator<Item = Frame>,
        p: Palette,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(drawing) = &self.drawing {
            drawing.paint_labels(symbols, reserved, p, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_archive_decodes_and_has_reference_streets_and_cities() {
        let mut seen = [false; format::OVERVIEW + 1];
        let mut cities = HashSet::new();
        let mut counts = [0; KINDS.len()];
        for (index, data) in DATA.into_iter().enumerate() {
            let mut archive = zip::ZipArchive::new(Cursor::new(data)).unwrap();
            for i in 0..archive.len() {
                let mut file = archive.by_index(i).unwrap();
                if file.name() == "ODbL.txt" {
                    let mut notice = String::new();
                    file.read_to_string(&mut notice).unwrap();
                    for credit in [
                        "Freemap Slovakia",
                        "OpenStreetMap contributors",
                        "ODbL 1.0",
                        "freemapV5-slovakia.osm.map",
                    ] {
                        assert!(notice.contains(credit));
                    }
                    continue;
                }
                let coords: Vec<_> = file
                    .name()
                    .split('/')
                    .map(|s| s.parse::<i32>().unwrap())
                    .collect();
                let level = coords[0] as usize;
                let key = (level, coords[1], coords[2]);
                assert_eq!(index, format::archive(key));
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes).unwrap();
                seen[level] = true;
                if level == format::OVERVIEW {
                    assert_eq!(bytes.len(), format::OVERVIEW_SIDE.pow(2));
                    assert!(
                        bytes
                            .iter()
                            .all(|&b| usize::from(b >> 6) < format::LAND.len())
                    );
                    continue;
                }
                if level >= SIZE.len() {
                    assert_eq!(bytes.len(), format::CELLS[level - SIZE.len()].pow(2));
                    assert!(bytes.iter().all(|&b| b <= 32));
                    continue;
                }
                for f in decode(key, &bytes).unwrap() {
                    counts[f.kind as usize] += 1;
                    if f.kind == City && level == 0 {
                        cities.insert(f.name);
                    }
                    if f.kind == Building {
                        assert!(level == 3 && f.path.len() >= 3);
                    }
                }
            }
        }
        assert!(seen.into_iter().all(|v| v));
        assert!(cities.contains("Bratislava") && cities.contains("Košice"));
        assert!(counts[Street as usize] > 10000);
        assert!(counts[Building as usize] > 1_000_000);
        for &kind in KINDS {
            assert!(counts[kind as usize] > 0, "missing {kind:?}");
        }
    }

    #[test]
    fn national_region_and_detail_load_locally_and_align_with_branisko() {
        let frame = Bounds::new(point(px(0.), px(0.)), size(px(830.), px(610.)));
        let mut atlas = Atlas::default();
        let mut view = Camera::default().view(frame);
        let overview = atlas.visible(view);
        assert!(overview.iter().all(|k| k.0 == 0));
        assert!(
            overview
                .iter()
                .flat_map(|k| &atlas.tiles[k])
                .any(|f| f.name.as_ref() == "Košice")
        );
        view.center = (-289769.90, -1206255.25);
        view.scale = 0.04;
        let region = atlas.visible(view);
        assert!(region.iter().all(|k| k.0 == 1));
        assert!(
            region
                .iter()
                .flat_map(|k| &atlas.tiles[k])
                .any(|f| f.kind == Motorway)
        );
        view.scale = 0.35;
        let detail = atlas.visible(view);
        let features = || detail.iter().flat_map(|k| &atlas.tiles[k]);
        for kind in [Wood, Contour100, Contour50, Contour10, Tunnel] {
            assert!(features().any(|f| f.kind == kind), "missing {kind:?}");
        }
        let around = Extent {
            min: view.center,
            max: view.center,
        }
        .pad(15.);
        assert!(features().filter(|f| f.kind == Tunnel).any(|f| {
            f.path
                .windows(2)
                .any(|w| segment(around, w[0], w[1]).is_some())
        }));
        view.center = (0., 0.);
        assert!(atlas.visible(view).is_empty());
    }

    #[test]
    fn street_detail_contains_buildings_addresses_and_transit_in_bratislava() {
        let center = engine::projection::forward(engine::projection::Point(17.103, 48.14));
        let frame = Bounds::new(point(px(0.), px(0.)), size(px(1024.), px(768.)));
        let view = View {
            frame,
            scale: 0.6,
            center: (center.0, center.1),
        };
        let mut atlas = Atlas::default();
        let keys = atlas.visible(view);
        for kind in [
            Building, Address, Street, Transit, Footway, Rail, Bike, Bridge, Lake,
        ] {
            assert!(
                keys.iter()
                    .flat_map(|k| &atlas.tiles[k])
                    .any(|f| f.kind == kind && f.extent.intersects(view.extent())),
                "missing {kind:?}"
            );
        }
    }

    #[test]
    fn labels_avoid_measurements_at_the_center_and_edges_of_a_panned_map() {
        let frame = Bounds::new(point(px(17.5), px(99.)), size(px(833.), px(632.)));
        let mut symbols = Symbols::new(frame);
        let label = |at| Bounds::new(at, size(px(4.), px(6.))).dilate(px(12.));
        for pt in [
            frame.origin,
            frame.center(),
            point(frame.right() - px(1.), frame.bottom() - px(1.)),
        ] {
            let b = label(pt);
            assert!(!symbols.intersects(b));
            symbols.mark(pt);
            assert!(symbols.intersects(b));
        }
        assert!(!symbols.intersects(label(frame.center() + point(px(60.), px(0.)))));
    }

    #[test]
    fn compact_offsets_reject_truncation_overflow_and_unknown_features() {
        let tile = (3, -102, -515);
        for data in [
            &[255, 0, 1, 0, 5, 0, 5, 0][..],
            &[20, 0, 2, 0, 0, 0, 0, 0, 1, 0],
            &[20, 0, 2, 0, 0, 0, 0, 0, 0x80, 0x80, 0x80, 0],
            &[20, 0, 2, 0, 0, 0, 0, 0, 0x80],
        ] {
            assert!(decode(tile, data).is_err());
        }
    }
}

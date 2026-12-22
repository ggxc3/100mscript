//! Offline vector tiles, built from the public Slovakia OSM extract.
//! The last zoom level adds local detail over the street map. Only visible
//! tiles are decoded. No survey coordinates leave the device.
use super::*;
use std::io::{Cursor, Read};

mod style;

const DATA: [&[u8]; 2] = [
    include_bytes!("../../../assets/slovensko.zip"),
    include_bytes!("../../../assets/slovensko-detail.zip"),
];
const SIZE: [f64; 4] = [524288., 65536., 8192., 2048.];
type TileId = (usize, i32, i32);

// Wire order in scripts/build_basemap.py. Drawing order is separate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Park,
    Lake,
    River,
    Border,
    Street,
    Local,
    Rail,
    Road,
    Main,
    Motorway,
    City,
    Town,
    Village,
    Suburb,
    Field,
    Meadow,
    Wood,
    Urban,
    Industry,
    Sport,
    Building,
    Stream,
    Service,
    Footway,
    Track,
    District,
    Landmark,
    Transit,
}
use Kind::*;
const KINDS: [Kind; 28] = [
    Park, Lake, River, Border, Street, Local, Rail, Road, Main, Motorway, City, Town, Village,
    Suburb, Field, Meadow, Wood, Urban, Industry, Sport, Building, Stream, Service, Footway, Track,
    District, Landmark, Transit,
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
    let units = (4. * size).min(32768.) as i32;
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
    archives: [Option<zip::ZipArchive<Cursor<&'static [u8]>>>; 2],
    tiles: HashMap<TileId, Vec<Feature>>,
    drawing: Option<style::Drawing>,
}

impl Atlas {
    fn open(&mut self, key: TileId) -> Result<Vec<Feature>> {
        let (z, x, y) = key;
        let idx = usize::from(z == 3);
        let archive = &mut self.archives[idx];
        if archive.is_none() {
            *archive = Some(zip::ZipArchive::new(Cursor::new(DATA[idx]))?);
        }
        let mut f = archive.as_mut().unwrap().by_name(&format!("{z}/{x}/{y}"))?;
        let mut bytes = vec![];
        f.read_to_end(&mut bytes)?;
        decode(key, &bytes)
    }

    fn visible(&mut self, view: View) -> Vec<TileId> {
        let area = view.extent();
        let country = Extent::SK.pad(25_000.);
        if !area.intersects(country) {
            return vec![];
        }
        let levels: &[usize] = if view.scale < 0.012 {
            &[0]
        } else if view.scale < 0.105 {
            &[1]
        } else if view.scale < 0.32 {
            &[2]
        } else {
            &[2, 3]
        };
        let mut ids = Vec::new();
        for &level in levels {
            let idx = |v: f64| (v / SIZE[level]).floor() as i32;
            for x in idx(area.min.0.max(country.min.0))..=idx(area.max.0.min(country.max.0)) {
                for y in idx(area.min.1.max(country.min.1))..=idx(area.max.1.min(country.max.1)) {
                    ids.push((level, x, y));
                }
            }
        }
        if self.tiles.len() > 48 {
            self.tiles.retain(|key, _| ids.contains(key));
        }
        for &key in &ids {
            if !self.tiles.contains_key(&key) {
                let features = self.open(key).unwrap_or_default();
                self.tiles.insert(key, features);
            }
        }
        ids
    }

    pub fn paint(
        &mut self,
        view: View,
        symbols: Option<&Symbols>,
        p: Palette,
        window: &mut Window,
        cx: &mut App,
    ) {
        // A pressed button, selected point or a blinking cursor should not
        // rebuild thousands of street and building outlines.
        if self
            .drawing
            .as_ref()
            .is_none_or(|d| d.view != view || d.dark != p.dark)
        {
            let ids = self.visible(view);
            let features = ids.iter().flat_map(|key| self.tiles[key].iter());
            self.drawing = Some(style::Drawing::build(view, features, p));
        }
        if let Some(drawing) = &self.drawing {
            drawing.paint(symbols, p, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_archive_decodes_and_has_reference_streets_and_cities() {
        let mut seen = [false; 4];
        let mut cities = HashSet::new();
        let mut counts = [0; KINDS.len()];
        for (index, data) in DATA.into_iter().enumerate() {
            let mut archive = zip::ZipArchive::new(Cursor::new(data)).unwrap();
            for i in 0..archive.len() {
                let mut file = archive.by_index(i).unwrap();
                if file.name() == "ODbL.txt" {
                    continue;
                }
                let coords: Vec<_> = file
                    .name()
                    .split('/')
                    .map(|s| s.parse::<i32>().unwrap())
                    .collect();
                let level = coords[0] as usize;
                assert_eq!(index, usize::from(level == 3));
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes).unwrap();
                for f in decode((level, coords[1], coords[2]), &bytes).unwrap() {
                    seen[level] = true;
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
        assert_eq!(seen, [true; 4]);
        assert!(cities.contains("Bratislava") && cities.contains("Košice"));
        assert!(counts[Street as usize] > 10000);
        assert!(counts[Building as usize] > 1_000_000);
        for kind in KINDS {
            assert!(counts[kind as usize] > 0, "missing {kind:?}");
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

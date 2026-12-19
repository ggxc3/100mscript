//! Offline reference database. The baked-in asset is separate from survey
//! data and is only opened by the desktop map. See scripts/build_basemap.py.
use super::*;
use std::io::{Cursor, Read};

const DATA: &[u8] = include_bytes!("../../../assets/slovensko.zip");
const SIZE: [f64; 3] = [524288., 65536., 8192.];
type TileId = (usize, i32, i32);

struct Feature {
    kind: u8,
    name: String,
    path: Vec<XY>,
    extent: Extent,
}

fn decode((level, x, y): TileId, mut bytes: &[u8]) -> Result<Vec<Feature>> {
    let size = SIZE[level];
    let mut features = Vec::new();
    while !bytes.is_empty() {
        let mut header = [0; 4];
        bytes.read_exact(&mut header)?;
        let [kind, len, lo, hi] = header;
        let count = u16::from_le_bytes([lo, hi]) as usize;
        ensure!(
            kind <= 13 && count > 0 && bytes.len() >= len as usize + 4 * count,
            "Neplatná geometria podkladu."
        );
        let (label, rest) = bytes.split_at(len as usize);
        let name = std::str::from_utf8(label)?.to_owned();
        let (packed, tail) = rest.split_at(count * 4);
        bytes = tail;
        let mut extent = Extent::default();
        let mut path = Vec::with_capacity(count);
        let (mut e, mut n) = (0u16, 0u16);
        for b in packed.as_chunks::<4>().0 {
            e = e.wrapping_add(u16::from_le_bytes([b[0], b[1]]));
            n = n.wrapping_add(u16::from_le_bytes([b[2], b[3]]));
            ensure!(e <= 32768 && n <= 32768, "Bod mimo dlaždice.");
            let xy = (
                (x as f64 + e as f64 / 32768.) * size,
                (y as f64 + n as f64 / 32768.) * size,
            );
            path.push(xy);
            extent.add(xy);
        }
        features.push(Feature {
            kind,
            name,
            path,
            extent,
        });
    }
    Ok(features)
}

#[derive(Default)]
pub(super) struct Atlas {
    archive: Option<zip::ZipArchive<Cursor<&'static [u8]>>>,
    tiles: HashMap<TileId, Vec<Feature>>,
}

impl Atlas {
    fn open(&mut self, key: TileId) -> Result<Vec<Feature>> {
        let (z, x, y) = key;
        if self.archive.is_none() {
            self.archive = Some(zip::ZipArchive::new(Cursor::new(DATA))?);
        }
        let mut f = self
            .archive
            .as_mut()
            .unwrap()
            .by_name(&format!("{z}/{x}/{y}"))?;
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
        let level = if view.scale < 0.012 {
            0
        } else if view.scale < 0.105 {
            1
        } else {
            2
        };
        let idx = |v: f64| (v / SIZE[level]).floor() as i32;
        let mut ids = Vec::new();
        if self.tiles.len() > 72 {
            self.tiles.clear();
        }
        for x in idx(area.min.0.max(country.min.0))..=idx(area.max.0.min(country.max.0)) {
            for y in idx(area.min.1.max(country.min.1))..=idx(area.max.1.min(country.max.1)) {
                let key = (level, x, y);
                if !self.tiles.contains_key(&key) {
                    let features = self.open(key).unwrap_or_default();
                    self.tiles.insert(key, features);
                }
                ids.push(key);
            }
        }
        ids
    }

    pub fn paint(
        &mut self,
        view: View,
        focus: Option<Screen>,
        p: Palette,
        window: &mut Window,
        cx: &mut App,
    ) {
        let tiles = self.visible(view);
        let clip = view.extent().pad(7. / view.scale);
        let mut strokes: [_; 10] = std::array::from_fn(|i| {
            let (width, _) = style(i, view.scale, p);
            if i < 2 {
                PathBuilder::fill()
            } else {
                PathBuilder::stroke(px(width))
            }
        });
        let mut used = [false; 10];
        let mut labels = vec![];
        for tile in &tiles {
            for feature in &self.tiles[tile] {
                if !clip.intersects(feature.extent) {
                    continue;
                }
                let kind = feature.kind as usize;
                if kind >= 10 {
                    if kind == 10
                        || kind == 11 && view.scale >= 0.003
                        || kind == 12 && view.scale >= 0.026
                        || kind == 13 && view.scale >= 0.08
                    {
                        labels.push((
                            kind - 10,
                            view.screen(feature.path[0]),
                            feature.name.as_str(),
                        ));
                    }
                    continue;
                }
                let path = &mut strokes[kind];
                if kind <= 1 {
                    used[kind] |= polygon(path, &feature.path, view);
                    continue;
                }
                let names = !feature.name.is_empty()
                    && (view.scale >= 0.32 || (kind >= 7 && view.scale >= 0.016));
                let mut best = None;
                let mut distance = f32::INFINITY;
                let mut last = None;
                for pair in feature.path.windows(2) {
                    let Some((a, b)) = segment(clip, pair[0], pair[1]) else {
                        continue;
                    };
                    let start = view.screen(a);
                    let end = view.screen(b);
                    if last != Some(start) {
                        path.move_to(start);
                    }
                    path.line_to(end);
                    used[kind] = true;
                    last = Some(end);
                    if names {
                        let mid = point((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);
                        let d = screen_distance(mid, view.frame.center());
                        if d < distance {
                            best = Some(mid);
                            distance = d;
                        }
                    }
                }
                if let Some(at) = best {
                    labels.push((
                        if kind == 2 { 10 } else { 13 - kind },
                        at,
                        feature.name.as_str(),
                    ));
                }
            }
        }
        for (i, path) in strokes.into_iter().enumerate() {
            if used[i]
                && let Ok(path) = path.build()
            {
                window.paint_path(path, style(i, view.scale, p).1);
            }
        }
        draw_labels(labels, view.frame, focus, p, window, cx);
    }
}

fn style(kind: usize, scale: f64, p: Palette) -> (f32, Hsla) {
    let ink = |day, night| Hsla::from(rgb(if p.dark { night } else { day }));
    let street = (scale as f32 * 2.4).clamp(0.9, 4.);
    match kind {
        0 => (0., ink(0xd6e8d7, 0x243f38)),
        1 => (0., ink(0xb2d9ed, 0x24465f)),
        2 => ((scale as f32 * 9.).clamp(1.3, 10.), ink(0x9acde5, 0x325974)),
        3 => (1.6, ink(0x98a9af, 0x677d88)),
        4 => (street, ink(0xd8dfe2, 0x384750)),
        5 => (street + 0.4, ink(0xc8d1d6, 0x415561)),
        6 => (1.4, ink(0xa6a1b0, 0x766f86)),
        7 => (street + 0.9, ink(0xc4cdd1, 0x536670)),
        8 => (street + 1.4, ink(0xe5cfaa, 0x796849)),
        _ => (street + 2.1, ink(0xe5b67e, 0x947248)),
    }
}

fn draw_labels(
    mut labels: Vec<(usize, Screen, &str)>,
    frame: Frame,
    focus: Option<Screen>,
    p: Palette,
    w: &mut Window,
    cx: &mut App,
) {
    labels.sort_by(|(a, x, _), (b, y, _)| {
        a.cmp(b).then_with(|| {
            screen_distance(*x, frame.center()).total_cmp(&screen_distance(*y, frame.center()))
        })
    });
    let mut taken: Vec<Frame> = focus
        .map(|at| {
            Bounds::new(
                point(at.x - px(12.), at.y - px(12.)),
                size(px(24.), px(24.)),
            )
        })
        .into_iter()
        .collect();
    let mut seen = HashSet::new();
    for (rank, at, name) in labels {
        if taken.len() >= 55 {
            break;
        }
        if name.is_empty() || seen.contains(name) || !frame.contains(&at) {
            continue;
        }
        let city = rank < 4;
        let mut style = w.text_style();
        style.color = p.subtle.opacity(if city { 0.95 } else { 0.86 });
        style.font_weight = if rank < 2 {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        };
        let run = style.to_run(name.len());
        let line = w.text_system().shape_line(
            name.to_owned().into(),
            px(match rank {
                0 => 14.,
                1 => 13.,
                2 | 3 => 12.,
                _ => 11.,
            }),
            &[run],
            None,
        );
        let x = at.x - line.width * 0.5;
        let mut positions = [if city { -9. } else { -16. }, 14., -33.].into_iter();
        let Some((y, bounds)) = positions.find_map(|dy| {
            let y = at.y + px(dy);
            let bounds = Bounds::new(
                point(x - px(5.), y - px(1.)),
                size(line.width + px(10.), px(19.)),
            );
            (bounds.left() >= frame.left() + px(6.)
                && bounds.right() <= frame.right() - px(6.)
                && bounds.top() >= frame.top() + px(10.)
                && bounds.bottom() <= frame.bottom() - px(28.)
                && !taken.iter().any(|b| b.intersects(&bounds)))
            .then_some((y, bounds))
        }) else {
            continue;
        };
        seen.insert(name);
        taken.push(bounds.dilate(px(if rank == 0 { 5. } else { 12. })));
        w.paint_quad(fill(bounds, p.panel.opacity(0.78)).corner_radii(px(4.)));
        let _ = line.paint(point(x, y), px(17.), gpui_kit::TextAlign::Left, None, w, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_archive_decodes_and_has_reference_streets_and_cities() {
        let mut archive = zip::ZipArchive::new(Cursor::new(DATA)).unwrap();
        let mut seen = [false; 3];
        let mut cities = HashSet::new();
        let mut streets = 0;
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
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            for f in decode((level, coords[1], coords[2]), &bytes).unwrap() {
                seen[level] = true;
                if f.kind == 10 && level == 0 {
                    cities.insert(f.name);
                }
                if f.kind == 4 && level == 2 {
                    streets += 1;
                }
            }
        }
        assert_eq!(seen, [true; 3]);
        assert!(cities.contains("Bratislava") && cities.contains("Košice"));
        assert!(streets > 10000);
    }
}

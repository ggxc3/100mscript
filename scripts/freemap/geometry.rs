//! Clip Mapsforge's overlapping block edges before projecting. Clip again
//! at metric tile edges so panning visits just the visible neighbourhood.
use super::format::{Kind, SIZE, UNITS};
use super::mapsforge::Rect;
use measurements::projection::{Point, forward};

pub fn segment(rect: Rect, a: Point, b: Point) -> Option<(Point, Point)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let mut lo: f64 = 0.;
    let mut hi: f64 = 1.;
    for (p, q) in [
        (-dx, a.0 - rect.west),
        (dx, rect.east - a.0),
        (-dy, a.1 - rect.south),
        (dy, rect.north - a.1),
    ] {
        if p < 0. {
            lo = lo.max(q / p);
        } else if p > 0. {
            hi = hi.min(q / p);
        } else if q < 0. {
            return None;
        }
        if hi <= lo {
            return None;
        }
    }
    Some((
        if lo == 0. { a } else { a.lerp(b, lo) },
        if hi == 1. { b } else { a.lerp(b, hi) },
    ))
}

impl Rect {
    pub fn around(path: &[Point]) -> Self {
        let Point(x, y) = path[0];
        let mut r = Self {
            west: x,
            south: y,
            east: x,
            north: y,
        };
        for &Point(x, y) in path {
            r.west = r.west.min(x);
            r.east = r.east.max(x);
            r.south = r.south.min(y);
            r.north = r.north.max(y);
        }
        r
    }
    pub fn contains(self, point: Point) -> bool {
        point.0 >= self.west
            && point.0 <= self.east
            && point.1 >= self.south
            && point.1 <= self.north
    }
    pub fn span(self) -> f64 {
        (self.east - self.west).max(self.north - self.south)
    }
    pub fn center(self) -> Point {
        Point((self.west + self.east) / 2., (self.north + self.south) / 2.)
    }
}

fn clip_ring(rect: Rect, path: &[Point]) -> Vec<Point> {
    let mut buf = path.to_vec();
    let mut out = Vec::new();
    for edge in 0..4 {
        if buf.is_empty() {
            break;
        }
        let side = |p: Point| match edge {
            0 => p.0 - rect.west,
            1 => rect.east - p.0,
            2 => p.1 - rect.south,
            _ => rect.north - p.1,
        };
        let mut a = buf[buf.len() - 1];
        for &b in &buf {
            let (da, db) = (side(a), side(b));
            if (da < 0.) != (db < 0.) {
                out.push(a.lerp(b, da / (da - db)));
            }
            if db >= 0. {
                out.push(b);
            }
            a = b;
        }
        std::mem::swap(&mut buf, &mut out);
        out.clear();
    }
    buf
}

pub fn clipped(rect: Rect, path: &[Point], area: bool, mut visit: impl FnMut(&[Point])) {
    if path.iter().all(|&p| rect.contains(p)) {
        visit(path);
        return;
    }
    if area {
        let polygon = clip_ring(rect, path);
        if polygon.len() >= 3 {
            visit(&polygon);
        }
    } else {
        let mut line = vec![];
        for ab in path.windows(2) {
            let Some((a, b)) = segment(rect, ab[0], ab[1]) else {
                continue;
            };
            if line.last() != Some(&a) {
                if line.len() >= 2 {
                    visit(&line);
                }
                line.clear();
                line.push(a);
            }
            line.push(b);
        }
        if line.len() >= 2 {
            visit(&line);
        }
    }
}

// Mapsforge sometimes stores the same ring with a different starting
// vertex. Normalize exterior/hole winding for GPUI's nonzero fill rule.
pub fn projected(path: &[Point], hole: bool, area: bool) -> Vec<Point> {
    let mut result: Vec<_> = path.iter().copied().map(forward).collect();
    if area {
        if result.first() != result.last() {
            result.push(result[0]);
        }
        let winding: f64 = result
            .windows(2)
            .map(|p| p[0].0 * p[1].1 - p[0].1 * p[1].0)
            .sum();
        if (winding < 0.) != hole {
            result.reverse();
        }
    }
    result
}

// Iterative Douglas–Peucker. Endpoints survive, including clipped junctions.
pub fn simplify(path: &[Point], tol: f64) -> Vec<Point> {
    if path.len() <= 2 || tol <= 0. {
        return path.to_vec();
    }
    let mut keep = vec![false; path.len()];
    let end = path.len() - 1;
    keep[0] = true;
    keep[end] = true;
    let mut stack = vec![(0, end)];
    while let Some((i, j)) = stack.pop() {
        let a = path[i];
        let (x, y) = (path[j].0 - a.0, path[j].1 - a.1);
        let len = (x * x + y * y).max(0.00001);
        let mut best = tol * tol;
        let mut index = i;
        for (k, &p) in path.iter().enumerate().take(j).skip(i + 1) {
            let (dx, dy) = (p.0 - a.0, p.1 - a.1);
            let t = ((dx * x + dy * y) / len).clamp(0., 1.);
            let d = (dx - t * x).powi(2) + (dy - t * y).powi(2);
            if d > best {
                best = d;
                index = k;
            }
        }
        if index != i {
            keep[index] = true;
            if index > i + 1 {
                stack.push((i, index));
            }
            if j > index + 1 {
                stack.push((index, j));
            }
        }
    }
    path.iter()
        .copied()
        .zip(keep)
        .filter_map(|(p, yes)| yes.then_some(p))
        .collect()
}

fn delta(value: i32, bytes: &mut Vec<u8>) {
    let mut v = ((value << 1) ^ (value >> 31)) as u32;
    while v >= 128 {
        bytes.push((v as u8) | 128);
        v >>= 7;
    }
    bytes.push(v as u8);
}

pub fn encode(
    kind: Kind,
    name: &str,
    tile: super::format::TileId,
    path: &[Point],
    area: bool,
    bytes: &mut Vec<u8>,
) {
    let (level, x, y) = tile;
    let units = UNITS[level];
    let quant = |v: f64, origin: i32| {
        (((v / SIZE[level] - f64::from(origin)) * f64::from(units)).round() as i32).clamp(0, units)
    };
    let start = bytes.len();
    let label = if name.len() <= 255 && name.chars().count() <= 62 {
        name
    } else {
        ""
    };
    bytes.extend_from_slice(&[kind as u8, label.len() as u8, 0, 0]);
    bytes.extend_from_slice(label.as_bytes());
    let mut count = 0usize;
    let mut prev = (0, 0);
    for (i, p) in path.iter().enumerate() {
        if area && i + 1 == path.len() && p == &path[0] {
            break;
        }
        let next = (quant(p.0, x), quant(p.1, y));
        if count == 0 {
            bytes.extend_from_slice(&(next.0 as u16).to_le_bytes());
            bytes.extend_from_slice(&(next.1 as u16).to_le_bytes());
        } else if next != prev {
            delta(next.0 - prev.0, bytes);
            delta(next.1 - prev.1, bytes);
        } else {
            continue;
        }
        count += 1;
        prev = next;
    }
    if count
        < if area {
            3
        } else if path.len() > 1 {
            2
        } else {
            1
        }
    {
        bytes.truncate(start);
    } else {
        let count = u16::try_from(count).expect("too many vertices in one tile feature");
        bytes[start + 2..start + 4].copy_from_slice(&count.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighbouring_tiles_agree_at_the_seam_and_keep_separate_visits() {
        let tile = Rect {
            west: -2.,
            east: 0.,
            south: -2.,
            north: 0.,
        };
        let next = Rect {
            west: 0.,
            east: 2.,
            ..tile
        };
        let path = [
            Point(-1., -1.5),
            Point(1., -1.5),
            Point(1., -0.5),
            Point(-1., -0.5),
        ];
        let collect = |b| {
            let mut pieces = vec![];
            clipped(b, &path, false, |p| pieces.push(p.to_vec()));
            pieces
        };
        let left = collect(tile);
        let right = collect(next);
        assert_eq!(left.len(), 2);
        assert_eq!(right.len(), 1);
        assert_eq!(left[0][1], right[0][0]);
        assert_eq!(left[1][0], *right[0].last().unwrap());
        assert_eq!(left[0][1], Point(0., -1.5));
        assert_eq!(left[1][0], Point(0., -0.5));
    }

    #[test]
    fn clip_ring_encloses_the_tile_and_holes_have_opposite_winding() {
        let tile = Rect {
            west: 17.,
            east: 17.01,
            south: 48.,
            north: 48.01,
        };
        let border = [
            Point(16., 47.),
            Point(16., 49.),
            Point(18., 49.),
            Point(18., 47.),
            Point(16., 47.),
        ];
        let ring = clip_ring(tile, &border);
        assert!(ring.len() >= 4 && ring.iter().all(|&p| tile.contains(p)));
        let outside = projected(&ring, false, true);
        let mut inside = projected(&ring, true, true);
        inside.reverse();
        assert_eq!(outside, inside);
        assert_eq!(outside.first(), outside.last());
    }
}

//! Display-only hillshade reconstructed from the elevation contours in the
//! Freemap V5 vector file. No external DEM or online shading tiles are used.
use super::format::{CELLS, RELIEF};
use measurements::projection::Point;
use rayon::prelude::*;
use std::collections::BTreeMap;

const N: usize = CELLS[2];
const PAD: usize = 64;
const WIDTH: usize = N + 2 * PAD;
const CELL: f64 = RELIEF as f64 / N as f64;
type Key = (i32, i32);
type Shading = [Vec<u8>; 3];

#[derive(Default)]
pub struct Terrain(BTreeMap<Key, Vec<u32>>);

impl Terrain {
    pub fn contour(&mut self, line: &[Point], height: i32) {
        if !(1..=3000).contains(&height) {
            return;
        }
        for ab in line.windows(2) {
            let count = (ab[0].distance(ab[1]) / (CELL * 0.5)).ceil() as usize;
            for k in 0..count {
                let p = ab[0].lerp(ab[1], (k as f64 + 0.5) / count as f64);
                let x = (p.0 / CELL).floor() as i32;
                let y = (p.1 / CELL).floor() as i32;
                let side = N as i32;
                let key = (x.div_euclid(side), y.div_euclid(side));
                let tile = self.0.entry(key).or_insert_with(|| vec![0; N * N]);
                let idx = y.rem_euclid(side) as usize * N + x.rem_euclid(side) as usize;
                // Pack the height sum and sample count together. At this
                // spacing even the steepest cells need very few samples.
                if tile[idx] & 255 < 255 {
                    tile[idx] += ((height as u32) << 8) + 1;
                }
            }
        }
    }

    fn shade(&self, (x, y): Key) -> Shading {
        let mut height = vec![0f32; WIDTH * WIDTH];
        // Neighbours share one lattice and an apron wider than the filter.
        // Keep north up in the final raster.
        for dy in -1..=1 {
            for dx in -1..=1 {
                let Some(tile) = self.0.get(&(x + dx, y + dy)) else {
                    continue;
                };
                let offset = |d: i32| PAD as i32 + d * N as i32;
                let bounds = |d| {
                    (-offset(d)).max(0) as usize..(WIDTH as i32 - offset(d)).min(N as i32) as usize
                };
                for j in bounds(dy) {
                    let row = WIDTH - 1 - (j as i32 + offset(dy)) as usize;
                    for i in bounds(dx) {
                        let entry = tile[j * N + i];
                        if entry != 0 {
                            height[row * WIDTH + (i as i32 + offset(dx)) as usize] =
                                (entry >> 8) as f32 / (entry & 255) as f32;
                        }
                    }
                }
            }
        }
        interpolate(&mut height, WIDTH);
        let mut tmp = vec![0.; height.len()];
        smooth(&mut height, &mut tmp, 1);
        smooth(&mut height, &mut tmp, 1);
        let nearby = slope(&height, 1);
        smooth(&mut height, &mut tmp, 5);
        let hills = slope(&height, 4);
        smooth(&mut height, &mut tmp, 13);
        let ridges = slope(&height, 12);
        CELLS.map(|size| {
            let stride = N / size;
            let mut out = Vec::with_capacity(size * size);
            for j in (0..N).step_by(stride) {
                for i in (0..N).step_by(stride) {
                    let mut sum = 0.;
                    for dy in 0..stride {
                        for dx in 0..stride {
                            let k = (j + dy) * N + i + dx;
                            sum += match stride {
                                1 => nearby[k] * 0.64 + hills[k] * 0.27 + ridges[k] * 0.09,
                                4 => nearby[k] * 0.26 + hills[k] * 0.54 + ridges[k] * 0.20,
                                _ => hills[k] * 0.38 + ridges[k] * 0.62,
                            };
                        }
                    }
                    // Low, neutral and high values represent shadow, level
                    // ground and light. Quantization keeps the atlas compact.
                    let strength = (sum * 23. / (stride * stride) as f32)
                        .round()
                        .clamp(-16., 16.) as i32;
                    out.push((16 + strength) as u8);
                }
            }
            out
        })
    }

    pub fn render(self) -> BTreeMap<Key, Shading> {
        self.0
            .par_iter()
            .map(|(&key, _)| (key, self.shade(key)))
            .collect()
    }
}

// Fill gaps between known contour samples from progressively coarser
// neighbouring heights. Never join a measured height to a zero outside
// the extract. Zero means "no samples nearby", not sea level.
fn interpolate(h: &mut [f32], w: usize) {
    if w <= WIDTH / 32 {
        return;
    }
    let n = w / 2;
    let mut coarse = vec![0.; n * n];
    for y in 0..n {
        for x in 0..n {
            let i = y * 2 * w + x * 2;
            let mut total = 0.;
            let mut count = 0.;
            for v in [h[i], h[i + 1], h[i + w], h[i + w + 1]] {
                if v > 0. {
                    total += v;
                    count += 1.;
                }
            }
            if count > 0. {
                coarse[y * n + x] = total / count;
            }
        }
    }
    interpolate(&mut coarse, n);
    let sibling = |k: usize| {
        if k.is_multiple_of(2) {
            (k / 2).saturating_sub(1)
        } else {
            (k / 2 + 1).min(n - 1)
        }
    };
    for y in 0..w {
        let y0 = y / 2 * n;
        let y1 = sibling(y) * n;
        for x in 0..w {
            if h[y * w + x] != 0. {
                continue;
            }
            let x0 = x / 2;
            let x1 = sibling(x);
            let mut total = 0.;
            let mut count = 0.;
            for (i, weight) in [(y0 + x0, 9.), (y0 + x1, 3.), (y1 + x0, 3.), (y1 + x1, 1.)] {
                if coarse[i] > 0. {
                    total += coarse[i] * weight;
                    count += weight;
                }
            }
            if count > 0. {
                h[y * w + x] = total / count;
            }
        }
    }
}

fn smooth(height: &mut [f32], tmp: &mut [f32], radius: usize) {
    let pass = |input: &[f32], out: &mut [f32]| {
        for y in 0..WIDTH {
            let row = &input[y * WIDTH..(y + 1) * WIDTH];
            let mut sum = 0.;
            let mut weight = 0i32;
            for (x, &v) in row.iter().enumerate() {
                if v > 0. {
                    sum += v;
                    weight += 1;
                }
                if x > radius * 2 {
                    let old = row[x - 2 * radius - 1];
                    if old > 0. {
                        sum -= old;
                        weight -= 1;
                    }
                }
                if x >= radius * 2 {
                    out[(x - radius) * WIDTH + y] =
                        if weight > 0 { sum / weight as f32 } else { 0. };
                }
            }
        }
    };
    pass(height, tmp);
    pass(tmp, height);
}

fn slope(height: &[f32], r: usize) -> Vec<f32> {
    let mut shade = Vec::with_capacity(N * N);
    let scale = 1. / (2. * CELL as f32 * r as f32);
    for j in PAD..N + PAD {
        for i in PAD..N + PAD {
            let k = j * WIDTH + i;
            let (n, s, w, e) = (
                height[k - r * WIDTH],
                height[k + r * WIDTH],
                height[k - r],
                height[k + r],
            );
            if n.min(s).min(w).min(e) == 0. {
                shade.push(0.);
                continue;
            }
            let (dx, dy) = ((e - w) * scale, (s - n) * scale);
            shade.push((dx + dy) * 0.70710677 / (1. + dx * dx + dy * dy).sqrt());
        }
    }
    shade
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_data_does_not_create_slopes_on_flat_ground() {
        let mut h = vec![0.; WIDTH * WIDTH];
        h[WIDTH * (WIDTH / 2) + WIDTH / 2] = 540.;
        interpolate(&mut h, WIDTH);
        assert_eq!(h[0], 0.);
        assert!(h.iter().any(|&v| v == 540.));
        assert!(slope(&h, 1).iter().all(|&v| v == 0.));
    }

    #[test]
    fn contours_on_either_side_of_a_tile_edge_illuminate_the_same_slope() {
        let mut terrain = Terrain::default();
        for x in -18..=18 {
            let at = (x as f64 + 0.5) * CELL;
            let y = -f64::from(RELIEF) / 2.;
            terrain.contour(&[Point(at, y - 1800.), Point(at, y + 1800.)], 600 + x * 10);
        }
        let left = terrain.shade((-1, -1));
        let right = terrain.shade((0, -1));
        for (z, n) in CELLS.into_iter().enumerate() {
            let a = left[z][n / 2 * n + n - 1];
            let b = right[z][n / 2 * n];
            assert!(
                a > 16 && b > 16,
                "expected lit western slope at level {z}: {a} {b}"
            );
            assert!(a.abs_diff(b) <= 1);
        }
    }
}

//! Precompute only the land cover for the country overview. This replaces
//! hundreds of thousands of polygon vertices per pan with a few small masks.
//! Roads, names, ski trails, measurements and other overlays stay independent.
use super::format::{Kind, LAND, OVERVIEW, OVERVIEW_SIDE, SIZE, TileId};
use measurements::projection::Point;
use std::collections::BTreeMap;
use tiny_skia::{FillRule, Mask, PathBuilder, Transform};

#[derive(Default)]
pub struct Overview(BTreeMap<(i32, i32), [PathBuilder; LAND.len()]>);

impl Overview {
    pub fn add(&mut self, kind: Kind, x: i32, y: i32, ring: &[Point]) {
        let scale = OVERVIEW_SIDE as f64 / SIZE[0];
        let pixel = |v: Point| {
            (
                ((v.0 - f64::from(x) * SIZE[0]) * scale) as f32,
                ((f64::from(y + 1) * SIZE[0] - v.1) * scale) as f32,
            )
        };
        let idx = LAND
            .iter()
            .position(|k| *k == kind)
            .expect("country land cover");
        let path = &mut self.0.entry((x, y)).or_default()[idx];
        let start = pixel(ring[0]);
        path.move_to(start.0, start.1);
        for &v in &ring[1..] {
            let at = pixel(v);
            path.line_to(at.0, at.1);
        }
        path.close();
    }

    pub fn render(self) -> impl Iterator<Item = (TileId, Vec<u8>)> {
        self.0.into_iter().map(|((x, y), paths)| {
            let mut cells = vec![0; OVERVIEW_SIDE.pow(2)];
            for (layer, builder) in paths.into_iter().enumerate() {
                let Some(path) = builder.finish() else {
                    continue;
                };
                let n = OVERVIEW_SIDE as u32;
                let mut mask = Mask::new(n, n).unwrap();
                mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
                for (value, &alpha) in cells.iter_mut().zip(mask.data()) {
                    if alpha >= 4 && (*value == 0 || alpha >= 128) {
                        *value = ((layer as u8) << 6) | (alpha >> 2);
                    }
                }
            }
            ((OVERVIEW, x, y), cells)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_preserves_holes_and_uses_north_up_at_negative_coordinates() {
        let mut map = Overview::default();
        let metre = SIZE[0] / OVERVIEW_SIDE as f64;
        let p = |x: f64, y: f64| Point(-SIZE[0] + x * metre, -y * metre);
        map.add(
            Kind::Wood,
            -1,
            -1,
            &[p(10., 10.), p(210., 10.), p(210., 210.), p(10., 210.)],
        );
        map.add(
            Kind::Wood,
            -1,
            -1,
            &[p(50., 50.), p(50., 120.), p(120., 120.), p(120., 50.)],
        );
        let (key, tile) = map.render().next().unwrap();
        assert_eq!(key, (OVERVIEW, -1, -1));
        assert_eq!(tile[20 * OVERVIEW_SIDE + 20], (1 << 6) | 63);
        assert_eq!(tile[75 * OVERVIEW_SIDE + 75], 0);
        assert_eq!(tile[(OVERVIEW_SIDE - 20) * OVERVIEW_SIDE + 20], 0);
    }
}

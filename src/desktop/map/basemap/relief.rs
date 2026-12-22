//! Only the hill shading and the national land-cover masks use textures.
//! They are cached independently of the survey points and path geometry.
use super::*;
use format::{CELLS, LAND, OVERVIEW, OVERVIEW_SIDE, RELIEF};
use gpui_kit::RenderImage;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Shading {
    // Reverse level order paints the overview below the shading.
    tiles: BTreeMap<TileId, Option<Arc<RenderImage>>>,
    dark: bool,
}

fn texture(level: usize, samples: &[u8], dark: bool) -> Option<Arc<RenderImage>> {
    let n = if level == OVERVIEW {
        OVERVIEW_SIDE
    } else {
        CELLS[level - SIZE.len()]
    };
    if samples.len() != n * n {
        return None;
    }
    // GPUI expects BGRA. Use the same colours as the detailed vector map.
    let mut pixels = Vec::with_capacity(n * n * 4);
    if level == OVERVIEW {
        let colors = LAND.map(|kind| style::land_color(kind, dark).to_le_bytes());
        for &value in samples {
            let &[b, g, r, _] = colors.get(usize::from(value >> 6))?;
            let alpha = value & 63;
            pixels.extend_from_slice(&[b, g, r, (alpha << 2) | (alpha >> 4)]);
        }
    } else {
        for &value in samples {
            pixels.extend_from_slice(&match value {
                0..16 => [55, 45, 28, (16 - value) * 6],
                16..=32 => [255, 255, 248, (value - 16) * 6],
                _ => return None,
            });
        }
    }
    let image = image::RgbaImage::from_raw(n as u32, n as u32, pixels)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(image)])))
}

impl Atlas {
    pub(super) fn prepare_relief(&mut self, view: View, dark: bool) {
        let resolution = if view.scale < 0.006 {
            0
        } else if view.scale < 0.026 {
            1
        } else {
            2
        };
        let mut keys = Self::keys(view.extent(), SIZE.len() + resolution, RELIEF.into())
            .collect::<HashSet<_>>();
        if view.scale < NATIONAL_SCALE {
            keys.extend(Self::keys(view.extent(), OVERVIEW, SIZE[0]));
        }
        let same_theme = self.relief.dark == dark;
        self.relief.dark = dark;
        self.relief
            .tiles
            .retain(|key, _| keys.contains(key) && (key.0 != OVERVIEW || same_theme));
        for key in keys {
            if !self.relief.tiles.contains_key(&key) {
                let image = self
                    .read_tile(key)
                    .ok()
                    .and_then(|b| texture(key.0, &b, dark));
                self.relief.tiles.insert(key, image);
            }
        }
    }
}

impl Shading {
    pub(super) fn paint(&self, view: View, w: &mut Window) {
        for (&(level, x, y), tile) in self.tiles.iter().rev() {
            let Some(image) = tile else { continue };
            let side = if level == OVERVIEW {
                SIZE[0]
            } else {
                RELIEF.into()
            };
            let at = view.screen((f64::from(x) * side, f64::from(y + 1) * side));
            let end = view.screen((f64::from(x + 1) * side, f64::from(y) * side));
            let bounds = Bounds::new(at, size(end.x - at.x, end.y - at.y));
            // An unavailable GPU texture must never hide the vector map.
            let _ = w.paint_image(
                view.frame,
                bounds,
                Default::default(),
                image.clone(),
                0,
                false,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relief_rejects_wrong_size_or_out_of_range_shading() {
        let mut bytes = vec![16; CELLS[0].pow(2)];
        assert!(texture(SIZE.len(), &bytes, false).is_some());
        assert!(texture(SIZE.len() + 1, &bytes, false).is_none());
        bytes[1] = 33;
        assert!(texture(SIZE.len(), &bytes, false).is_none());
    }
}

//! The camera, all hit tests and the Slovak grid stay in S-JTSK. Inverse
//! map the displayed pixels to XYZ instead of stretching north-up tile
//! corners to the viewport (which would miss both convergence and curvature).
use super::*;
use engine::projection::{Point as GeoPoint, inverse};
use image::RgbaImage;
use std::f64::consts::TAU;

const MIN_ZOOM: u8 = 5;
const MAX_ZOOM: u8 = 18;
const EARTH: f64 = 6_378_137. * TAU;
const MAX_TILES: usize = 64;
const MAX_PIXELS: f64 = 3_145_728.;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(super) struct Tile {
    pub z: u8,
    pub x: u32,
    pub y: u32,
    pub retina: bool,
}

impl Tile {
    pub fn path(self) -> String {
        let scale = if self.retina { "@2x" } else { "" };
        format!("{}/{}/{}{scale}", self.z, self.x, self.y)
    }
}

fn xyz(GeoPoint(lon, lat): GeoPoint, z: u8) -> Result<GeoPoint> {
    ensure!(
        lon.abs() < 180. && lat.abs() < 85.05112878,
        "Mimo rozsahu mapy"
    );
    let n = f64::from(1u32 << z);
    Ok(GeoPoint(
        (0.5 + lon / 360.) * n,
        (0.5 - lat.to_radians().tan().asinh() / TAU) * n,
    ))
}

// One horizontal run of pixels within one mesh cell and one source tile.
struct Run {
    offset: usize,
    len: usize,
    uv: GeoPoint,
    step: GeoPoint,
}

pub(super) struct Plan {
    width: usize,
    height: usize,
    runs: HashMap<Tile, Vec<Run>>,
}

impl Plan {
    pub fn new(target: Target, stop: &engine::Cancellation) -> Result<Self> {
        let view = target.view;
        let w = f64::from(f32::from(view.frame.size.width));
        let h = f64::from(f32::from(view.frame.size.height));
        ensure!(w >= 1. && h >= 1. && view.scale.is_finite() && view.scale > 0.);
        let density = if target.retina { 2_f64 } else { 1_f64 }
            .min((MAX_PIXELS / (w * h)).sqrt())
            .min(4096. / w.max(h));
        let width = (w * density).round().max(1.) as usize;
        let height = (h * density).round().max(1.) as usize;
        let GeoPoint(_, lat) = inverse(GeoPoint(view.center.0, view.center.1));
        let zoom = (view.scale * EARTH * lat.to_radians().cos() / 256.).log2();
        ensure!(zoom.is_finite() && zoom >= f64::from(MIN_ZOOM) - 1.);
        let max = (zoom.round() as u8).clamp(MIN_ZOOM, MAX_ZOOM);
        // Keep even very large displays within a finite request and RAM budget.
        // Decide on one zoom before making any network request.
        for z in (MIN_ZOOM..=max).rev() {
            let mut plan = Self {
                width,
                height,
                runs: HashMap::new(),
            };
            plan.project(view.extent(), z, density > 1.25, stop)?;
            if plan.runs.len() <= MAX_TILES {
                return Ok(plan);
            }
        }
        bail!("Príliš veľká oblasť")
    }

    fn project(
        &mut self,
        area: Extent,
        z: u8,
        retina: bool,
        stop: &engine::Cancellation,
    ) -> Result<()> {
        // A 32 px mesh avoids doing the full geodetic inverse for every pixel.
        // Scan actual sample locations so even the corners outside the rotated
        // footprint never cause adjacent tiles to be fetched.
        const STEP: usize = 32;
        let row = |j: usize| -> Result<Vec<GeoPoint>> {
            let north = area.max.1 - (area.max.1 - area.min.1) * j as f64 / self.height as f64;
            (0..=self.width.div_ceil(STEP))
                .map(|k| {
                    let x = (k * STEP).min(self.width);
                    let east =
                        area.min.0 + (area.max.0 - area.min.0) * x as f64 / self.width as f64;
                    xyz(inverse(GeoPoint(east, north)), z)
                })
                .collect()
        };
        let mut top = row(0)?;
        for y in (0..self.height).step_by(STEP) {
            ensure!(!stop.is_cancelled());
            let end = (y + STEP).min(self.height);
            let bottom = row(end)?;
            for j in y..end {
                let f = (j as f64 + 0.5 - y as f64) / (end - y) as f64;
                let at = |i: usize| top[i].lerp(bottom[i], f);
                let mut a = at(0);
                for (i, x) in (0..self.width).step_by(STEP).enumerate() {
                    let b = at(i + 1);
                    let n = STEP.min(self.width - x);
                    let step = GeoPoint((b.0 - a.0) / n as f64, (b.1 - a.1) / n as f64);
                    let mut k = 0;
                    while k < n {
                        let u = a.0 + (k as f64 + 0.5) * step.0;
                        let v = a.1 + (k as f64 + 0.5) * step.1;
                        let tile = Tile {
                            z,
                            x: u as u32,
                            y: v as u32,
                            retina,
                        };
                        let uv = GeoPoint(u.fract(), v.fract());
                        let start = k;
                        k += 1;
                        while k < n {
                            let d = (k - start) as f64;
                            if !(0.0..1.0).contains(&(uv.0 + step.0 * d))
                                || !(0.0..1.0).contains(&(uv.1 + step.1 * d))
                            {
                                break;
                            }
                            k += 1;
                        }
                        self.runs.entry(tile).or_default().push(Run {
                            offset: j * self.width + x + start,
                            len: k - start,
                            uv,
                            step,
                        });
                    }
                    a = b;
                }
            }
            top = bottom;
        }
        Ok(())
    }

    pub fn tiles(&self) -> impl Iterator<Item = Tile> + '_ {
        self.runs.keys().copied()
    }

    pub fn render(
        &self,
        images: &HashMap<Tile, Arc<RgbaImage>>,
        stop: &engine::Cancellation,
    ) -> Result<RgbaImage> {
        let mut out = RgbaImage::new(self.width as u32, self.height as u32);
        for (tile, runs) in &self.runs {
            let image = images.get(tile).context("Chýbajúca dlaždica")?;
            for run in runs {
                ensure!(!stop.is_cancelled());
                let mut uv = run.uv;
                let buffer: &mut [u8] = out.as_mut();
                let pixels = &mut buffer[4 * run.offset..4 * (run.offset + run.len)];
                for dest in pixels.as_chunks_mut::<4>().0 {
                    let image::Rgba([r, g, b, a]) = image::imageops::sample_bilinear(
                        image.as_ref(),
                        uv.0.clamp(0., 1.) as f32,
                        uv.1.clamp(0., 1.) as f32,
                    )
                    .context("Prázdna dlaždica")?;
                    // GPUI's RenderImage stores BGRA, not RGBA.
                    dest.copy_from_slice(&[b, g, r, a]);
                    uv.0 += run.step.0;
                    uv.1 += run.step.1;
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::projection::forward;

    fn target(center: GeoPoint, scale: f64, retina: bool) -> Target {
        let GeoPoint(x, y) = forward(center);
        Target {
            view: View {
                center: (x, y),
                frame: Bounds::new(point(px(21.3), px(7.5)), size(px(795.), px(507.))),
                scale,
            },
            retina,
        }
    }

    #[test]
    fn portals_match_independent_web_mercator_coordinates() {
        // WGS84 → EPSG:3857 reference from PROJ, expressed in zoom-18 XYZ units.
        for (gps, expected) in [
            (
                GeoPoint(20.8429934, 49.0102702),
                GeoPoint(146249.40461624888, 90014.64630257103),
            ),
            (
                GeoPoint(20.9058052, 48.996332),
                GeoPoint(146295.1427731911, 90030.1177158124),
            ),
            (
                GeoPoint(17.0743263, 48.1636528),
                GeoPoint(143505.14498218667, 90946.65578286356),
            ),
        ] {
            let item = target(gps, 20., false);
            let plan = Plan::new(item, &Default::default()).unwrap();
            let tile = Tile {
                z: 18,
                x: expected.0 as u32,
                y: expected.1 as u32,
                retina: false,
            };
            let middle = (plan.height / 2) * plan.width + plan.width / 2;
            let run = plan.runs[&tile]
                .iter()
                .find(|r| (r.offset..r.offset + r.len).contains(&middle))
                .unwrap();
            let d = (middle - run.offset) as f64;
            let actual = GeoPoint(
                tile.x as f64 + run.uv.0 + run.step.0 * d,
                tile.y as f64 + run.uv.1 + run.step.1 * d,
            );
            assert!(
                actual.distance(expected) * 256. < 0.001,
                "{actual:?} vs {expected:?}"
            );
        }
    }

    #[test]
    fn mesh_covers_every_pixel_once_and_follows_metric_camera_at_all_scales() {
        for scale in [0.0016, 0.01, 0.8, 2.45, 490.] {
            let item = target(GeoPoint(19.3, 48.7), scale, scale > 0.5);
            let plan = Plan::new(item, &Default::default()).unwrap();
            assert!((1..=MAX_TILES).contains(&plan.runs.len()));
            let mut covered = vec![false; plan.width * plan.height];
            let extent = item.view.extent();
            for (tile, runs) in &plan.runs {
                assert!((5..=18).contains(&tile.z));
                assert_eq!(tile.retina, item.retina);
                for run in runs {
                    assert!(run.len != 0);
                    for flag in &mut covered[run.offset..run.offset + run.len] {
                        assert!(!std::mem::replace(flag, true));
                    }
                    if run.offset % 113 > 1 {
                        continue;
                    }
                    let (x, y) = (run.offset % plan.width, run.offset / plan.width);
                    let actual = GeoPoint(tile.x as f64 + run.uv.0, tile.y as f64 + run.uv.1);
                    let gps = inverse(GeoPoint(
                        extent.min.0
                            + (x as f64 + 0.5) * (extent.max.0 - extent.min.0) / plan.width as f64,
                        extent.max.1
                            - (y as f64 + 0.5) * (extent.max.1 - extent.min.1) / plan.height as f64,
                    ));
                    let error = actual.distance(xyz(gps, tile.z).unwrap()) * 256.;
                    assert!(
                        error < 0.1,
                        "scale {scale} at {x},{y} differed by {error} pixels"
                    );
                }
            }
            assert!(covered.iter().all(|v| *v));
        }
    }

    #[test]
    fn invalid_or_cancelled_views_do_not_make_tile_requests() {
        let mut item = target(GeoPoint(17.1, 48.14), 0.01, false);
        let stop = engine::Cancellation::default();
        stop.cancel();
        assert!(Plan::new(item, &stop).is_err());
        item.view.scale = 0.;
        assert!(Plan::new(item, &Default::default()).is_err());
        assert_eq!(
            Tile {
                z: 14,
                x: 9142,
                y: 5626,
                retina: true
            }
            .path(),
            "14/9142/5626@2x"
        );
        assert_eq!(
            Tile {
                z: 14,
                x: 9142,
                y: 5626,
                retina: false
            }
            .path(),
            "14/9142/5626"
        );
    }
}

use super::*;

pub(super) type XY = (f64, f64);
const PAD: f64 = 27.;

#[derive(Clone, Copy, Debug)]
pub(super) struct Extent {
    pub min: XY,
    pub max: XY,
}
impl Default for Extent {
    fn default() -> Self {
        Self {
            min: (f64::INFINITY, f64::INFINITY),
            max: (f64::NEG_INFINITY, f64::NEG_INFINITY),
        }
    }
}

impl Extent {
    pub const SK: Self = Self {
        min: (-605_000., -1_353_000.),
        max: (-145_000., -1_132_000.),
    };
    pub fn add(&mut self, (x, y): XY) {
        self.min.0 = self.min.0.min(x);
        self.min.1 = self.min.1.min(y);
        self.max.0 = self.max.0.max(x);
        self.max.1 = self.max.1.max(y);
    }
    pub fn include(&mut self, b: Self) {
        if b.valid() {
            self.add(b.min);
            self.add(b.max);
        }
    }
    pub fn valid(self) -> bool {
        self.min.0 <= self.max.0 && self.min.1 <= self.max.1
    }
    pub fn intersects(self, b: Self) -> bool {
        self.min.0 <= b.max.0
            && self.max.0 >= b.min.0
            && self.min.1 <= b.max.1
            && self.max.1 >= b.min.1
    }
    pub fn mid(self) -> XY {
        (
            (self.min.0 + self.max.0) * 0.5,
            (self.min.1 + self.max.1) * 0.5,
        )
    }
    pub fn span(self) -> f64 {
        (self.max.0 - self.min.0).max(self.max.1 - self.min.1)
    }
    pub fn pad(self, amount: f64) -> Self {
        Self {
            min: (self.min.0 - amount, self.min.1 - amount),
            max: (self.max.0 + amount, self.max.1 + amount),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Camera {
    bounds: Extent,
    pub center: XY,
    pub zoom: f64,
    pub moved: bool,
}
impl Default for Camera {
    fn default() -> Self {
        Self::fit(Extent::SK)
    }
}
impl Camera {
    pub fn fit(bounds: Extent) -> Self {
        let bounds = if bounds.valid() { bounds } else { Extent::SK };
        Self {
            center: bounds.mid(),
            bounds,
            zoom: 1.,
            moved: false,
        }
    }
    pub fn view(self, frame: Frame) -> View {
        let axis = |width: Pixels, length: f64| {
            (f64::from(f32::from(width)) - 2. * PAD).max(1.) / length.max(6.)
        };
        let sx = axis(frame.size.width, self.bounds.max.0 - self.bounds.min.0);
        let sy = axis(frame.size.height, self.bounds.max.1 - self.bounds.min.1);
        View {
            frame,
            center: self.center,
            scale: sx.min(sy) * self.zoom,
        }
    }
    fn min_zoom(self, frame: Frame) -> f64 {
        // A fitted short drive can still zoom out to the national view.
        // Inputs covering an even larger area must always remain reachable.
        let country = Self::default().view(frame).scale;
        (country * self.zoom / self.view(frame).scale).min(1.)
    }

    pub fn can_zoom_out(self, frame: Frame) -> bool {
        self.zoom > self.min_zoom(frame) * (1. + 1e-10)
    }

    pub fn zoom_at(&mut self, factor: f64, anchor: Screen, frame: Frame) {
        let old = self.view(frame);
        let target = old.world(anchor);
        // Keep the point under the cursor fixed, including for trackpad gestures.
        let max_zoom = (self.zoom * 500. / old.scale).max(1.);
        self.zoom = (self.zoom * factor).clamp(self.min_zoom(frame), max_zoom);
        let next = self.view(frame).world(anchor);
        self.center.0 += target.0 - next.0;
        self.center.1 += target.1 - next.1;
        self.moved = true;
    }
    pub fn pan(&mut self, drag: Drag, now: Screen, frame: Frame) {
        let s = self.view(frame).scale;
        self.center.0 = drag.center.0 - f64::from(f32::from(now.x - drag.start.x)) / s;
        self.center.1 = drag.center.1 + f64::from(f32::from(now.y - drag.start.y)) / s;
        self.moved = true;
    }
}

#[derive(Clone, Copy)]
pub(super) struct Drag {
    pub start: Screen,
    pub center: XY,
    pub moved: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct View {
    pub frame: Frame,
    pub center: XY,
    pub scale: f64,
}

impl View {
    pub fn screen(self, (east, north): XY) -> Screen {
        let origin = self.frame.center();
        point(
            origin.x + px(((east - self.center.0) * self.scale) as f32),
            origin.y - px(((north - self.center.1) * self.scale) as f32),
        )
    }
    pub fn world(self, p: Screen) -> XY {
        let origin = self.frame.center();
        (
            self.center.0 + f64::from(f32::from(p.x - origin.x)) / self.scale,
            self.center.1 - f64::from(f32::from(p.y - origin.y)) / self.scale,
        )
    }
    pub fn extent(self) -> Extent {
        Extent {
            min: self.world(self.frame.bottom_left()),
            max: self.world(self.frame.top_right()),
        }
    }
}

/// Convex projected cells. The centre of the first measurement need not
/// coincide with the geometric centre of the square.
pub(super) fn contains(p: XY, corners: &[XY; 4]) -> bool {
    let cross = |a: XY, b: XY| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    (0..4).all(|i| cross(corners[i], corners[(i + 1) % 4]) >= 0.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_is_fixed_across_wheel_zoom_and_translation() {
        let frame = Bounds::new(point(px(20.), px(10.)), size(px(620.), px(410.)));
        let mut c = Camera::default();
        let pointer = point(px(95.), px(257.));
        let before = c.view(frame).world(pointer);
        c.zoom_at(8., pointer, frame);
        assert_eq!(c.view(frame).screen(before), pointer);
        let end = point(px(300.), px(140.));
        c.pan(
            Drag {
                start: pointer,
                center: c.center,
                moved: true,
            },
            end,
            frame,
        );
        assert_eq!(c.view(frame).screen(before), end);
        assert!(c.view(frame).extent().intersects(Extent::SK));
    }
}

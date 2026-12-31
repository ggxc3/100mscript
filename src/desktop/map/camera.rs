use super::*;

pub(super) type XY = (f64, f64);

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

impl From<blood::MapBox> for Extent {
    fn from(a: blood::MapBox) -> Self {
        Self {
            min: (a.x0, a.y0),
            max: (a.x1, a.y1),
        }
    }
}

impl Extent {
    pub fn metric(self) -> blood::MapBox {
        blood::MapBox {
            x0: self.min.0,
            y0: self.min.1,
            x1: self.max.0,
            y1: self.max.1,
        }
    }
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
        let scale = blood::map_scale(
            &self.bounds.metric(),
            f32::from(frame.size.width).into(),
            f32::from(frame.size.height).into(),
            self.zoom,
        );
        View {
            frame,
            center: self.center,
            scale,
        }
    }
    pub fn can_zoom_out(self, frame: Frame) -> bool {
        blood::map_can_zoom(
            &self.bounds.metric(),
            &Extent::SK.metric(),
            f32::from(frame.size.width).into(),
            f32::from(frame.size.height).into(),
            self.zoom,
        ) != 0
    }

    pub fn zoom_at(&mut self, factor: f64, anchor: Screen, frame: Frame) {
        let delta = anchor - frame.center();
        blood::map_zoom(
            &self.bounds.metric(),
            &Extent::SK.metric(),
            f32::from(frame.size.width).into(),
            f32::from(frame.size.height).into(),
            f32::from(delta.x).into(),
            f32::from(delta.y).into(),
            factor,
            &mut self.center.0,
            &mut self.center.1,
            &mut self.zoom,
        );
        self.moved = true;
    }
    pub fn pan(&mut self, drag: Drag, now: Screen, frame: Frame) {
        let delta = now - drag.start;
        self.center = drag.center;
        blood::map_pan(
            self.view(frame).scale,
            f32::from(delta.x).into(),
            f32::from(delta.y).into(),
            &mut self.center.0,
            &mut self.center.1,
        );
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
    pub fn viewport(self) -> blood::MapView {
        let origin = self.frame.center();
        blood::MapView {
            x: self.center.0,
            y: self.center.1,
            scale: self.scale,
            ox: origin.x.into(),
            oy: origin.y.into(),
            left: self.frame.left().into(),
            top: self.frame.top().into(),
            right: self.frame.right().into(),
            bottom: self.frame.bottom().into(),
        }
    }
    pub fn screen(self, (east, north): XY) -> Screen {
        let (mut x, mut y) = (0., 0.);
        blood::map_screen(&self.viewport(), east, north, &mut x, &mut y);
        point(px(x), px(y))
    }
    pub fn world(self, p: Screen) -> XY {
        let (mut x, mut y) = (0., 0.);
        blood::map_world(&self.viewport(), p.x.into(), p.y.into(), &mut x, &mut y);
        (x, y)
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
    blood::map_contains(p.0, p.1, &corners.map(|(x, y)| blood::MapXY { x, y })) != 0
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

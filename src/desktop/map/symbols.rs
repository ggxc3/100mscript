//! Display settings only. A symbol never changes a zone's metric outline,
//! the search radius of a station, or the measurements used in a calculation.
use super::*;

// Keep the first +/- step relative to the actual automatic style at the
// current zoom, including the smaller raw markers over a result layer.
pub(super) fn raw_radius(over_results: bool) -> f32 {
    if over_results { 3. } else { 4. }
}

impl Plot {
    pub(super) fn marker_radius(&self, scale: f64) -> f32 {
        (scale * self.size_m * 0.32).clamp(2.2, 6.) as f32
    }

    pub(super) fn fill_percent(&self, scale: f64, alone: bool, active: bool) -> u8 {
        let span = scale * self.size_m;
        // Let buildings show through at street scale. A town overview
        // needs stronger colours so small neighbouring cells stay distinct.
        if self.task == Mode::Area && alone && span < 135. {
            if span >= 32. {
                if active { 34 } else { 21 }
            } else if active {
                94
            } else {
                74
            }
        } else if active {
            22
        } else {
            13
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Shape {
    #[default]
    Auto,
    Circle,
    Ellipse,
    Square,
    Diamond,
    Triangle,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Orientation {
    #[default]
    Fixed,
    Along,
    Across,
}

#[derive(Clone, Copy)]
pub(super) struct Symbol {
    pub shape: Shape,
    // None keeps the original zoom-dependent size of a result.
    pub width: Option<u8>,
    pub height: u8,
    pub border: u8,
    pub orientation: Orientation,
}

impl Default for Symbol {
    fn default() -> Self {
        Self {
            shape: Shape::Auto,
            width: None,
            height: 7,
            border: 1,
            orientation: Orientation::Fixed,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Key {
    Result(Outcome),
    Raw,
    Strong,
    Medium,
    Weak,
    VeryWeak,
    Unknown,
    Reference,
    Tunnels,
    Grid,
}

impl Key {
    pub fn power(dbm: Option<f32>) -> Self {
        match dbm {
            Some(n) if n >= -90. => Self::Strong,
            Some(n) if n >= -105. => Self::Medium,
            Some(n) if n >= -120. => Self::Weak,
            Some(_) => Self::VeryWeak,
            None => Self::Unknown,
        }
    }

    pub fn default_ink(self, p: Palette) -> Hsla {
        let (light, dark) = match self {
            Self::Result(outcome) => return outcome.color(p),
            Self::Raw => return Outcome::Measured.color(p),
            Self::Strong => (0x08538b, 0x71ddff),
            Self::Medium => (0x1e90bb, 0x489fd4),
            Self::Weak => (0x8c61b2, 0xbc93eb),
            Self::VeryWeak => (0xb45b12, 0xffb565),
            Self::Unknown => return p.subtle,
            Self::Reference => return p.ink,
            Self::Tunnels => (0x513690, 0xc3b2ff),
            Self::Grid => return p.line,
        };
        rgb(if p.dark { dark } else { light }).into()
    }
    pub(super) fn index(self) -> usize {
        match self {
            Self::Result(outcome) => outcome as usize,
            Self::Raw => 5,
            Self::Strong => 6,
            Self::Medium => 7,
            Self::Weak => 8,
            Self::VeryWeak => 9,
            Self::Unknown => 10,
            Self::Reference => 11,
            Self::Tunnels => 12,
            Self::Grid => 13,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Style {
    pub results: Symbol,
    pub raw: Symbol,
    pub highlight: bool,
    pub marks: bool,
    pub line: u8,
    pub opacity: Option<u8>,
    colors: [Option<u32>; 14],
}

impl Default for Style {
    fn default() -> Self {
        Self {
            results: Default::default(),
            raw: Default::default(),
            highlight: true,
            marks: true,
            line: 1,
            opacity: None,
            colors: [None; 14],
        }
    }
}

impl Style {
    pub fn result_stamp(self, plot: &Plot, radius: f32) -> Stamp {
        let mut symbol = self.results;
        // A shared session style must not turn a fixed station's default
        // circle into a directional symbol when changing tasks.
        if plot.task == Mode::Points {
            symbol.orientation = Orientation::Fixed;
        }
        symbol.stamp(radius, plot.segmented || plot.task == Mode::Points)
    }

    pub fn set(&mut self, key: Key, color: Option<u32>) {
        self.colors[key.index()] = color;
    }
    pub fn ink(&self, key: Key, p: Palette) -> Hsla {
        self.colors[key.index()].map_or_else(|| key.default_ink(p), |hex| rgb(hex).into())
    }
    pub fn power(&self, power: Option<f32>, p: Palette) -> Hsla {
        self.ink(Key::power(power), p)
    }
    pub fn outcome(&self, outcome: Outcome, p: Palette) -> Hsla {
        self.ink(Key::Result(outcome), p)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Stamp {
    pub shape: Shape,
    rx: f32,
    ry: f32,
    border: f32,
    orientation: Orientation,
    // Image of the local x axis in screen coordinates.
    axis: (f32, f32),
}

impl Symbol {
    pub fn unchanged(self) -> bool {
        self.shape == Shape::Auto
            && self.width.is_none()
            && self.border == 1
            && self.orientation == Orientation::Fixed
    }
    pub fn stamp(self, auto_radius: f32, round: bool) -> Stamp {
        let shape = match self.shape {
            Shape::Auto if self.orientation != Orientation::Fixed => Shape::Ellipse,
            Shape::Auto if round => Shape::Circle,
            Shape::Auto => Shape::Auto,
            s => s,
        };
        let rx = self.width.map_or(
            if self.shape == Shape::Ellipse {
                6.
            } else {
                auto_radius
            },
            |v| f32::from(v) * 0.5,
        );
        let ry = match self.shape {
            Shape::Ellipse => f32::from(self.height) * 0.5,
            Shape::Auto if self.orientation != Orientation::Fixed => (rx * 0.55).max(1.5),
            _ => rx,
        };
        Stamp {
            shape,
            rx,
            ry,
            border: f32::from(self.border),
            orientation: self.orientation,
            axis: (1., 0.),
        }
    }
}

impl Stamp {
    pub fn oriented(mut self, heading: Option<engine::Heading>) -> Self {
        if self.orientation != Orientation::Fixed
            && let Some(h) = heading
        {
            // Screen y points south. Aim the long axis of an ellipse and
            // the tip of a triangle along the drive, keeping the GPS centre.
            let (x, y) = match self.shape {
                Shape::Circle | Shape::Auto => return self,
                Shape::Triangle | Shape::Diamond => (h.north, h.east),
                Shape::Ellipse if self.ry > self.rx => (h.north, h.east),
                _ => (h.east, -h.north),
            };
            // One clockwise quarter-turn in screen coordinates. Drawing,
            // PDF and hit testing all use this same local coordinate frame.
            self.axis = if self.orientation == Orientation::Across {
                (-y, x)
            } else {
                (x, y)
            };
        }
        self
    }

    fn offset(self, at: Screen, x: f32, y: f32) -> Screen {
        let (c, s) = self.axis;
        point(at.x + px(c * x - s * y), at.y + px(s * x + c * y))
    }

    pub fn hit_radius(self) -> f32 {
        let margin = self.border + 1.;
        let (x, y) = (self.rx + margin, self.ry + margin);
        match self.shape {
            Shape::Auto | Shape::Square | Shape::Triangle => x.hypot(y),
            _ => x.max(y),
        }
    }

    /// Transform a pointer back into local symbol coordinates, including
    /// corners that may extend past the old circular hit target.
    pub fn contains(self, delta: Screen) -> bool {
        let (x, y) = (f32::from(delta.x), f32::from(delta.y));
        let (c, s) = self.axis;
        let margin = self.border + 1.;
        let u = (c * x + s * y) / (self.rx + margin);
        let v = (c * y - s * x) / (self.ry + margin);
        match self.shape {
            Shape::Ellipse | Shape::Circle => u * u + v * v <= 1.,
            Shape::Triangle => v <= 1. && 2. * u.abs() <= 1. + v,
            Shape::Diamond => u.abs() + v.abs() <= 1.,
            Shape::Square | Shape::Auto => u.abs() <= 1. && v.abs() <= 1.,
        }
    }

    pub fn legend(self) -> Self {
        let k = 6.5 / self.rx.max(self.ry);
        Self {
            rx: self.rx * k,
            ry: self.ry * k,
            border: 0.,
            ..self
        }
    }
    fn shape(self, w: &mut Painter, at: Screen, ink: Hsla, dx: f32, scale: f32) {
        let (x, y) = ((self.rx + dx) * scale, (self.ry + dx) * scale);
        let offset = |a: f32, b: f32| self.offset(at, a * x, b * y);
        match self.shape {
            Shape::Auto | Shape::Circle | Shape::Square if self.axis == (1., 0.) => {
                let r = match self.shape {
                    Shape::Circle => x,
                    Shape::Square => 0.,
                    _ => x * 0.22,
                };
                w.rect(
                    Bounds::new(offset(-1., -1.), size(px(x * 2.), px(y * 2.))),
                    ink,
                    r,
                );
            }
            shape => {
                let mut path = w.medium().fill();
                match shape {
                    Shape::Square => {
                        path.move_to(offset(-1., -1.));
                        path.line_to(offset(1., -1.));
                        path.line_to(offset(1., 1.));
                        path.line_to(offset(-1., 1.));
                    }
                    Shape::Ellipse => {
                        let c = 0.5522848;
                        path.move_to(offset(-1., 0.));
                        path.cubic(offset(-1., -c), offset(-c, -1.), offset(0., -1.));
                        path.cubic(offset(c, -1.), offset(1., -c), offset(1., 0.));
                        path.cubic(offset(1., c), offset(c, 1.), offset(0., 1.));
                        path.cubic(offset(-c, 1.), offset(-1., c), offset(-1., 0.));
                    }
                    Shape::Triangle => {
                        path.move_to(offset(0., -1.));
                        path.line_to(offset(1., 1.));
                        path.line_to(offset(-1., 1.));
                    }
                    _ => {
                        path.move_to(offset(0., -1.));
                        path.line_to(offset(1., 0.));
                        path.line_to(offset(0., 1.));
                        path.line_to(offset(-1., 0.));
                    }
                }
                path.close();
                if let Some(path) = path.build() {
                    w.paint_path(path, ink)
                }
            }
        }
    }
    pub fn draw(
        self,
        w: &mut Painter,
        at: Screen,
        ink: Hsla,
        p: Palette,
        mark: Option<Outcome>,
        selected: bool,
    ) {
        if selected {
            self.shape(w, at, p.ink, self.border + 4., 1.);
            self.shape(w, at, p.bg, self.border + 2., 1.);
        } else if self.border > 0. {
            self.shape(w, at, p.bg, self.border, 1.);
        }
        self.shape(w, at, ink, 0., 1.);
        if mark == Some(Outcome::Gap) {
            self.shape(w, at, p.panel, 0., 0.56);
        } else if self.rx.min(self.ry) >= 3.2 {
            self.mark(w, at, ink, mark);
        }
    }
    pub fn mark(self, w: &mut Painter, at: Screen, ink: Hsla, mark: Option<Outcome>) {
        let c = ink.to_rgb();
        let accent = Hsla::from(rgb(if c.r * 0.299 + c.g * 0.587 + c.b * 0.114 > 0.58 {
            0x172b28
        } else {
            0xffffff
        }));
        let width = (self.rx.min(self.ry) * 0.5).clamp(1.2, 3.);
        let at = if self.shape == Shape::Triangle {
            self.offset(at, 0., self.ry * 0.25)
        } else {
            at
        };
        match mark {
            Some(Outcome::Good) => w.dot(at, width.min(self.ry * 0.42), accent, true),
            Some(Outcome::Poor) => w.rect(
                Bounds::new(
                    point(at.x - px(width), at.y - px(0.9)),
                    size(px(width * 2.), px(1.8)),
                ),
                accent,
                0.,
            ),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_follows_rotated_ellipse_and_triangle_corners() {
        let heading = Some(engine::Heading {
            east: 0.6,
            north: 0.8,
        });
        let stamp = Symbol {
            shape: Shape::Ellipse,
            width: Some(40),
            height: 6,
            orientation: Orientation::Along,
            ..Default::default()
        };
        let ellipse = stamp.stamp(5., false).oriented(heading);
        assert!(ellipse.contains(point(px(12.), px(-16.))));
        assert!(!ellipse.contains(point(px(16.), px(12.))));
        let across = Symbol {
            orientation: Orientation::Across,
            ..stamp
        }
        .stamp(5., false)
        .oriented(heading);
        assert!(across.contains(point(px(16.), px(12.))));
        assert!(!across.contains(point(px(12.), px(-16.))));
        let triangle = Symbol {
            shape: Shape::Triangle,
            ..stamp
        }
        .stamp(5., false)
        .oriented(heading);
        let corner = triangle.offset(point(px(0.), px(0.)), 20., 20.);
        assert!(triangle.hit_radius() > 28.);
        assert!(triangle.contains(corner));
        assert!(!triangle.contains(triangle.offset(point(px(0.), px(0.)), 20., -20.)));
    }

    #[test]
    fn long_axis_and_triangle_tip_follow_east_and_screen_north() {
        let start = point(px(21.), px(38.));
        let bearing = Some(engine::Heading {
            east: 0.6,
            north: 0.8,
        });
        for (shape, width, height, tip) in [
            (Shape::Ellipse, 20, 6, (10., 0.)),
            (Shape::Ellipse, 6, 20, (0., -10.)),
            (Shape::Triangle, 20, 20, (0., -10.)),
            (Shape::Diamond, 20, 20, (0., -10.)),
            (Shape::Square, 20, 20, (10., 0.)),
        ] {
            let symbol = Symbol {
                shape,
                width: Some(width),
                height,
                ..Default::default()
            };
            let stamp = Symbol {
                orientation: Orientation::Along,
                ..symbol
            }
            .stamp(4., false);
            let rotated = stamp.oriented(bearing);
            assert_eq!(rotated.offset(start, tip.0, tip.1), point(px(27.), px(30.)));
            assert_eq!(rotated.offset(start, 0., 0.), start);
            assert_eq!(symbol.stamp(4., false).oriented(bearing).axis, (1., 0.));
            assert_eq!(stamp.oriented(None).axis, (1., 0.));
            let across = Symbol {
                orientation: Orientation::Across,
                ..symbol
            }
            .stamp(4., false);
            let rotated = across.oriented(bearing);
            assert_eq!(rotated.offset(start, tip.0, tip.1), point(px(29.), px(44.)));
            assert_eq!(rotated.offset(start, 0., 0.), start);
            assert_eq!(across.oriented(None).axis, (1., 0.));
        }
        let symbol = Symbol {
            orientation: Orientation::Along,
            ..Default::default()
        };
        assert!(!symbol.unchanged());
        for round in [true, false] {
            let automatic = symbol.stamp(5., round);
            assert!(automatic.shape == Shape::Ellipse && automatic.ry < automatic.rx);
        }
        let circle = Symbol {
            shape: Shape::Circle,
            ..symbol
        }
        .stamp(4., true);
        assert_eq!(circle.oriented(bearing).axis, (1., 0.));
    }
}

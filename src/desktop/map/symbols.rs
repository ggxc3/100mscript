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

#[derive(Clone, Copy)]
pub(super) struct Symbol {
    pub shape: Shape,
    // None keeps the original zoom-dependent size of a result.
    pub width: Option<u8>,
    pub height: u8,
    pub border: u8,
}

impl Default for Symbol {
    fn default() -> Self {
        Self {
            shape: Shape::Auto,
            width: None,
            height: 7,
            border: 1,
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
}

impl Symbol {
    pub fn unchanged(self) -> bool {
        self.shape == Shape::Auto && self.width.is_none() && self.border == 1
    }
    pub fn stamp(self, auto_radius: f32, round: bool) -> Stamp {
        let shape = match self.shape {
            Shape::Auto if round => Shape::Circle,
            Shape::Auto => Shape::Auto,
            s => s,
        };
        let rx = self.width.map_or(
            if shape == Shape::Ellipse {
                6.
            } else {
                auto_radius
            },
            |v| f32::from(v) * 0.5,
        );
        let ry = if shape == Shape::Ellipse {
            f32::from(self.height) * 0.5
        } else {
            rx
        };
        Stamp {
            shape,
            rx,
            ry,
            border: f32::from(self.border),
        }
    }
    pub fn hit_radius(self) -> f32 {
        let stamp = self.stamp(6., true);
        stamp.rx.max(stamp.ry) + stamp.border + 1.
    }
}

impl Stamp {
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
        let offset = |a: f32, b: f32| point(at.x + px(a * x), at.y + px(b * y));
        match self.shape {
            Shape::Auto | Shape::Circle | Shape::Square => {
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
        let width = (self.rx * 0.5).clamp(1.2, 3.);
        let at = if self.shape == Shape::Triangle {
            point(at.x, at.y + px(self.ry * 0.25))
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

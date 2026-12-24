//! A common map canvas for GPUI and PDF. Project, clip, thin dense points,
//! and resolve label collisions in viewport pixels before scaling to paper.
//! Only the last drawing operations differ between the two backends.
use super::*;
use gpui_kit::{FillOptions, FillRule, LineCap, LineJoin, PathStyle, StrokeOptions};
use krilla::{
    geom,
    image::Image,
    paint::{self as ink, Stroke, StrokeDash},
    surface::Surface,
};

/// Use the screen's measured label widths when laying out the same view
/// on paper. This keeps road names and tunnel labels in the same slots
/// even if the operating system uses different text metrics than Inter.
pub(super) type Widths = HashMap<(u32, bool), HashMap<Box<str>, Pixels>>;

/// At street scale one relief tile can span hundreds of pages. Some PDF
/// readers allocate its full rendered size even inside a clipping path.
/// Sample only the visible section, including fractional source pixels.
fn printable_tile(
    frame: Frame,
    bounds: Frame,
    image: &gpui_kit::RenderImage,
) -> Option<(Frame, image::RgbaImage)> {
    let view = bounds.intersect(&frame);
    if view.size.width <= px(0.) || view.size.height <= px(0.) {
        return None;
    }
    let pixels = image.size(0);
    let (w, h) = (pixels.width.0 as u32, pixels.height.0 as u32);
    let bytes = image.as_bytes(0)?;
    let mut tile = if bounds == view {
        image::RgbaImage::from_raw(w, h, bytes.to_vec())?
    } else {
        let source = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w, h, bytes)?;
        let axis = |n: u32, span: Pixels, start: Pixels, length: Pixels| {
            let scale = n as f32 / f32::from(span);
            let first = f32::from(start) * scale - 0.5;
            let len = f32::from(length) * scale;
            // Oversample a magnified edge to avoid visible blocks in print.
            let count = (len.ceil() as u32).max(64).min(n);
            (count, move |i: u32| {
                (first + (i as f32 + 0.5) * len / count as f32).clamp(0., n as f32 - 1.)
            })
        };
        let (width, x) = axis(
            w,
            bounds.size.width,
            view.left() - bounds.left(),
            view.size.width,
        );
        let (height, y) = axis(
            h,
            bounds.size.height,
            view.top() - bounds.top(),
            view.size.height,
        );
        image::RgbaImage::from_fn(width, height, |i, j| {
            image::imageops::interpolate_bilinear(&source, x(i), y(j))
                .unwrap_or(image::Rgba([0; 4]))
        })
    };
    for pixel in tile.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some((view, tile))
}

pub(super) enum Painter<'a, 'p> {
    Screen(&'a mut Window, &'a mut App, Option<&'a mut Widths>),
    Paper(&'a mut Surface<'p>, &'a pdf::Fonts, Option<&'a Widths>),
}

#[derive(Clone, Copy)]
pub(super) enum Medium {
    Screen,
    Paper,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Pen {
    width: f32,
    round: bool,
    dash: Option<[f32; 2]>,
}

pub(super) enum Builder {
    Screen(PathBuilder),
    Paper(geom::PathBuilder, Pen),
}

#[derive(Clone)]
pub(super) enum InkPath {
    Screen(gpui_kit::Path),
    Paper(Arc<geom::Path>, Pen),
}

impl Medium {
    pub fn fill(self) -> Builder {
        match self {
            Self::Screen => {
                Builder::Screen(PathBuilder::fill().with_style(PathStyle::Fill(FillOptions {
                    fill_rule: FillRule::NonZero,
                })))
            }
            Self::Paper => Builder::Paper(geom::PathBuilder::new(), Pen::default()),
        }
    }

    pub fn stroke(self, width: f32, round: bool) -> Builder {
        match self {
            Self::Screen => {
                let b = PathBuilder::stroke(px(width));
                Builder::Screen(if round {
                    b.with_style(PathStyle::Stroke(StrokeOptions {
                        line_width: width,
                        line_cap: LineCap::Round,
                        line_join: LineJoin::Round,
                        ..Default::default()
                    }))
                } else {
                    b
                })
            }
            Self::Paper => Builder::Paper(
                geom::PathBuilder::new(),
                Pen {
                    width,
                    round,
                    dash: None,
                },
            ),
        }
    }
}

impl Builder {
    pub fn dashed(self, line: f32, gap: f32) -> Self {
        match self {
            Self::Screen(b) => Self::Screen(b.dash_array(&[px(line), px(gap)])),
            Self::Paper(b, pen) => Self::Paper(
                b,
                Pen {
                    dash: Some([line, gap]),
                    ..pen
                },
            ),
        }
    }
    pub fn move_to(&mut self, to: Screen) {
        match self {
            Self::Screen(b) => b.move_to(to),
            Self::Paper(b, _) => b.move_to(to.x.into(), to.y.into()),
        }
    }
    pub fn line_to(&mut self, to: Screen) {
        match self {
            Self::Screen(b) => b.line_to(to),
            Self::Paper(b, _) => b.line_to(to.x.into(), to.y.into()),
        }
    }
    pub fn cubic(&mut self, a: Screen, b: Screen, to: Screen) {
        match self {
            Self::Screen(path) => path.cubic_bezier_to(to, a, b),
            Self::Paper(path, _) => path.cubic_to(
                a.x.into(),
                a.y.into(),
                b.x.into(),
                b.y.into(),
                to.x.into(),
                to.y.into(),
            ),
        }
    }
    pub fn close(&mut self) {
        match self {
            Self::Screen(b) => b.close(),
            Self::Paper(b, _) => b.close(),
        }
    }
    pub fn build(self) -> Option<InkPath> {
        match self {
            Self::Screen(b) => b.build().ok().map(InkPath::Screen),
            Self::Paper(b, pen) => b.finish().map(|path| InkPath::Paper(Arc::new(path), pen)),
        }
    }
}

pub(super) struct Label<'a> {
    pub width: Pixels,
    line: Option<gpui_kit::ShapedLine>,
    source: &'a str,
    size: f32,
    bold: bool,
    ink: Hsla,
}

impl Painter<'_, '_> {
    pub(super) fn medium(&self) -> Medium {
        match self {
            Self::Screen(..) => Medium::Screen,
            Self::Paper(..) => Medium::Paper,
        }
    }
    pub(super) fn paint_path(&mut self, path: InkPath, color: Hsla) {
        match (self, path) {
            (Self::Screen(w, ..), InkPath::Screen(path)) => w.paint_path(path, color),
            (Self::Paper(page, ..), InkPath::Paper(path, pen)) => {
                if pen.width > 0. {
                    let (paint, opacity) = pdf::swatch(color);
                    let mut stroke = Stroke {
                        paint: paint.into(),
                        opacity,
                        width: pen.width,
                        dash: pen.dash.map(|d| StrokeDash {
                            array: d.to_vec(),
                            offset: 0.,
                        }),
                        ..Default::default()
                    };
                    if pen.round {
                        stroke.line_cap = ink::LineCap::Round;
                        stroke.line_join = ink::LineJoin::Round;
                    }
                    page.set_fill(None);
                    page.set_stroke(Some(stroke));
                } else {
                    pdf::fill(page, color);
                }
                page.draw_path(&path);
            }
            _ => unreachable!("map drawing is cached separately for each renderer"),
        }
    }
    pub(super) fn rect(&mut self, bounds: Frame, color: Hsla, radius: f32) {
        match self {
            Self::Screen(w, ..) => w.paint_quad(fill(bounds, color).corner_radii(px(radius))),
            Self::Paper(page, ..) => {
                if let Some(path) = pdf::rounded(
                    bounds.left().into(),
                    bounds.top().into(),
                    bounds.size.width.into(),
                    bounds.size.height.into(),
                    radius,
                ) {
                    pdf::fill(page, color);
                    page.draw_path(&path);
                }
            }
        }
    }
    pub(super) fn dot(&mut self, at: Screen, radius: f32, color: Hsla, round: bool) {
        let r = px(radius);
        self.rect(
            Bounds::new(point(at.x - r, at.y - r), size(r * 2., r * 2.)),
            color,
            if round { radius } else { radius * 0.22 },
        );
    }
    pub(super) fn texture(
        &mut self,
        frame: Frame,
        bounds: Frame,
        image: &Arc<gpui_kit::RenderImage>,
    ) {
        match self {
            Self::Screen(w, ..) => {
                let _ = w.paint_image(frame, bounds, Default::default(), image.clone(), 0, false);
            }
            Self::Paper(page, ..) => {
                let Some((bounds, tile)) = printable_tile(frame, bounds, image) else {
                    return;
                };
                let Some(size) =
                    geom::Size::from_wh(bounds.size.width.into(), bounds.size.height.into())
                else {
                    return;
                };
                let (w, h) = tile.dimensions();
                let image = Image::from_rgba8(tile.into_raw(), w, h);
                page.push_transform(&geom::Transform::from_translate(
                    bounds.left().into(),
                    bounds.top().into(),
                ));
                page.draw_image(image, size);
                page.pop();
            }
        }
    }
    pub(super) fn label<'a>(
        &mut self,
        source: &'a str,
        size: f32,
        bold: bool,
        ink: Hsla,
    ) -> Label<'a> {
        let key = (size.to_bits(), bold);
        let (width, line) = match self {
            Self::Screen(w, _, metrics) => {
                let mut style = w.text_style();
                style.color = ink;
                style.font_weight = if bold {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                };
                let line = w.text_system().shape_line(
                    source.to_string().into(),
                    px(size),
                    &[style.to_run(source.len())],
                    None,
                );
                if let Some(widths) = metrics {
                    widths
                        .entry(key)
                        .or_default()
                        .insert(source.into(), line.width);
                }
                (line.width, Some(line))
            }
            Self::Paper(_, fonts, metrics) => {
                let w = metrics
                    .and_then(|m| m.get(&key)?.get(source))
                    .copied()
                    .unwrap_or_else(|| px(fonts.width(source, size, bold)));
                (w, None)
            }
        };
        Label {
            width,
            line,
            source,
            size,
            bold,
            ink,
        }
    }
    pub(super) fn text(&mut self, at: Screen, h: f32, label: &Label) {
        match self {
            Self::Screen(w, cx, _) => {
                if let Some(line) = &label.line {
                    let _ = line.paint(at, px(h), gpui_kit::TextAlign::Left, None, w, cx);
                }
            }
            Self::Paper(page, fonts, _) => fonts.text(
                page,
                (at.x.into(), f32::from(at.y) + h * 0.5 + label.size * 0.36),
                label.source,
                label.size.min(
                    f32::from(label.width) / fonts.width(label.source, 1., label.bold).max(0.01),
                ),
                label.bold,
                label.ink,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relief_is_cropped_before_pdf_scaling_even_when_zoomed_to_one_source_pixel() {
        let pixels =
            image::RgbaImage::from_fn(256, 256, |x, y| image::Rgba([19, y as u8, x as u8, 93]));
        let tile = gpui_kit::RenderImage::new([image::Frame::new(pixels)]);
        let frame = Bounds::new(point(px(10.), px(10.)), size(px(960.), px(640.)));
        let bounds = Bounds::new(
            point(px(-256_000.), px(-64_000.)),
            size(px(512_000.), px(512_000.)),
        );
        let (drawn, image) = printable_tile(frame, bounds, &tile).unwrap();
        assert_eq!(frame, drawn);
        assert_eq!(image.dimensions(), (64, 64));
        assert_eq!(image.get_pixel(32, 32).0, [128, 32, 19, 93]);
        let outside = Bounds::new(point(px(1000.), px(1000.)), bounds.size);
        assert!(printable_tile(frame, outside, &tile).is_none());
    }
}

#[cfg(target_os = "wasi")]
use crate::desktop::Hsla;
use anyhow::{Context, Result};
#[cfg(not(target_os = "wasi"))]
use gpui_kit::Hsla;
use krilla::{
    Data,
    color::rgb,
    geom::{Path, PathBuilder, Point},
    num::NormalizedF32,
    paint::Fill,
    surface::Surface,
    text::{Font, Tag, TextDirection},
};

const INTER: &[u8] = include_bytes!("../../../assets/fonts/InterVariable.ttf");

struct Face {
    font: Font,
    metrics: ttf_parser::Face<'static>,
}

impl Face {
    fn new(weight: f32) -> Result<Self> {
        let font = Font::new_variable(Data::from(INTER), 0, &[(Tag::new(b"wght"), weight)])
            .context("Písmo Inter sa nepodarilo vložiť do PDF.")?;
        let mut metrics = ttf_parser::Face::parse(INTER, 0)
            .map_err(|_| anyhow::anyhow!("Písmo Inter sa nepodarilo načítať."))?;
        metrics.set_variation(ttf_parser::Tag::from_bytes(b"wght"), weight);
        Ok(Self { font, metrics })
    }
}

/// Both weights come from the bundled font, also on systems without Slovak fonts.
pub(in crate::desktop) struct Fonts([Face; 2]);

impl Fonts {
    pub fn new() -> Result<Self> {
        Ok(Self([Face::new(440.)?, Face::new(675.)?]))
    }

    pub fn em(&self) -> u16 {
        self.0[0].metrics.units_per_em()
    }

    /// The static Slovak captions use Latin Extended-A, the en dash and
    /// mathematical minus. Include every additional scalar from input text.
    pub fn glyphs(&self, text: &str) -> Vec<super::blood::PdfGlyph> {
        let codes = (' '..='\u{17f}')
            .chain("–−".chars())
            .chain(text.chars())
            .collect::<std::collections::BTreeSet<_>>();
        let advance = |c, face: &Face| {
            let m = &face.metrics;
            m.glyph_index(c)
                .and_then(|id| m.glyph_hor_advance(id))
                .unwrap_or_else(|| m.units_per_em())
        };
        codes
            .into_iter()
            .map(|c| super::blood::PdfGlyph {
                code: c as u32,
                normal: advance(c, &self.0[0]),
                bold: advance(c, &self.0[1]),
            })
            .collect()
    }

    pub fn width(&self, text: &str, size: f32, bold: bool) -> f32 {
        let m = &self.0[bold as usize].metrics;
        let width: f32 = text
            .chars()
            .map(|c| {
                m.glyph_index(c)
                    .and_then(|id| m.glyph_hor_advance(id))
                    .map_or_else(|| f32::from(m.units_per_em()), f32::from)
            })
            .sum();
        size * width / f32::from(m.units_per_em())
    }

    pub fn text(
        &self,
        page: &mut Surface,
        at: (f32, f32),
        text: &str,
        size: f32,
        bold: bool,
        ink: Hsla,
    ) {
        if text.is_empty() {
            return;
        }
        fill(page, ink);
        let font = &self.0[bold as usize].font;
        page.draw_text(
            Point::from_xy(at.0, at.1),
            font.clone(),
            size,
            text,
            false,
            TextDirection::LeftToRight,
        );
    }
}

pub(in crate::desktop) fn swatch(ink: Hsla) -> (rgb::Color, NormalizedF32) {
    let c = ink.to_rgb();
    let byte = |v: f32| (v * 255.).round() as u8;
    (
        rgb::Color::new(byte(c.r), byte(c.g), byte(c.b)),
        NormalizedF32::new(c.a.clamp(0., 1.)).unwrap_or(NormalizedF32::ONE),
    )
}

pub(in crate::desktop) fn fill(page: &mut Surface, ink: Hsla) {
    let (paint, opacity) = swatch(ink);
    page.set_stroke(None);
    page.set_fill(Some(Fill {
        paint: paint.into(),
        opacity,
        ..Default::default()
    }));
}

pub(in crate::desktop) fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    if r <= 0. {
        path.push_rect(krilla::geom::Rect::from_xywh(x, y, w, h)?);
    } else {
        let r = r.min(w * 0.5).min(h * 0.5);
        let gap = r * 0.44771525;
        let (right, bottom) = (x + w, y + h);
        path.move_to(x + r, y);
        path.line_to(right - r, y);
        path.cubic_to(right - gap, y, right, y + gap, right, y + r);
        path.line_to(right, bottom - r);
        path.cubic_to(right, bottom - gap, right - gap, bottom, right - r, bottom);
        path.line_to(x + r, bottom);
        path.cubic_to(x + gap, bottom, x, bottom - gap, x, bottom - r);
        path.line_to(x, y + r);
        path.cubic_to(x, y + gap, x + gap, y, x + r, y);
        path.close();
    }
    path.finish()
}

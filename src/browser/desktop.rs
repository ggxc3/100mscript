//! Adapter for the same document composition and typesetting used on desktop.
//! The map and its legend are drawn by the interactive web renderer at print
//! resolution. All report text, tables, page numbering and bookmarks stay vector.
use anyhow::{Context, Result, ensure};
use measurements::{self as engine, Config, Mode, SqcStream, Summary};

// Desktop converts GPUI Rgba to Hsla in the shared PDF layout. The web
// adapter stores the RGB channels directly, so that conversion is identity.
#[allow(clippy::useless_conversion)]
#[path = "../desktop/pdf/mod.rs"]
mod pdf;
pub(crate) use pdf::from_browser;

#[derive(Clone, Copy)]
pub struct Hsla {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}
impl Hsla {
    fn to_rgb(self) -> Self {
        self
    }
}
fn rgb(v: u32) -> Hsla {
    let c = |shift: usize| ((v >> shift) & 255) as f32 / 255.;
    Hsla {
        r: c(16),
        g: c(8),
        b: c(0),
        a: 1.,
    }
}
#[path = "../desktop/labels.rs"]
mod labels;
use labels::*;

mod map {
    use super::*;
    use krilla::{
        Data,
        geom::{Path, PathBuilder, Size, Transform},
        image::Image,
        surface::Surface,
    };
    use serde::Deserialize;

    #[derive(Deserialize)]
    pub struct PrintMaps(Vec<Snapshot>);
    impl PrintMaps {
        pub fn len(&self) -> usize {
            self.0.len()
        }
        pub fn page(&self, i: usize) -> Snapshot {
            let mut s = self.0[i].clone();
            s.index = i;
            s
        }
    }
    #[derive(Default)]
    pub struct PrintAtlas {
        _unused: (),
    }
    #[derive(Clone, Deserialize)]
    pub struct Legend {
        pub color: u32,
        pub label: String,
        pub value: usize,
        pub shape: String,
        #[serde(default)]
        pub ratio: Option<f32>,
    }
    impl Legend {
        fn path(&self, x: f32, y: f32) -> Option<Path> {
            let r = 5.5;
            if self.shape == "square" {
                return pdf::rounded(x - r, y - r, 2. * r, 2. * r, 0.);
            }
            let mut p = PathBuilder::new();
            match self.shape.as_str() {
                "diamond" | "triangle" => {
                    let diamond = self.shape == "diamond";
                    let side = if diamond { y } else { y + r };
                    p.move_to(x, y - r);
                    p.line_to(x + r, side);
                    if diamond {
                        p.line_to(x, y + r);
                    }
                    p.line_to(x - r, side);
                }
                _ => {
                    let ratio = if self.shape == "ellipse" {
                        self.ratio.unwrap_or(0.6).clamp(0.12, 8.)
                    } else {
                        1.
                    };
                    let a = r.min(r / ratio);
                    let b = a * ratio;
                    let u = a * 0.5522848;
                    let v = b * 0.5522848;
                    p.move_to(x + a, y);
                    p.cubic_to(x + a, y + v, x + u, y + b, x, y + b);
                    p.cubic_to(x - u, y + b, x - a, y + v, x - a, y);
                    p.cubic_to(x - a, y - v, x - u, y - b, x, y - b);
                    p.cubic_to(x + u, y - b, x + a, y - v, x + a, y);
                }
            }
            p.close();
            p.finish()
        }
    }
    #[derive(Clone, Deserialize)]
    pub struct Snapshot {
        #[serde(skip)]
        index: usize,
        title: String,
        description: String,
        counts: String,
        aspect: f32,
        legend: Vec<Legend>,
    }
    impl Snapshot {
        pub fn title(&self) -> &str {
            &self.title
        }
        pub fn description(&self) -> String {
            self.description.clone()
        }
        pub fn counts(&self) -> String {
            self.counts.clone()
        }
        pub fn aspect(&self) -> f32 {
            self.aspect
        }
        pub fn draw_pdf(
            &self,
            page: &mut Surface,
            _fonts: &pdf::Fonts,
            [x, y, w, h]: [f32; 4],
            _: &mut PrintAtlas,
        ) -> Result<()> {
            let bytes = std::fs::read(format!("maps/{}.jpg", self.index))?;
            let img = Image::from_jpeg(Data::from(bytes), true).map_err(anyhow::Error::msg)?;
            let width = w.min(h * self.aspect);
            let height = width / self.aspect;
            let size = Size::from_wh(width, height).context("Neplatná veľkosť mapy.")?;
            page.push_transform(&Transform::from_translate(
                x + (w - width) * 0.5,
                y + (h - height) * 0.5,
            ));
            page.draw_image(img, size);
            page.pop();
            Ok(())
        }
        pub fn print_legend(&self, page: &mut Surface, fonts: &pdf::Fonts, [x, y, w, h]: [f32; 4]) {
            if let Some(rect) = pdf::rounded(x, y, w, h, 6.) {
                pdf::fill(page, rgb(0xf5f9f7));
                page.draw_path(&rect);
            }
            let col = w / self.legend.len().max(1) as f32;
            for (i, item) in self.legend.iter().enumerate() {
                let left = x + i as f32 * col;
                let cy = y + h / 2.;
                if i > 0
                    && let Some(r) = pdf::rounded(left, y + 8., 0.6, h - 16., 0.)
                {
                    pdf::fill(page, rgb(0xc9d9d5));
                    page.draw_path(&r);
                }
                if let Some(r) = item.path(left + 15.5, cy) {
                    pdf::fill(page, rgb(item.color));
                    page.draw_path(&r)
                }
                let size = ((col - 34.) / fonts.width(&item.label, 1., false)).min(9.3);
                fonts.text(
                    page,
                    (left + 27., cy - 3.),
                    &item.label,
                    size,
                    false,
                    rgb(0x415f59),
                );
                fonts.text(
                    page,
                    (left + 27., cy + 11.),
                    &count(item.value),
                    12.,
                    true,
                    rgb(0x14302d),
                );
            }
        }
    }
}

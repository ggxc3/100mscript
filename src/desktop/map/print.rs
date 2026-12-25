//! Print exactly one viewport. Preserve the aspect ratio and scale even when
//! the window is unusually wide or tall. The legend is outside the clip.
use super::*;
use krilla::{geom::Transform, paint::FillRule, surface::Surface};

impl Snapshot {
    pub fn aspect(&self) -> f32 {
        f32::from(self.frame.size.width) / f32::from(self.frame.size.height)
    }

    pub fn description(&self) -> String {
        let mut parts = vec![];
        if let Some(plot) = &self.plot {
            parts.push(plot.description());
        }
        if let Some(raw) = &self.raw {
            parts.push(raw.network.map_or_else(
                || "Pôvodné merania".into(),
                |(a, b)| format!("Merania {a}/{b}"),
            ));
            if let Some(file) = raw.file {
                parts.push(format!("vstup č. {}", file + 1))
            }
        }
        parts.join("  ·  ")
    }

    pub fn counts(&self) -> String {
        if let Some(text) = &self.caption_counts {
            return text.clone();
        }
        let view = self.camera.view(self.frame);
        let mut parts = vec![];
        if let Some(plot) = &self.plot {
            let visible = plot
                .points()
                .iter()
                .filter(|m| view.frame.contains(&view.screen((m.east, m.north))))
                .count();
            parts.push(format!(
                "Výsledky vo výreze  {} / {}",
                count(visible),
                count(plot.points().len())
            ));
        }
        if let Some(raw) = &self.raw {
            let mut n = 0;
            raw.visit(view.extent(), |_, _| n += 1);
            parts.push(format!(
                "Merania vo výreze  {} / {}",
                count(n),
                count(raw.visible.len)
            ));
        }
        parts.join("     ·     ")
    }

    pub fn title(&self) -> &'static str {
        match (self.plot.is_some(), self.raw.is_some()) {
            (true, true) => "Mapa výsledkov a meraní",
            (true, false) => "Mapa výsledkov",
            _ => "Mapa pôvodných meraní",
        }
    }

    pub fn draw_pdf(&self, page: &mut Surface, fonts: &pdf::Fonts, bounds: [f32; 4]) -> Result<()> {
        let [x, y, width, height] = bounds;
        let f = self.frame;
        let (w, h) = (f32::from(f.size.width), f32::from(f.size.height));
        let k = (width / w).min(height / h);
        let (dx, dy) = (x + (width - w * k) * 0.5, y + (height - h * k) * 0.5);
        let path = pdf::rounded(dx, dy, w * k, h * k, 0.).context("Výrez mapy je prázdny.")?;
        page.push_clip_path(&path, &FillRule::NonZero);
        page.push_transform(&Transform::from_row(
            k,
            0.,
            0.,
            k,
            dx - k * f32::from(f.left()),
            dy - k * f32::from(f.top()),
        ));
        let mut painter = Painter::Paper(page, fonts, self.label_widths.as_deref());
        self.paint(f, &mut painter, &mut basemap::Atlas::default(), None);
        page.pop();
        page.pop();
        let p = self.palette;
        let right = dx + w * k;
        if let Some(b) = pdf::rounded(right - 37., dy + 7., 30., 18., 4.) {
            pdf::fill(page, p.panel.opacity(0.96));
            page.draw_path(&b);
        }
        fonts.text(page, (right - 31., dy + 19.5), "↑ S", 10., true, p.ink);
        Ok(())
    }

    pub fn print_legend(&self, page: &mut Surface, fonts: &pdf::Fonts, bounds: [f32; 4]) {
        let [left, top, width, height] = bounds;
        let p = self.palette;
        let mut entries = vec![];
        let viewport = self.camera.view(self.frame);
        if let Some(plot) = &self.plot {
            let mut numbers = [0usize; 5];
            for m in plot.points() {
                if self.frame.contains(&viewport.screen((m.east, m.north))) {
                    numbers[Outcome::of(m.reading, plot.filters, plot.indoor) as usize] += 1;
                }
            }
            let stamp = self.style.result_stamp(plot, 6.5).legend();
            for &(outcome, name) in panel::entries(plot) {
                let mark = (self.style.marks || outcome == Outcome::Gap).then_some(outcome);
                let label = match outcome {
                    Outcome::Good if plot.task == Mode::Frequencies => "Zhoda celej šírky pásma",
                    Outcome::Measured => "Bez kontroly filtrov",
                    _ => name,
                };
                entries.push((
                    stamp,
                    self.style.outcome(outcome, p),
                    mark,
                    label,
                    numbers[outcome as usize],
                ));
            }
        }
        if let Some(raw) = &self.raw {
            let mut powers = [0usize; 14];
            let mut total = 0;
            raw.visit(viewport.extent(), |_, m| {
                powers[Key::power(m.power).index()] += 1;
                total += 1;
            });
            let stamp = self.raw_stamp().legend();
            if self.plot.is_none() && self.signal {
                for (key, name) in [
                    (Key::VeryWeak, "< −120 dBm"),
                    (Key::Weak, "−120 až < −105 dBm"),
                    (Key::Medium, "−105 až < −90 dBm"),
                    (Key::Strong, "od −90 dBm"),
                    (Key::Unknown, "Bez údaja"),
                ] {
                    entries.push((
                        stamp,
                        self.style.ink(key, p),
                        None,
                        name,
                        powers[key.index()],
                    ))
                }
            } else {
                entries.push((
                    stamp,
                    self.style.ink(Key::Raw, p),
                    None,
                    "Pôvodné merania",
                    total,
                ));
            }
        }
        if let Some(path) = pdf::rounded(left, top, width, height, 5.) {
            pdf::fill(page, p.panel);
            page.draw_path(&path);
        }
        let step = width / entries.len().max(1) as f32;
        let y = top + height / 2.;
        for (i, (stamp, ink, mark, label, n)) in entries.into_iter().enumerate() {
            let x = left + step * (i as f32);
            let at = x + if step < 110. { 12. } else { 18. };
            if i > 0 {
                let mut painter = Painter::Paper(page, fonts, None);
                painter.rect(
                    Bounds::new(
                        point(px(x), px(top + height * 0.17)),
                        size(px(0.65), px(height * 0.66)),
                    ),
                    p.line,
                    0.,
                );
            }
            stamp.draw(
                &mut Painter::Paper(page, fonts, None),
                point(px(at), px(y)),
                ink,
                p,
                mark,
                false,
            );
            let offset = at + 13.;
            let w = x + step - offset - 5.;
            let size = (w / fonts.width(label, 1., false)).min(9.3);
            fonts.text(page, (offset, y - 3.), label, size, false, p.subtle);
            fonts.text(page, (offset, y + 11.), &count(n), 12., true, p.ink);
        }
    }
}

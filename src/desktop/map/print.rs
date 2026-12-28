//! Keep the viewport, styling and scale constant across the protocol. Only
//! the layer changes. The legend and visible counts belong to each page.
use super::*;
use engine::CoverageExport;
use krilla::{geom::Transform, paint::FillRule, surface::Surface};

/// Share the decoded Freemap tiles and vector paths across the document.
#[derive(Default)]
pub(in crate::desktop) struct PrintAtlas(basemap::Atlas);

/// Cheap plan for the form preview. Prepare the actual overlays one at a time
/// on the PDF worker. None in the page list means the exact source view.
pub(in crate::desktop) struct PrintMaps {
    view: Snapshot,
    results: Plot,
    pages: Vec<Option<usize>>,
    streams: Vec<&'static str>,
}

impl Desktop {
    pub(in crate::desktop) fn protocol_maps(
        &self,
        p: Palette,
        scope: Option<CoverageExport>,
    ) -> Option<PrintMaps> {
        let view = self.protocol_map(p)?;
        let done = self.result.as_ref()?;
        let results = done.map.as_ref()?.clone();
        let mut pages = Vec::new();
        if let Some(scope) = scope {
            if results.task.is_coverage() {
                // Follow the order of the technology tables, including GSM,
                // LTE anchors and NR indication if present. A network with
                // only generated points still has a row and a map.
                for total in &done.summary.overall_coverage {
                    if scope != CoverageExport::AnyNetwork {
                        for stats in &done.summary.coverage_stats {
                            if stats.technology == total.technology
                                && let Some(i) = results.find_layer(stats)
                            {
                                pages.push(Some(i));
                            }
                        }
                    }
                    if scope != CoverageExport::Operators
                        && let Some(i) = results.find_combined(&total.technology)
                    {
                        pages.push(Some(i));
                    }
                }
            } else {
                pages.extend((0..results.layers.len()).map(Some));
            }
        }
        // A raw-only selection has no results layer to switch. Preserve
        // that exact view once, separately from the requested result maps.
        if scope.is_none() || view.plot.is_none() {
            pages.push(None);
        }
        (!pages.is_empty()).then_some(PrintMaps {
            view,
            results,
            pages,
            streams: done.map_inputs.report_streams(done.config()),
        })
    }
}

impl PrintMaps {
    pub fn len(&self) -> usize {
        self.pages.len()
    }

    pub fn summary(&self) -> String {
        let n = self.len();
        let unit = match n {
            1 => "mapa",
            2..=4 => "mapy",
            _ => "máp",
        };
        let mut parts = vec![format!("{} {unit}", count(n))];
        if self.pages == [None] {
            parts.push(self.view.description());
        } else {
            let mut techs = self
                .pages
                .iter()
                .flatten()
                .filter_map(|&i| self.results.layers[i].technology)
                .collect::<Vec<_>>();
            techs.dedup();
            if !techs.is_empty() {
                let techs = techs.join(", ");
                parts.push(if self.results.task == Mode::Frequencies {
                    techs.to_uppercase()
                } else {
                    techs
                });
            }
            if self.results.task.is_coverage() {
                parts.push(
                    if self.results.indoor {
                        "interiér"
                    } else {
                        "exteriér"
                    }
                    .to_owned(),
                );
            }
            if self.view.plot.is_none() {
                parts.push("vrátane mapy meraní".to_owned());
            }
        }
        parts.join("  ·  ")
    }

    pub fn page(&self, index: usize) -> Snapshot {
        let mut view = self.view.clone();
        let Some(layer) = self.pages[index] else {
            return view;
        };
        let mut plot = self.results.clone();
        plot.choose_layer(layer);
        // A saved caption counts the original layer only.
        view.caption_counts = None;
        if view.plot.is_none() {
            view.raw = None;
            view.reference = None;
            view.inspect_raw = false;
            view.style.highlight = false;
        } else if let Some(raw) = &view.raw {
            view.raw = raw.for_layer(&plot.layers[layer], &self.streams);
        }
        view.plot = Some(plot);
        view
    }
}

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

    pub fn draw_pdf(
        &self,
        page: &mut Surface,
        fonts: &pdf::Fonts,
        bounds: [f32; 4],
        atlas: &mut PrintAtlas,
    ) -> Result<()> {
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
        self.paint(f, &mut painter, &mut atlas.0, None);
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

//! Optional context before a run. An outline is a definition, never
//! evidence that a network has been measured or meets a threshold.
use super::*;
use engine::{ReferenceCell, ReferenceGrid};

pub(super) const MIN_SPAN: f64 = 18.;

#[derive(Default)]
pub(super) struct Preview {
    pub square: Option<f64>,
    pub grid: Option<Arc<ReferenceGrid>>,
    pub selected: Option<ReferenceCell>,
    reader: Option<engine::Cancellation>,
    error: Option<String>,
}

impl Drop for Preview {
    fn drop(&mut self) {
        if let Some(task) = self.reader.take() {
            task.cancel();
        }
    }
}

impl Preview {
    pub fn extent(&self) -> Option<Extent> {
        let grid = self.grid.as_ref()?;
        let mut area = Extent::default();
        for corner in grid.corners() {
            area.add(corner);
        }
        Some(area.pad(72.))
    }
    pub fn enabled(&self) -> bool {
        self.reader.is_some() || self.grid.is_some() || self.square.is_some()
    }
    pub fn point_label(&self, m: &engine::Observation) -> Option<String> {
        if let Some(size) = self.square {
            let (x, y) = m.cell(size);
            return Some(format!("Štvorec {x} / {y}"));
        }
        let grid = self.grid.as_ref()?;
        Some(match grid.for_observation(m) {
            Some(cell) => describe(grid, cell),
            None => "Mimo vybranej mriežky".into(),
        })
    }
}

fn describe(grid: &ReferenceGrid, cell: ReferenceCell) -> String {
    let code = grid.municipality(cell);
    let place = if code.is_empty() {
        String::new()
    } else {
        format!(" · obec {code}")
    };
    format!("Zóna {}{place} · {} obyv.", cell.id, cell.residents)
}

impl Desktop {
    pub(super) fn can_reference(&self) -> bool {
        if self.map.cut.is_some() {
            return false;
        }
        match self.task {
            Mode::Area => {
                self.map.stage != Stage::Results
                    && self.map.inputs.as_ref().is_some_and(|s| s.grid.is_some())
            }
            Mode::Points => false,
            _ => self.map.stage == Stage::Raw && self.zone != 0 && !self.sources.is_empty(),
        }
    }

    pub(super) fn toggle_reference(&mut self, cx: &mut Cx) {
        let enabled = self.map.preview.enabled();
        self.map.preview = Preview::default();
        if !enabled && self.can_reference() {
            if let Some(inputs) = self.map.inputs.clone()
                && let Some((path, code)) = inputs.grid.clone()
            {
                let expected = self
                    .map
                    .raw
                    .as_ref()
                    .and_then(|r| r.version.clone())
                    .or_else(|| {
                        self.result
                            .as_ref()
                            .filter(|_| self.map.stage == Stage::Both)
                            .and_then(|r| r.map_version.clone())
                    });
                let stop = engine::Cancellation::default();
                self.map.preview.reader = Some(stop.clone());
                let cancel = stop.clone();
                let task = cx.background_spawn(async move {
                    let before = inputs.version();
                    ensure!(
                        expected.is_none() || expected == before,
                        "Vstupy sa zmenili. Obnov merania."
                    );
                    let grid = ReferenceGrid::read(&path, &code, &cancel)?;
                    ensure!(
                        before == inputs.version(),
                        "Vstupy sa zmenili. Obnov merania."
                    );
                    Ok::<_, anyhow::Error>(Arc::new(grid))
                });
                cx.spawn(async move |this, cx| {
                    let result = task.await;
                    let _ = this.update(cx, |a, cx| {
                        if stop.is_cancelled() {
                            return;
                        }
                        let preview = &mut a.map.preview;
                        preview.reader = None;
                        match result {
                            Ok(g) => preview.grid = Some(g),
                            Err(e) => preview.error = Some(format!("Mriežka · {e:#}")),
                        }
                        if a.can_reference() && !a.map.camera.moved {
                            a.fit_map();
                        }
                        cx.notify();
                    });
                })
                .detach();
            } else {
                match job::parse_number(&self.form.size, "Veľkosť", cx) {
                    Ok(size) if size > 0. && size * 4. < f64::MAX => {
                        self.map.preview.square = Some(size)
                    }
                    _ => {
                        self.map.preview.error =
                            Some("Skontrolujte veľkosť štvorca v nastaveniach.".into())
                    }
                }
            }
        }
        if !self.map.camera.moved {
            self.fit_map();
        }
        cx.notify();
    }

    pub(super) fn reference_info(&self, p: Palette, cx: &Cx) -> Option<Div> {
        let preview = &self.map.preview;
        if let Some(error) = &preview.error {
            return Some(note(error.clone(), p).text_color(p.error));
        }
        if preview.reader.is_some() {
            return Some(note("Načítavam definičnú mriežku…", p));
        }
        let (size, text) = match (&preview.grid, preview.square) {
            (Some(grid), _) => (100., format!("Zóny v mriežke · {}", grid.count())),
            (_, Some(s)) => (s, format!("Štvorce s meraniami · {s} m")),
            _ => return None,
        };
        let visible = self.map.camera.view(self.map.frame.get()).scale * size >= MIN_SPAN;
        let hint = if !visible {
            "Priblíž mapu, aby sa zobrazili hranice zón."
        } else if preview.grid.is_some() {
            "Kliknutím na plochu zistíš údaje o zóne. Obrys neznamená pokrytie."
        } else {
            "Kliknutím do štvorca vyberiete najbližšie meranie v ňom."
        };
        let mut content = col()
            .gap_1()
            .child(
                row()
                    .id("map-reference-info")
                    .role(Role::Group)
                    .aria_label(text.clone())
                    .child(label(text))
                    .when_some(preview.extent(), |v, extent| {
                        v.child(spring()).child(
                            Button::new("map-grid-fit")
                                .small()
                                .outline()
                                .label("Celá mriežka")
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    a.map.camera = Camera::fit(extent);
                                    a.map.camera.moved = true;
                                    a.map.drag = None;
                                    cx.notify();
                                })),
                        )
                    })
                    .test_support(),
            )
            .child(note(hint, p));
        if let (Some(grid), Some(cell)) = (&preview.grid, preview.selected) {
            let (lat, lon) = cell.coordinates();
            let text = describe(grid, cell);
            content = content.child(
                panel(p)
                    .p_3()
                    .gap_1()
                    .child(
                        div()
                            .id("map-reference-cell")
                            .role(Role::Group)
                            .aria_label(text.clone())
                            .child(label(text))
                            .test_support(),
                    )
                    .child(note(
                        format!(
                            "UTM 34N · {} / {}\n{lat:.7}, {lon:.7}",
                            cell.center.0, cell.center.1
                        ),
                        p,
                    ))
                    .child(
                        Button::new("map-reference-close")
                            .outline()
                            .small()
                            .label("Zrušiť výber zóny")
                            .on_click(cx.listener(|a, _, _, cx| {
                                a.map.preview.selected = None;
                                cx.notify();
                            })),
                    ),
            );
        }
        Some(content)
    }
}

/// A cheap snapshot for one GPUI frame. Share the immutable definition on
/// the heap, independently of the running task and its cancellation token.
#[derive(Clone)]
pub(super) struct Outlines {
    pub square: Option<f64>,
    pub grid: Option<Arc<ReferenceGrid>>,
    pub selected: Option<ReferenceCell>,
}
impl From<&Preview> for Outlines {
    fn from(p: &Preview) -> Self {
        Self {
            square: p.square,
            grid: p.grid.clone(),
            selected: p.selected,
        }
    }
}
impl Outlines {
    pub fn draw(&self, raw: Option<&Raw>, view: View, p: Palette, w: &mut Painter, style: Style) {
        let color = style.ink(Key::Reference, p);
        let size = self.square.unwrap_or(100.);
        if view.scale * size < MIN_SPAN {
            return;
        }
        let mut shape = w.medium().stroke(f32::from(style.line) + 0.25, false);
        let clip = view.extent();
        if let Some(grid) = &self.grid {
            grid.visit(clip.min, clip.max, |cell| {
                polygon(&mut shape, &cell.outline(), view);
            });
        } else if let Some(raw) = raw {
            let mut cells = HashSet::new();
            raw.visit(clip.pad(size), |_, m| {
                if cells.insert(m.cell(size)) {
                    polygon(&mut shape, &m.outline(size), view);
                }
            });
        }
        if let Some(path) = shape.build() {
            w.paint_path(path, color.opacity(0.53));
        }
        if style.highlight
            && let Some(cell) = self.selected
        {
            let corners = cell.outline();
            for (mut path, color) in [
                (w.medium().fill(), color.opacity(0.1)),
                (w.medium().stroke(f32::from(style.line) + 1.4, false), color),
            ] {
                if polygon(&mut path, &corners, view)
                    && let Some(path) = path.build()
                {
                    w.paint_path(path, color);
                }
            }
        }
    }
}

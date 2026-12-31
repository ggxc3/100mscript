//! Map viewer. The input preview and the immutable result of a completed
//! calculation are separate layers and share a single metric viewport.
use super::*;
use engine::{MapLayer, Marker, Reading, blood, interval_fields};
use gpui_kit::{
    Bounds, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, PinchEvent,
    Pixels, Point, Role, ScrollDelta, ScrollEvent, TestSupportExt, canvas as gpui_canvas, fill,
    point, size,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

mod appearance;
mod basemap;
mod camera;
mod canvas;
use self::canvas::{Builder, InkPath, Medium, Painter};
mod measurements;
mod paint;
mod panel;
mod symbols;
pub(super) use paint::{PrintAtlas, PrintMaps, Snapshot};
use symbols::{Key, Style};
mod reference;
mod route;
mod time;
mod tunnels;
use camera::{Camera, Drag, Extent, View, XY, contains};
use measurements::Raw;
pub(super) use measurements::{Inputs, Version};
use paint::{polygon, segment};

type Screen = Point<Pixels>;
type Frame = Bounds<Pixels>;
fn screen_distance(a: Screen, b: Screen) -> f32 {
    f32::from(a.x - b.x).hypot(f32::from(a.y - b.y))
}

fn probe(i: usize, (x, y): XY, heading: Option<engine::Heading>) -> blood::MapProbe {
    let (east, north) = heading.map_or((0., 0.), |h| (h.east, h.north));
    blood::MapProbe {
        x,
        y,
        index: i as u64,
        east,
        north,
        heading: heading.is_some().into(),
        cell: 0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Raw,
    Results,
    Both,
}

pub(super) struct MapState {
    style: Style,
    editing_style: bool,
    style_raw: bool,
    selected_color: Option<Key>,
    stage: Stage,
    back: Page,
    cut: Option<time::Selection>,
    inspect_raw: bool,
    camera: Camera,
    frame: Rc<Cell<Frame>>,
    label_widths: Rc<RefCell<canvas::Widths>>,
    drag: Option<Drag>,
    atlas: Rc<RefCell<basemap::Atlas>>,
    tunnels: bool,
    tunnel_labels: Rc<RefCell<tunnels::Labels>>,
    names: bool,
    grid: bool,
    shapes: bool,
    signal: bool,
    preview: reference::Preview,
    raw: Option<Raw>,
    inputs: Option<Inputs>,
    reader: Option<engine::Cancellation>,
    failure: Option<String>,
    target: Option<(String, usize)>,
}

impl Default for MapState {
    fn default() -> Self {
        Self {
            style: Default::default(),
            editing_style: false,
            style_raw: false,
            selected_color: None,
            stage: Stage::Raw,
            back: Page::Files,
            cut: None,
            inspect_raw: true,
            camera: Camera::default(),
            frame: Default::default(),
            label_widths: Default::default(),
            drag: None,
            atlas: Default::default(),
            tunnels: true,
            tunnel_labels: Default::default(),
            names: true,
            grid: false,
            shapes: true,
            signal: true,
            preview: Default::default(),
            raw: None,
            inputs: None,
            reader: None,
            failure: None,
            target: None,
        }
    }
}
impl Drop for MapState {
    fn drop(&mut self) {
        if let Some(task) = self.reader.take() {
            task.cancel();
        }
    }
}
impl MapState {
    fn check_version(&mut self, result: Option<&Finished>) {
        if self.stage != Stage::Both {
            return;
        }
        let Some(done) = result else { return };
        if self.inputs.as_ref() != Some(&done.map_inputs)
            || done.map_version.is_none()
            || self.raw.as_ref().and_then(|r| r.version.as_ref()) != done.map_version.as_ref()
        {
            self.stage = Stage::Raw;
            self.inspect_raw = true;
            self.failure =
                Some("Vstupy sa zmenili. Pre spoločnú mapu spusti výpočet znova.".into());
        }
    }
}
#[derive(Clone)]
pub(super) struct Plot {
    layers: Arc<Vec<MapLayer>>,
    selected: usize,
    layer: usize,
    segmented: bool,
    task: Mode,
    filters: bool,
    indoor: bool,
    size_m: f64,
    extent: Extent,
}

impl Plot {
    pub fn new(
        mut layers: Vec<MapLayer>,
        task: Mode,
        segmented: bool,
        size_m: f64,
        filters: bool,
    ) -> Option<Self> {
        layers.retain(|l| !l.points.is_empty());
        if layers.is_empty() {
            return None;
        }
        let mut extent = Extent::default();
        for m in layers.iter().flat_map(|l| &l.points) {
            extent.add((m.east, m.north));
            if !segmented && !matches!(task, Mode::Area | Mode::Points) {
                for corner in m.outline(size_m) {
                    extent.add(corner);
                }
            }
        }
        let extent = match task {
            Mode::Area => extent.pad(56.),
            Mode::Points => extent.pad(size_m * 0.55),
            _ => extent,
        };
        Some(Self {
            layers: Arc::new(layers),
            layer: 0,
            selected: 0,
            segmented,
            task,
            filters,
            indoor: false,
            size_m,
            extent,
        })
    }
    fn description(&self) -> String {
        let mut parts = vec![];
        let layer = &self.layers[self.layer];
        if let Some(tech) = layer.technology {
            parts.push(if self.task == Mode::Frequencies {
                tech.to_uppercase()
            } else {
                tech.to_owned()
            });
        }
        if layer.combined() {
            parts.push("Aspoň jedna sieť".to_owned());
        } else {
            let key = format!("{}/{}", layer.mcc, layer.mnc);
            let name = match (layer.mcc.parse(), layer.mnc.parse()) {
                (Ok(mcc), Ok(mnc)) => network((mcc, mnc)),
                _ => key.clone(),
            };
            parts.push(if name == key {
                key
            } else {
                format!("{name} ({key})")
            });
        }
        if self.task.is_coverage() {
            parts.push(
                if self.indoor {
                    "interiér"
                } else {
                    "exteriér"
                }
                .to_owned(),
            );
        }
        parts.join("  ·  ")
    }

    fn points(&self) -> &[Marker] {
        &self.layers[self.layer].points
    }

    fn current(&self) -> Marker {
        self.points()[self.selected]
    }

    fn choose_layer(&mut self, layer: usize) {
        let keep = self.current();
        self.layer = layer;
        self.selected = self
            .points()
            .binary_search_by_key(&keep.cell, |m| m.cell)
            .unwrap_or_else(|_| {
                let (mut best, mut selected) = (f64::INFINITY, 0);
                self.probes(|points| {
                    blood::map_closest(points, keep.east, keep.north, 0., &mut best, &mut selected)
                });
                selected as usize
            });
    }
    fn probes(&self, mut consume: impl FnMut(&mut [blood::MapProbe])) {
        let mut batch = [blood::MapProbe::default(); 256];
        for (i, chunk) in self.points().chunks(batch.len()).enumerate() {
            let start = i * batch.len();
            for (j, m) in chunk.iter().enumerate() {
                batch[j] = probe(start + j, (m.east, m.north), m.heading);
            }
            consume(&mut batch[..chunk.len()]);
        }
    }
}

mod outcome;
use outcome::Outcome;
impl Outcome {
    fn color(self, p: Palette) -> Hsla {
        match self {
            Self::Good => p.accent,
            Self::Partial => rgb(if p.dark { 0xffc167 } else { 0xab6106 }).into(),
            Self::Poor => rgb(if p.dark { 0xffac7b } else { 0xbf520f }).into(),
            Self::Gap => p.subtle,
            Self::Measured => rgb(if p.dark { 0x86b9ff } else { 0x336cad }).into(),
        }
    }
}

fn dot(window: &mut Window, at: Screen, radius: f32, color: Hsla, round: bool) {
    let r = px(radius);
    let bounds = Bounds::new(point(at.x - r, at.y - r), size(r * 2., r * 2.));
    window.paint_quad(fill(bounds, color).corner_radii(if round { r } else { r * 0.22 }));
}

impl Desktop {
    fn plot(&self) -> Option<&Plot> {
        self.result.as_ref()?.map.as_ref()
    }
    fn plot_mut(&mut self) -> Option<&mut Plot> {
        self.result.as_mut()?.map.as_mut()
    }
    fn same_import(&self, done: &Finished, cx: &App) -> bool {
        !self.loading
            && done.map_version.is_some()
            && self.map.inputs.as_ref().map_or_else(
                || self.map_inputs(cx) == done.map_inputs,
                |i| i == &done.map_inputs,
            )
            && self
                .map
                .raw
                .as_ref()
                .is_none_or(|raw| raw.version == done.map_version)
    }
    pub(super) fn open_map(&mut self, from: Page, cx: &mut Cx) {
        self.map.back = from;
        self.map.editing_style = false;
        self.map.camera.moved = false;
        if matches!(from, Page::Results | Page::Pdf) && self.restore_view(cx) {
            return;
        }
        let stage = if matches!(from, Page::Results | Page::Pdf) && self.plot().is_some() {
            Stage::Results
        } else {
            Stage::Raw
        };
        self.switch_stage(stage, cx);
    }
    pub(super) fn escape_map(&mut self, cx: &mut Cx) {
        if self.map.editing_style {
            self.map.editing_style = false;
            cx.notify();
        } else {
            self.close_map(cx);
        }
    }

    pub(super) fn close_map(&mut self, cx: &mut Cx) {
        if !self.cancel_time_pick(cx) {
            self.navigate(self.map.back, cx);
        }
    }
    fn switch_stage(&mut self, stage: Stage, cx: &mut Cx) {
        let keep_view = self.map.camera.moved
            && self.map.stage != stage
            && self
                .result
                .as_ref()
                .is_some_and(|r| self.same_import(r, cx));
        self.map.drag = None;
        self.map.preview.selected = None;
        self.map.stage = stage;
        self.map.selected_color = None;
        self.map.inspect_raw = stage == Stage::Raw;
        self.load_map_inputs(cx);
        if self.map.reader.is_none() {
            self.map.check_version(self.active.result.as_ref());
        }
        if !keep_view {
            self.fit_map();
        }
        cx.notify();
    }
    pub(super) fn fit_map(&mut self) {
        let mut bounds = Extent::default();
        if self.map.stage != Stage::Raw
            && let Some(plot) = self.plot()
        {
            bounds.include(plot.extent);
        }
        if self.map.stage != Stage::Results
            && let Some(raw) = &self.map.raw
        {
            bounds.include(raw.visible.extent);
        }
        let reference = self.can_reference();
        let square = self
            .map
            .preview
            .square
            .filter(|_| reference)
            .unwrap_or(f64::NAN);
        let grid = if reference && (!square.is_finite() || !bounds.valid()) {
            self.map.preview.extent().unwrap_or_default()
        } else {
            Extent::default()
        };
        let mut area = bounds.metric();
        blood::map_fit(
            &mut area,
            &grid.metric(),
            square,
            (self.map.stage == Stage::Raw).into(),
        );
        let bounds = Extent::from(area);
        self.map.camera = Camera::fit(bounds);
        self.map.drag = None;
    }
    fn selected_location(&self) -> Option<XY> {
        if let Some(cut) = &self.map.cut {
            return cut.focus(self.map.raw.as_ref()?);
        }
        if let Some(cell) = self.map.preview.selected {
            return Some(cell.projected());
        }
        if self.map.inspect_raw {
            let (_, p) = self.map.raw.as_ref()?.current()?;
            Some((p.east, p.north))
        } else {
            let m = self.plot()?.current();
            Some((m.east, m.north))
        }
    }
    fn reveal(&mut self) {
        if self.map.camera.moved
            && let Some(xy) = self.selected_location()
        {
            self.map.camera.center = xy;
        }
    }
    pub(super) fn map_zoom(&mut self, factor: f64, cx: &mut Cx) {
        let frame = self.map.frame.get();
        if factor > 1.
            && let Some(xy) = self.selected_location()
        {
            self.map.camera.center = xy;
        }
        self.map.camera.zoom_at(factor, frame.center(), frame);
        cx.notify();
    }
    pub(super) fn move_map_selection(&mut self, step: isize, cx: &mut Cx) {
        if let (Some(cut), Some(raw)) = (&mut self.map.cut, &self.map.raw) {
            cut.step(raw, step);
            cx.notify();
            return;
        }
        self.map.preview.selected = None;
        if self.map.inspect_raw {
            if let Some(raw) = &mut self.map.raw {
                raw.selected =
                    blood::map_move(raw.selected as u64, raw.visible.len as u64, step as i64)
                        as usize;
            }
        } else if let Some(plot) = self.plot_mut() {
            plot.selected = blood::map_move(
                plot.selected as u64,
                plot.points().len() as u64,
                step as i64,
            ) as usize;
        }
        self.reveal();
        cx.notify();
    }
    #[cfg(all(test, feature = "ui-tests"))]
    pub(super) fn tunnel_label(&self, name: &str) -> Option<Screen> {
        self.map
            .tunnel_labels
            .borrow()
            .iter()
            .find(|(_, t)| t.name == name)
            .map(|(r, _)| r.center())
    }

    #[cfg(all(test, feature = "ui-tests"))]
    pub(super) fn screen_at(&self, xy: XY) -> Screen {
        self.map.camera.view(self.map.frame.get()).screen(xy)
    }
    #[cfg(all(test, feature = "ui-tests"))]
    pub(super) fn map_position(&self, index: usize) -> Screen {
        let m = self.plot().unwrap().points()[index];
        self.screen_at((m.east, m.north))
    }
    fn pick_location(&mut self, point: Screen) {
        let view = self.map.camera.view(self.map.frame.get());
        if let Some(cut) = &mut self.map.cut {
            if let Some(raw) = &self.map.raw {
                let tunnel = if self.map.tunnels && cut.starting() {
                    self.map
                        .tunnel_labels
                        .borrow()
                        .iter()
                        .find(|(rect, _)| rect.contains(&point))
                        .map(|&(_, tunnel)| tunnel)
                        .or_else(|| tunnels::hit(view, point))
                } else {
                    None
                };
                cut.pick(raw, view, point, tunnel);
            }
            return;
        }
        let xy = view.world(point);
        // Prefer a nearer symbol. Consecutive clicks at an identical
        // location cycle all coincident rows, including the result marker.
        let style = self.map.style;
        let raw_stamp = style
            .raw
            .stamp(symbols::raw_radius(self.map.stage == Stage::Both), true);
        let result_stamp = self.plot().map_or(raw_stamp, |plot| {
            style.result_stamp(plot, plot.marker_radius(view.scale))
        });
        let reach = 15_f32
            .max(raw_stamp.hit_radius())
            .max(result_stamp.hit_radius());
        let current = if self.map.inspect_raw {
            self.map.raw.as_ref().map(|r| r.selected)
        } else {
            self.plot().map(|p| p.selected)
        };
        let mut pick = blood::MapChoice {
            x: xy.0,
            y: xy.1,
            sx: point.x.into(),
            sy: point.y.into(),
            inspect_raw: self.map.inspect_raw.into(),
            current: current.map_or(u64::MAX, |i| i as u64),
            chosen: u64::MAX,
            distance: reach,
            reach,
            ..Default::default()
        };
        let viewport = view.viewport();
        if self.map.stage != Stage::Results
            && let Some(raw) = &self.map.raw
        {
            let near = Extent { min: xy, max: xy }.pad(f64::from(reach + 1.) / view.scale);
            let symbol = raw_stamp.metric();
            raw.probes(near, |points| {
                blood::map_pick(points, &viewport, &symbol, 1, 0., 0, &mut pick)
            });
        }
        let mut cell = None;
        if self.map.stage != Stage::Raw
            && let Some(plot) = self.plot()
        {
            let size = if self.map.shapes && !plot.segmented {
                plot.size_m
            } else {
                0.
            };
            let stations = (plot.task == Mode::Points).into();
            let symbol = result_stamp.metric();
            plot.probes(|points| {
                blood::map_pick(points, &viewport, &symbol, 0, size, stations, &mut pick);
                for p in points.iter().filter(|p| p.cell != 0) {
                    let i = p.index as usize;
                    if p.cell == 1 || contains(xy, &plot.points()[i].outline(size)) {
                        cell = Some((false, i));
                    }
                }
            });
        } else if pick.chosen == u64::MAX
            && self.map.stage == Stage::Raw
            && let Some(size) = self.map.preview.square
            && size * view.scale >= reference::MIN_SPAN
            && let Some(raw) = &self.map.raw
        {
            let (mut best, mut i) = (f64::INFINITY, u64::MAX);
            raw.probes(Extent { min: xy, max: xy }.pad(size), |points| {
                blood::map_closest(points, xy.0, xy.1, size, &mut best, &mut i)
            });
            if i != u64::MAX {
                cell = Some((true, i as usize));
            }
        }
        let hit = (pick.chosen != u64::MAX).then_some((pick.raw != 0, pick.chosen as usize));
        if let Some((raw, i)) = hit.or(cell) {
            self.map.preview.selected = None;
            self.map.inspect_raw = raw;
            if raw {
                if let Some(r) = &mut self.map.raw {
                    r.selected = i;
                }
            } else if let Some(p) = self.plot_mut() {
                p.selected = i;
            }
        } else if self.can_reference()
            && let Some(grid) = &self.map.preview.grid
            && view.scale * 100. >= reference::MIN_SPAN
        {
            self.map.preview.selected = grid.at(xy);
        }
    }
}

impl Plot {
    pub(super) fn find_combined(&self, technology: &str) -> Option<usize> {
        self.layers
            .iter()
            .position(|l| l.combined() && l.technology == Some(technology))
    }

    pub(super) fn find_layer(&self, stats: &engine::CoverageStats) -> Option<usize> {
        self.layers.iter().position(|layer| {
            layer.technology == Some(&stats.technology)
                && layer.mcc == stats.mcc.to_string()
                && layer.mnc == stats.mnc.to_string()
        })
    }
}
impl Desktop {
    /// Pick the initial layer for the map editor. The PDF series itself is
    /// independent of the currently displayed network.
    pub(super) fn default_pdf_layer(&mut self, scope: engine::CoverageExport) {
        if self.page == Page::Map {
            return;
        }
        let Some(done) = &mut self.result else { return };
        if done.snapshot.is_some() || !done.task().is_coverage() {
            return;
        }
        let primary = done.config().coverage.technology.label();
        if let Some(plot) = &mut done.map
            && let Some(layer) = plot.layers.iter().position(|l| {
                l.technology == Some(primary)
                    && l.combined() == (scope != engine::CoverageExport::Operators)
            })
        {
            plot.choose_layer(layer);
        }
    }

    pub(super) fn set_indoor(&mut self, indoor: bool) {
        self.indoor = indoor;
        if let Some(plot) = self.plot_mut() {
            plot.indoor = indoor;
        }
    }
    pub(super) fn open_layer(&mut self, layer: usize, cx: &mut Cx) {
        if let Some(plot) = self.plot_mut()
            && layer < plot.layers.len()
        {
            plot.choose_layer(layer);
            if let Some(done) = &mut self.result {
                done.snapshot = None;
            }
            self.navigate(Page::Map, cx);
        }
    }
}

impl Desktop {
    pub(super) fn search_map(&mut self, w: &mut Window, cx: &mut Cx) {
        let term = value(&self.zone_search, cx);
        let Some(plot) = self.plot_mut() else {
            return;
        };
        let Ok(id) = term.parse::<i64>() else {
            self.flash("Zadajte celé číslo miesta podľa výsledného CSV.", cx);
            return;
        };
        let Ok(selected) = plot.points().binary_search_by_key(&(id, 0), |m| m.cell) else {
            self.flash(
                "Také číslo sa medzi výsledkami vybranej siete nenachádza.",
                cx,
            );
            return;
        };
        plot.selected = selected;
        let m = plot.current();
        self.map.preview.selected = None;
        self.map.inspect_raw = false;
        self.map.camera.center = (m.east, m.north);
        self.map.camera.moved = true;
        // The inspector owns the selection as users step between locations.
        // Keep only unsuccessful queries in the input for correction.
        self.zone_search
            .update(cx, |input, cx| input.set_value("", w, cx));
        self.message = None;
        cx.notify();
    }
}

//! Map viewer. The input preview and the immutable result of a completed
//! calculation are separate layers and share a single metric viewport.
use super::*;
use engine::{MapLayer, Marker, Reading, interval_fields};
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
                self.points()
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        let dist = |m: &Marker| (m.east - keep.east).hypot(m.north - keep.north);
                        dist(a).total_cmp(&dist(b))
                    })
                    .map_or(0, |(i, _)| i)
            });
    }

    fn hit(&self, m: Marker, xy: XY) -> bool {
        if self.segmented
            || (m.east - xy.0).abs() > self.size_m * 1.1
            || (m.north - xy.1).abs() > self.size_m * 1.1
        {
            return false;
        }
        if self.task == Mode::Points {
            (xy.0 - m.east).hypot(xy.1 - m.north) <= self.size_m / 2.
        } else {
            contains(xy, &m.outline(self.size_m))
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Good,
    Partial,
    Poor,
    Gap,
    Measured,
}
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
    fn of(reading: Reading, filters: bool, indoor: bool) -> Self {
        match reading {
            Reading::Generated => Self::Gap,
            Reading::Combined { measured: 0, .. } => Self::Gap,
            Reading::Combined {
                outside, inside, ..
            } => {
                if (if indoor { inside } else { outside }) > 0 {
                    Self::Good
                } else {
                    Self::Poor
                }
            }
            Reading::Indication { outside, inside }
            | Reading::Coverage {
                outside, inside, ..
            } => {
                if if indoor { inside } else { outside } {
                    Self::Good
                } else {
                    Self::Poor
                }
            }
            Reading::Signal { good: true, .. } => Self::Good,
            Reading::Signal { good: false, .. } => Self::Poor,
            Reading::Frequencies { .. } if !filters => Self::Measured,
            Reading::Frequencies { matching_bw: 0, .. } => Self::Poor,
            Reading::Frequencies {
                channels,
                matching_bw,
                ..
            } if channels == matching_bw => Self::Good,
            Reading::Frequencies { .. } => Self::Partial,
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
        if bounds.valid() {
            let min_span = if self.map.stage == Stage::Raw {
                100.
            } else {
                30.
            };
            bounds = bounds.pad((min_span - bounds.span()).max(0.) * 0.5);
        }
        if self.can_reference() {
            if let Some(size) = self.map.preview.square
                && bounds.valid()
            {
                bounds = bounds.pad(size);
            } else if let Some(grid) = self.map.preview.extent() {
                // Fit a small local definition, but do not lose a short
                // recording within a nationwide reference table.
                if bounds.valid() {
                    bounds = bounds.pad(100.);
                }
                let mut all = bounds;
                all.include(grid);
                if !bounds.valid() || all.span() <= bounds.span() * 1.75 {
                    bounds = all;
                }
            }
        }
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
                raw.selected = raw
                    .selected
                    .saturating_add_signed(step)
                    .min(raw.visible.len.saturating_sub(1));
            }
        } else if let Some(plot) = self.plot_mut() {
            plot.selected = plot
                .selected
                .saturating_add_signed(step)
                .min(plot.points().len() - 1);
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
        let mut distance = reach;
        let mut hits = vec![];
        let mut test = |location, heading, raw, i| {
            let at = view.screen(location);
            if !view.frame.contains(&at) {
                return;
            }
            let d = screen_distance(at, point);
            let stamp = if raw { raw_stamp } else { result_stamp };
            if d > reach || (d > 15. && !stamp.oriented(heading).contains(point - at)) {
                return;
            }
            if d + 0.01 < distance {
                hits.clear();
                distance = d;
            }
            if d <= distance + 0.01 {
                hits.push((raw, i));
            }
        };
        if self.map.stage != Stage::Results
            && let Some(raw) = &self.map.raw
        {
            let near = Extent { min: xy, max: xy }.pad(f64::from(reach + 1.) / view.scale);
            raw.visit(near, |i, p| test((p.east, p.north), p.heading, true, i));
        }
        let mut cell = None;
        if self.map.stage != Stage::Raw
            && let Some(plot) = self.plot()
        {
            for (i, &m) in plot.points().iter().enumerate() {
                test((m.east, m.north), m.heading, false, i);
                if self.map.shapes && plot.hit(m, xy) {
                    cell = Some((false, i));
                }
            }
        } else if hits.is_empty()
            && self.map.stage == Stage::Raw
            && let Some(size) = self.map.preview.square
            && size * view.scale >= reference::MIN_SPAN
            && let Some(raw) = &self.map.raw
        {
            // Within a preview square select the closest original reading.
            // An empty area never manufactures a processed value.
            let mut best = f64::INFINITY;
            raw.visit(Extent { min: xy, max: xy }.pad(size), |i, p| {
                let d = (p.east - xy.0).hypot(p.north - xy.1);
                if d < best && contains(xy, &p.outline(size)) {
                    best = d;
                    cell = Some((true, i));
                }
            });
        }
        let current = if self.map.inspect_raw {
            self.map.raw.as_ref().map(|r| (true, r.selected))
        } else {
            self.plot().map(|p| (false, p.selected))
        };
        let idx = hits
            .iter()
            .position(|h| Some(*h) == current)
            .map_or(0, |i| (i + 1) % hits.len());
        if let Some((raw, i)) = hits.get(idx).copied().or(cell) {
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

use super::*;

/// Clip before converting world coordinates to the f32 GPUI viewport.
/// In a close-up, a distant road vertex can be millions of pixels away.
pub(super) fn segment(clip: Extent, a: XY, b: XY) -> Option<(XY, XY)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let mut lo: f64 = 0.;
    let mut hi: f64 = 1.;
    for (p, q) in [
        (-dx, a.0 - clip.min.0),
        (dx, clip.max.0 - a.0),
        (-dy, a.1 - clip.min.1),
        (dy, clip.max.1 - a.1),
    ] {
        if p == 0. {
            if q < 0. {
                return None;
            }
        } else if p < 0. {
            lo = lo.max(q / p);
        } else {
            hi = hi.min(q / p);
        }
        if lo > hi {
            return None;
        }
    }
    let at = |t| (a.0 + dx * t, a.1 + dy * t);
    Some((at(lo), at(hi)))
}

pub(super) fn polygon(path: &mut Builder, corners: &[XY], view: View) -> bool {
    if corners.len() < 3 {
        return false;
    }
    let clip = view.extent().pad(7. / view.scale);
    if corners.iter().all(|&(x, y)| {
        (clip.min.0..=clip.max.0).contains(&x) && (clip.min.1..=clip.max.1).contains(&y)
    }) {
        path.move_to(view.screen(corners[0]));
        for &xy in &corners[1..] {
            path.line_to(view.screen(xy));
        }
        path.close();
        return true;
    }
    let mut shape = corners.to_vec();
    for (vertical, side, limit) in [
        (true, 1., clip.min.0),
        (true, -1., clip.max.0),
        (false, 1., clip.min.1),
        (false, -1., clip.max.1),
    ] {
        if shape.len() < 3 {
            return false;
        }
        let diff = |p: XY| side * ((if vertical { p.0 } else { p.1 }) - limit);
        if shape.iter().all(|&p| diff(p) >= 0.) {
            continue;
        }
        let mut a = *shape.last().unwrap();
        let mut next = Vec::with_capacity(shape.len() + 2);
        for b in shape {
            let (da, db) = (diff(a), diff(b));
            if (da >= 0.) != (db >= 0.) {
                let t = da / (da - db);
                next.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
            if db >= 0. {
                next.push(b)
            }
            a = b;
        }
        shape = next;
    }
    if shape.len() < 3 {
        return false;
    }
    path.move_to(view.screen(shape[0]));
    for &xy in &shape[1..] {
        path.line_to(view.screen(xy))
    }
    path.close();
    true
}

fn scale_bar(view: View, grid: bool, p: Palette, w: &mut Painter, style: Style) {
    let frame = view.frame;
    let s = view.scale;
    let target = 52. / s;
    let base = 10f64.powf(target.log10().floor());
    let step = [1., 2., 5., 10.]
        .into_iter()
        .map(|n| n * base)
        .find(|n| *n >= target)
        .unwrap_or(base);
    let interval = step * s;
    let (x, y) = view.center;
    if grid {
        for vertical in [true, false] {
            let length = f64::from(f32::from(if vertical {
                frame.size.width
            } else {
                frame.size.height
            }));
            let mut offset =
                (length / 2. + if vertical { -x * s } else { y * s }).rem_euclid(interval);
            while offset < length {
                let t = px(offset.round() as f32);
                let mut bounds = frame;
                if vertical {
                    bounds.origin.x += t;
                    bounds.size.width = px(1.);
                } else {
                    bounds.origin.y += t;
                    bounds.size.height = px(1.);
                }
                w.rect(bounds, style.ink(Key::Grid, p).opacity(0.72), 0.);
                offset += interval;
            }
        }
    }
    let scale = if step >= 1000. {
        format!("{} km", step / 1000.)
    } else if step >= 1. {
        format!("{step:.0} m")
    } else {
        format!("{step:.3} m").replace('.', ",")
    };
    let line = w.label(&scale, 11., true, p.subtle);
    let x = frame.left() + px(14.);
    let y = frame.bottom() - px(12.);
    let width = px(interval as f32);
    w.rect(
        Bounds::new(
            point(x - px(6.), y - px(10.)),
            size(width + line.width + px(20.), px(19.)),
        ),
        p.panel.opacity(0.94),
        5.,
    );
    for end in [x, x + width] {
        w.rect(
            Bounds::new(point(end, y - px(4.)), size(px(1.5), px(7.))),
            p.subtle,
            0.,
        );
    }
    w.rect(Bounds::new(point(x, y), size(width, px(1.5))), p.subtle, 0.);
    w.text(point(x + width + px(7.), y - px(8.)), 15., &line);
}

/// Sendable immutable view. Results and any matching raw fixes share their
/// backing arrays with the GUI. A new calculation owns a new snapshot.
#[derive(Clone)]
pub(in crate::desktop) struct Snapshot {
    camera: Camera,
    frame: Frame,
    palette: Palette,
    style: Style,
    label_widths: Option<Arc<canvas::Widths>>,
    caption_counts: Option<String>,
    raw: Option<Raw>,
    plot: Option<Plot>,
    inspect_raw: bool,
    grid: bool,
    names: bool,
    shapes: bool,
    signal: bool,
    reference: Option<reference::Outlines>,
    tunnels: bool,
}
#[path = "print.rs"]
mod print;
pub(in crate::desktop) use print::{PrintAtlas, PrintMaps};

impl Snapshot {
    fn draw_shapes(&self, plot: &Plot, view: View, p: Palette, w: &mut Painter) {
        let span = plot.size_m * view.scale;
        if !self.shapes || plot.segmented || span < 5. {
            return;
        }
        let clip = view.extent().pad(plot.size_m * 1.1);
        for (i, &m) in plot.points().iter().enumerate() {
            if m.east < clip.min.0
                || m.east > clip.max.0
                || m.north < clip.min.1
                || m.north > clip.max.1
            {
                continue;
            }
            let active = self.style.highlight
                && !self.inspect_raw
                && plot.selected == i
                && self.reference.as_ref().is_none_or(|r| r.selected.is_none());
            let outcome = Outcome::of(m.reading, plot.filters, plot.indoor);
            let color = self.style.outcome(outcome, p);
            let mut fill_path = w.medium().fill();
            let mut stroke = w.medium().stroke(
                f32::from(self.style.line) + if active { 1.1 } else { 0.1 },
                false,
            );
            let circle;
            let square;
            let corners: &[XY] = if plot.task == Mode::Points {
                let radius = plot.size_m * 0.5;
                circle = (0..80)
                    .map(|k| {
                        let (sin, cos) = (k as f64 * std::f64::consts::TAU / 80.).sin_cos();
                        (m.east + radius * cos, m.north + radius * sin)
                    })
                    .collect::<Vec<_>>();
                &circle
            } else {
                square = m.outline(plot.size_m);
                &square
            };
            if polygon(&mut fill_path, corners, view)
                && let Some(path) = fill_path.build()
            {
                let opacity = if matches!(
                    m.reading,
                    Reading::Generated | Reading::Combined { measured: 0, .. }
                ) {
                    6
                } else {
                    plot.fill_percent(view.scale, self.raw.is_none(), active)
                };
                let opacity = f32::from(self.style.opacity.unwrap_or(opacity)) * 0.01;
                if opacity > 0. {
                    w.paint_path(path, color.opacity(opacity))
                }
            }
            if polygon(&mut stroke, corners, view)
                && let Some(path) = stroke.build()
            {
                w.paint_path(path, color.opacity(if active { 1. } else { 0.7 }));
            }
        }
    }
    fn paint(
        &self,
        frame: Frame,
        w: &mut Painter,
        atlas: &mut basemap::Atlas,
        cut: Option<&time::Overlay>,
    ) -> tunnels::Labels {
        let p = self.palette;
        if frame.size.width < px(1.) || frame.size.height < px(1.) {
            return Vec::new();
        }
        let view = self.camera.view(frame);
        let tunnels = self.tunnels && tunnels::visible(view).next().is_some();
        let symbols = self.names.then(|| {
            let mut occupied = basemap::Symbols::new(frame);
            if tunnels {
                tunnels::reserve(view, &mut occupied);
            }
            if let Some(plot) = &self.plot {
                for marker in plot.points() {
                    occupied.mark(view.screen((marker.east, marker.north)));
                }
            }
            if let Some(raw) = &self.raw {
                raw.visit(view.extent(), |_, fix| {
                    occupied.mark(view.screen((fix.east, fix.north)))
                });
            }
            if let Some(cell) = self.reference.as_ref().and_then(|r| r.selected) {
                occupied.mark(view.screen(cell.projected()));
            }
            if let Some(cut) = cut {
                for (_, center) in cut.markers(view).into_iter().flatten() {
                    occupied.mark(center);
                }
            }
            occupied
        });
        atlas.paint(view, p, w);
        let labels = if tunnels {
            tunnels::paint(
                view,
                symbols.as_ref(),
                p,
                w,
                self.style.ink(Key::Tunnels, p),
            )
        } else {
            Vec::new()
        };
        if let Some(symbols) = &symbols {
            atlas.paint_labels(symbols, labels.iter().map(|(bounds, _)| *bounds), p, w);
        }
        if let Some(reference) = &self.reference {
            reference.draw(self.raw.as_ref(), view, p, w, self.style);
        }
        if let Some(plot) = &self.plot {
            self.draw_shapes(plot, view, p, w);
        }
        let mut selected = None;
        if let Some(plot) = &self.plot {
            let radius = plot.marker_radius(view.scale);
            let stamp = self.style.result_stamp(plot, radius);
            let full_cell = self.shapes
                && self.style.results.unchanged()
                && self.style.opacity.is_none()
                && self.raw.is_none()
                && plot.task == Mode::Area
                && (9.0..32.0).contains(&(view.scale * plot.size_m));
            for (i, m) in plot.points().iter().enumerate() {
                let at = view.screen((m.east, m.north));
                if !frame.contains(&at) {
                    continue;
                }
                let outcome = Outcome::of(m.reading, plot.filters, plot.indoor);
                let stamp = stamp.oriented(m.heading);
                let color = self.style.outcome(outcome, p);
                let mark = (self.style.marks || outcome == Outcome::Gap).then_some(outcome);
                if full_cell && outcome != Outcome::Gap {
                    stamp.mark(w, at, color, mark);
                } else {
                    stamp.draw(w, at, color, p, mark, false);
                }
                if !self.inspect_raw && plot.selected == i {
                    selected = Some((stamp, at, color, mark));
                }
            }
        }
        if let (Some(cut), Some(raw)) = (cut, &self.raw) {
            if let Painter::Screen(window, cx, _) = w {
                cut.paint(raw, view, p, window, cx)
            }
        } else if let Some(raw) = &self.raw {
            // Coalesce sub-pixel overdraw only for painting. Indexing and hit
            // testing always use the complete source, even at national scale.
            let mut seen = HashSet::new();
            let stamp = self.raw_stamp();
            raw.visit(view.extent(), |i, m| {
                let at = view.screen((m.east, m.north));
                let stamp = stamp.oriented(m.heading);
                let ink = if self.signal && self.plot.is_none() {
                    self.style.power(m.power, p)
                } else {
                    self.style.ink(Key::Raw, p)
                };
                if self.inspect_raw && raw.selected == i {
                    selected = Some((stamp, at, ink, None));
                }
                if raw.visible.len > 2500
                    && !seen.insert((
                        (f32::from(at.x - frame.left()) / 3.) as i32,
                        (f32::from(at.y - frame.top()) / 3.) as i32,
                    ))
                {
                    return;
                }
                stamp.draw(w, at, ink, p, None, false);
            });
        }
        if self.style.highlight
            && self.reference.as_ref().is_none_or(|r| r.selected.is_none())
            && let Some((stamp, at, ink, mark)) = selected
        {
            stamp.draw(w, at, ink, p, mark, true);
        }
        scale_bar(view, self.grid, p, w, self.style);
        labels
    }

    fn raw_stamp(&self) -> symbols::Stamp {
        self.style
            .raw
            .stamp(symbols::raw_radius(self.plot.is_some()), true)
    }
}

impl Desktop {
    fn map_snapshot(&self, p: Palette) -> Snapshot {
        let map = &self.map;
        Snapshot {
            camera: map.camera,
            frame: map.frame.get(),
            palette: p,
            label_widths: None,
            caption_counts: None,
            style: map.style,
            grid: map.grid,
            names: map.names,
            tunnels: map.tunnels,
            shapes: map.shapes,
            signal: map.signal,
            inspect_raw: map.inspect_raw,
            reference: (self.can_reference() && map.preview.enabled())
                .then(|| (&map.preview).into()),
            raw: map.raw.clone().filter(|_| map.stage != Stage::Results),
            plot: self.plot().filter(|_| map.stage != Stage::Raw).cloned(),
        }
    }

    pub(super) fn restore_view(&mut self, cx: &mut Cx) -> bool {
        let Some(done) = self.result.as_ref() else {
            return false;
        };
        let Some(view) = &done.snapshot else {
            return false;
        };
        if view.raw.is_some()
            && (!self.same_import(done, cx) || done.map_inputs.version() != done.map_version)
        {
            return false;
        }
        let view = view.clone();
        let inputs = done.map_inputs.clone();
        let map = &mut self.map;
        map.stage = match (view.plot.is_some(), view.raw.is_some()) {
            (true, true) => Stage::Both,
            (true, false) => Stage::Results,
            _ => Stage::Raw,
        };
        map.camera = view.camera;
        map.style = view.style;
        map.grid = view.grid;
        map.shapes = view.shapes;
        map.names = view.names;
        map.tunnels = view.tunnels;
        map.signal = view.signal;
        map.inspect_raw = view.inspect_raw;
        if let Some(raw) = view.raw {
            map.inputs = Some(inputs);
            map.raw = Some(raw);
            if let Some(reference) = view.reference {
                map.preview.square = reference.square;
                map.preview.grid = reference.grid;
                map.preview.selected = reference.selected;
            }
        }
        cx.notify();
        true
    }

    pub(in crate::desktop) fn remember_map(&mut self, cx: &App) {
        // CSV needs the viewed results layer only. Do not rely on a painted
        // frame or wait for the raw GPS overlay to finish loading. A generated
        // PDF preview and the time picker must never select a CSV preset.
        if self.map.cut.is_none()
            && self.map.stage != Stage::Raw
            && !self.reporting()
            && let Some(done) = &mut self.result
            && done.task().is_coverage()
            && let Some(plot) = &done.map
        {
            done.csv.suggested = Some(if plot.layers[plot.layer].combined() {
                engine::CoverageExport::AnyNetwork
            } else {
                engine::CoverageExport::Operators
            });
        }
        if self.map.cut.is_some()
            || (self.map.stage == Stage::Raw && !matches!(self.map.back, Page::Pdf | Page::Results))
            || self.plot().is_none()
            || self.map.reader.is_some()
            || (self.map.stage != Stage::Results
                && !self
                    .result
                    .as_ref()
                    .is_some_and(|r| self.same_import(r, cx)))
        {
            return;
        }
        let mut snapshot = self.map_snapshot(Palette::new(cx));
        snapshot.label_widths = Some(Arc::new(std::mem::take(
            &mut *self.map.label_widths.borrow_mut(),
        )));
        snapshot.caption_counts = Some(snapshot.counts());
        if snapshot.frame.size.width > px(1.)
            && snapshot.frame.size.height > px(1.)
            && (snapshot.plot.is_some() || snapshot.raw.as_ref().is_some_and(|r| r.visible.len > 0))
            && let Some(done) = &mut self.result
        {
            done.snapshot = Some(snapshot);
        }
    }

    pub(in crate::desktop) fn protocol_map(&self, p: Palette) -> Option<Snapshot> {
        let done = self.result.as_ref()?;
        let plot = done.map.as_ref()?;
        if let Some(saved) = &done.snapshot {
            let mut snapshot = saved.clone();
            if snapshot.plot.is_some() {
                snapshot.plot = Some(plot.clone())
            }
            return Some(snapshot);
        }
        let mut scene = self.map_snapshot(p);
        scene.frame = Bounds::new(point(px(0.), px(0.)), size(px(860.), px(474.)));
        scene.camera = Camera::fit(plot.extent.pad((30. - plot.extent.span()).max(0.) * 0.5));
        scene.plot = Some(plot.clone());
        scene.raw = None;
        scene.reference = None;
        scene.inspect_raw = false;
        scene.style.highlight = false;
        Some(scene)
    }

    pub(super) fn map_surface(&self, p: Palette, cx: &Cx) -> impl IntoElement {
        let map = &self.map;
        let frame = map.frame.clone();
        let scene = self.map_snapshot(p);
        let atlas = map.atlas.clone();
        let widths = map.label_widths.clone();
        let labels = map.tunnel_labels.clone();
        let cut = map
            .cut
            .as_ref()
            .zip(map.raw.as_ref())
            .map(|(cut, r)| cut.overlay(r));
        let count = scene.raw.as_ref().map_or(0, |raw| raw.visible.len)
            + scene.plot.as_ref().map_or(0, |plot| plot.points().len());
        let unit = match count {
            1 => "bod",
            2..=4 => "body",
            _ => "bodov",
        };
        div()
            .id("map-surface")
            .role(Role::Group)
            .aria_label(format!("Mapa meraní · {count} {unit}"))
            .relative()
            .overflow_hidden()
            .w_full()
            .flex_1()
            .min_h_0()
            .border_1()
            .border_color(p.line)
            .rounded(px(11.))
            .bg(p.panel)
            .cursor_pointer()
            .drag_over::<ExternalPaths>(move |v, _, _, _| v.border_color(p.accent))
            .on_drop(cx.listener(|app, paths: &ExternalPaths, w, cx| {
                if app.map.cut.is_none() {
                    app.add(List::Main, paths.paths().to_vec(), w, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, e: &MouseDownEvent, _, _| {
                    app.map.drag = Some(Drag {
                        start: e.position,
                        center: app.map.camera.center,
                        moved: false,
                    });
                }),
            )
            .on_mouse_move(cx.listener(|app, e: &MouseMoveEvent, _, cx| {
                if let Some(drag) = &mut app.map.drag
                    && e.dragging()
                    && (drag.moved || screen_distance(e.position, drag.start) > 3.)
                {
                    drag.moved = true;
                    app.map.camera.pan(*drag, e.position, app.map.frame.get());
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|app, e: &MouseUpEvent, _, cx| {
                    if app.map.drag.take().is_some_and(|d| !d.moved) {
                        app.pick_location(e.position);
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|app, _: &MouseUpEvent, _, _| app.map.drag = None),
            )
            .on_scroll(cx.listener(|app, e: &ScrollEvent, _, cx| {
                let step = match e.delta {
                    ScrollDelta::Pixels(v) => f32::from(v.y) / 180.,
                    ScrollDelta::Lines(v) => v.y / 3.,
                };
                if step != 0. {
                    app.map.camera.zoom_at(
                        2f64.powf(f64::from(step.clamp(-2., 2.))),
                        e.position,
                        app.map.frame.get(),
                    );
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_pinch(cx.listener(|app, e: &PinchEvent, _, cx| {
                app.map.camera.zoom_at(
                    f64::from(1. + e.delta).clamp(0.25, 4.),
                    e.position,
                    app.map.frame.get(),
                );
                cx.stop_propagation();
                cx.notify();
            }))
            .child(
                gpui_canvas(
                    move |bounds, _, _| frame.set(bounds),
                    move |bounds, _, w, cx| {
                        let mut widths = widths.borrow_mut();
                        widths.clear();
                        let mut painter = Painter::Screen(w, cx, Some(&mut widths));
                        *labels.borrow_mut() = scene.paint(
                            bounds,
                            &mut painter,
                            &mut atlas.borrow_mut(),
                            cut.as_ref(),
                        );
                    },
                )
                .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .top_2()
                    .right_2()
                    .child(tag("↑  S", false, p)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(3.))
                    .right_1()
                    .child(basemap::credit(p)),
            )
            .test_support()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roads_crossing_a_closeup_are_clipped_before_painting() {
        let rect = Extent {
            min: (-1., -1.),
            max: (2., 2.),
        };
        assert_eq!(
            segment(rect, (-10000., 0.), (10000., 0.)),
            Some(((-1., 0.), (2., 0.)))
        );
        assert_eq!(segment(rect, (0., -50.), (0., -2.)), None);
        assert_eq!(segment(rect, (-2., 3.), (2., 3.)), None);
        assert_eq!(
            segment(rect, (0., 0.), (1., 1.)),
            Some(((0., 0.), (1., 1.)))
        );
    }
}

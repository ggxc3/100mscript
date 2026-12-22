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

pub(super) fn polygon(path: &mut PathBuilder, corners: &[XY], view: View) -> bool {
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

fn scale_bar(view: View, grid: bool, p: Palette, window: &mut Window, cx: &mut App) {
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
                window.paint_quad(fill(bounds, p.line.opacity(0.72)));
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
    let mut style = window.text_style();
    style.color = p.subtle;
    style.font_weight = FontWeight::SEMIBOLD;
    let run = style.to_run(scale.len());
    let line = window
        .text_system()
        .shape_line(scale.into(), px(11.), &[run], None);
    let x = frame.left() + px(14.);
    let y = frame.bottom() - px(12.);
    let width = px(interval as f32);
    window.paint_quad(
        fill(
            Bounds::new(
                point(x - px(6.), y - px(10.)),
                size(width + line.width + px(20.), px(19.)),
            ),
            p.panel.opacity(0.94),
        )
        .corner_radii(px(5.)),
    );
    for end in [x, x + width] {
        window.paint_quad(fill(
            Bounds::new(point(end, y - px(4.)), size(px(1.5), px(7.))),
            p.subtle,
        ));
    }
    window.paint_quad(fill(
        Bounds::new(point(x, y), size(width, px(1.5))),
        p.subtle,
    ));
    let _ = line.paint(
        point(x + width + px(7.), y - px(8.)),
        px(15.),
        gpui_kit::TextAlign::Left,
        None,
        window,
        cx,
    );
}

// These are only display colours for measured signal strength. No calculation
// thresholds are applied to an unfiltered input.
pub(super) fn power_color(power: Option<f32>, p: Palette) -> Hsla {
    let (light, dark) = match power {
        Some(n) if n >= -90. => (0x08538b, 0x71ddff),
        Some(n) if n >= -105. => (0x1e90bb, 0x489fd4),
        Some(n) if n >= -120. => (0x8c61b2, 0xbc93eb),
        Some(_) => (0xb45b12, 0xffb565),
        None => return p.subtle,
    };
    rgb(if p.dark { dark } else { light }).into()
}

struct Scene {
    camera: Camera,
    raw: Option<Raw>,
    cut: Option<time::Overlay>,
    plot: Option<Plot>,
    inspect_raw: bool,
    grid: bool,
    names: bool,
    shapes: bool,
    signal: bool,
    reference: Option<reference::Outlines>,
    atlas: Option<Rc<RefCell<basemap::Atlas>>>,
    online: Option<freemap::Picture>,
    tunnels: bool,
    tunnel_labels: Rc<RefCell<tunnels::Labels>>,
}
impl Scene {
    fn draw_shapes(&self, plot: &Plot, view: View, p: Palette, w: &mut Window) {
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
            let active = !self.inspect_raw
                && plot.selected == i
                && self.reference.as_ref().is_none_or(|r| r.selected.is_none());
            let color = Outcome::of(m.reading, plot.filters, plot.indoor).color(p);
            let mut fill_path = PathBuilder::fill();
            let mut stroke = PathBuilder::stroke(px(if active { 2.1 } else { 1.1 }));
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
                && let Ok(path) = fill_path.build()
            {
                let opacity = if matches!(m.reading, Reading::Generated) {
                    0.06
                } else if plot.task == Mode::Area && self.raw.is_none() && span < 135. {
                    // Keep the streets and buildings visible below the
                    // comparison layer. Use a stronger colour at town scale.
                    if self.atlas.is_some() && span >= 32. {
                        if active { 0.34 } else { 0.21 }
                    } else if active {
                        0.94
                    } else {
                        0.74
                    }
                } else if active {
                    0.22
                } else {
                    0.13
                };
                w.paint_path(path, color.opacity(opacity));
            }
            if polygon(&mut stroke, corners, view)
                && let Ok(path) = stroke.build()
            {
                w.paint_path(path, color.opacity(if active { 1. } else { 0.7 }));
            }
        }
    }
    fn paint(&self, frame: Frame, p: Palette, w: &mut Window, cx: &mut App) {
        if frame.size.width < px(1.) || frame.size.height < px(1.) {
            return;
        }
        let view = self.camera.view(frame);
        let offline =
            self.atlas.is_some() && !self.online.as_ref().is_some_and(|pic| pic.covers(view));
        let tunnels = self.tunnels && tunnels::visible(view).next().is_some();
        let symbols = (self.names && (offline || tunnels)).then(|| {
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
            if let Some(cut) = &self.cut {
                for (_, center) in cut.markers(view).into_iter().flatten() {
                    occupied.mark(center);
                }
            }
            occupied
        });
        if offline && let Some(atlas) = &self.atlas {
            atlas.borrow_mut().paint(view, symbols.as_ref(), p, w, cx);
        }
        if let Some(pic) = &self.online
            && !pic.paint(view, w, p)
            && !offline
            && let Some(atlas) = &self.atlas
        {
            // A GPU texture allocation can also fail on older hardware.
            atlas.borrow_mut().paint(view, symbols.as_ref(), p, w, cx);
        }
        *self.tunnel_labels.borrow_mut() = if tunnels {
            tunnels::paint(view, symbols.as_ref(), p, w, cx)
        } else {
            Vec::new()
        };
        if let Some(reference) = &self.reference {
            reference.draw(self.raw.as_ref(), view, p, w);
        }
        if let Some(plot) = &self.plot {
            self.draw_shapes(plot, view, p, w);
        }
        let mut selected = None;
        if let Some(plot) = &self.plot {
            let radius = (view.scale * plot.size_m * 0.32).clamp(2.2, 6.) as f32;
            let round = plot.segmented || plot.task == Mode::Points;
            for (i, m) in plot.points().iter().enumerate() {
                let at = view.screen((m.east, m.north));
                if !frame.contains(&at) {
                    continue;
                }
                let color = Outcome::of(m.reading, plot.filters, plot.indoor).color(p);
                let gap = matches!(m.reading, Reading::Generated);
                let full_cell = self.shapes
                    && self.raw.is_none()
                    && plot.task == Mode::Area
                    && (9.0..if self.atlas.is_some() { 32.0 } else { 135.0 })
                        .contains(&(view.scale * plot.size_m));
                if !full_cell {
                    dot(w, at, radius + 1., p.bg, round);
                    dot(w, at, radius, color, round);
                }
                if gap {
                    if full_cell {
                        dot(w, at, 4., color, false);
                    }
                    dot(w, at, radius * 0.56, p.panel, round);
                } else if radius >= 3.3 || full_cell {
                    let mark = Hsla::from(rgb(if p.dark { 0x172b28 } else { 0xffffff }));
                    match Outcome::of(m.reading, plot.filters, plot.indoor) {
                        Outcome::Good => dot(w, at, 1.8, mark, true),
                        Outcome::Poor => w.paint_quad(fill(
                            Bounds::new(
                                point(at.x - px(3.), at.y - px(0.9)),
                                size(px(6.), px(1.8)),
                            ),
                            mark,
                        )),
                        _ => {}
                    }
                }
                if !self.inspect_raw
                    && plot.selected == i
                    && self.reference.as_ref().is_none_or(|r| r.selected.is_none())
                {
                    selected = Some((at, color, gap));
                }
            }
        }
        if let (Some(cut), Some(raw)) = (&self.cut, &self.raw) {
            cut.paint(raw, view, p, w, cx);
        } else if let Some(raw) = &self.raw {
            // Coalesce sub-pixel overdraw only for painting. Indexing and hit
            // testing always use the complete source, even at national scale.
            let mut seen = HashSet::new();
            let color = |power| {
                if self.signal && self.plot.is_none() {
                    power_color(power, p)
                } else {
                    Outcome::Measured.color(p)
                }
            };
            let radius = if self.plot.is_some() { 3. } else { 4. };
            raw.visit(view.extent(), |i, m| {
                let at = view.screen((m.east, m.north));
                let ink = color(m.power);
                if self.inspect_raw
                    && raw.selected == i
                    && self.reference.as_ref().is_none_or(|r| r.selected.is_none())
                {
                    selected = Some((at, ink, false));
                }
                if raw.visible.len > 2500
                    && !seen.insert(((f32::from(at.x) / 3.) as i32, (f32::from(at.y) / 3.) as i32))
                {
                    return;
                }
                dot(w, at, radius + 1., p.bg, true);
                dot(w, at, radius, ink, true);
            });
        }
        if let Some((at, color, gap)) = selected {
            for (r, ink) in [(10., p.ink), (8., p.bg), (5., color)] {
                dot(w, at, r, ink, true)
            }
            if gap {
                dot(w, at, 2.7, p.bg, true)
            }
        }
        scale_bar(view, self.grid, p, w, cx);
    }
}

impl Desktop {
    pub(super) fn map_surface(&self, p: Palette, cx: &Cx) -> impl IntoElement {
        let map = &self.map;
        let frame = map.frame.clone();
        let online = map.base.online();
        let request = online
            .filter(|_| map.reader.is_none() && !self.loading)
            .map(|layer| layer.on_layout(map.camera, cx));
        let scene = Scene {
            camera: map.camera,
            cut: map
                .cut
                .as_ref()
                .zip(map.raw.as_ref())
                .map(|(cut, r)| cut.overlay(r)),
            grid: map.grid,
            names: map.names || online.is_some(),
            tunnels: map.tunnels && !matches!(map.base, Base::Hidden),
            tunnel_labels: map.tunnel_labels.clone(),
            shapes: map.shapes,
            signal: map.signal,
            inspect_raw: map.inspect_raw,
            reference: (self.can_reference() && map.preview.enabled())
                .then(|| (&map.preview).into()),
            atlas: (!matches!(map.base, Base::Hidden)).then(|| map.atlas.clone()),
            online: online.and_then(|layer| layer.picture.clone()),
            raw: map.raw.clone().filter(|_| map.stage != Stage::Results),
            plot: self.plot().filter(|_| map.stage != Stage::Raw).cloned(),
        };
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
                canvas(
                    move |bounds, w, cx| {
                        frame.set(bounds);
                        if let Some(request) = request {
                            request(bounds, w, cx);
                        }
                    },
                    move |bounds, _, w, cx| scene.paint(bounds, p, w, cx),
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
            .when(!matches!(map.base, Base::Hidden), |v| {
                v.child(
                    div()
                        .absolute()
                        .bottom(px(3.))
                        .right_1()
                        .child(map.base.credit(p)),
                )
            })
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

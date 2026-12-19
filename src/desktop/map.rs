//! Offline map of exported areas. The plot uses metre coordinates directly,
//! with one colour per outcome and no invented line across missing fixes.
use super::*;
use engine::{MapLayer, Marker, Reading, local_fields};
use gpui_kit::{
    Bounds, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role,
    TestSupportExt, canvas, fill, point, size,
};
use std::{cell::Cell, rc::Rc};

type Screen = Point<Pixels>;
type Frame = Bounds<Pixels>;
const MAX_ZOOM: u8 = 10;
const PAD: f64 = 26.;

#[derive(Clone, Copy)]
struct Camera {
    min: (f64, f64),
    max: (f64, f64),
    center: (f64, f64),
    step: u8,
    size_m: f64,
}

impl Camera {
    fn fit(layers: &[MapLayer], size_m: f64) -> Self {
        let mut min = (f64::INFINITY, f64::INFINITY);
        let mut max = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for m in layers.iter().flat_map(|l| &l.points) {
            min.0 = min.0.min(m.east);
            min.1 = min.1.min(m.north);
            max.0 = max.0.max(m.east);
            max.1 = max.1.max(m.north);
        }
        Self {
            min,
            max,
            center: ((min.0 + max.0) / 2., (min.1 + max.1) / 2.),
            step: 0,
            size_m,
        }
    }

    fn scale(&self, frame: Frame) -> f64 {
        let axis = |width: Pixels, length: f64| {
            (f64::from(f32::from(width)) - 2. * PAD).max(1.) / length.max(self.size_m).max(0.01)
        };
        let x = axis(frame.size.width, self.max.0 - self.min.0);
        let y = axis(frame.size.height, self.max.1 - self.min.1);
        x.min(y) * f64::from(1u32 << self.step)
    }

    fn focus(&mut self, m: Marker) {
        self.center = (m.east, m.north);
    }

    fn reset(&mut self) {
        self.step = 0;
        self.center = (
            (self.min.0 + self.max.0) / 2.,
            (self.min.1 + self.max.1) / 2.,
        );
    }

    fn pan(&mut self, drag: Drag, now: Screen, frame: Frame) {
        let s = self.scale(frame);
        self.center.0 = (drag.center.0 - f64::from(f32::from(now.x - drag.start.x)) / s)
            .clamp(self.min.0, self.max.0);
        self.center.1 = (drag.center.1 + f64::from(f32::from(now.y - drag.start.y)) / s)
            .clamp(self.min.1, self.max.1);
    }

    fn project(&self, frame: Frame) -> impl Fn(&Marker) -> Screen + use<> {
        let scale = self.scale(frame);
        let origin = frame.center();
        let (x, y) = self.center;
        move |m| {
            point(
                origin.x + px(((m.east - x) * scale) as f32),
                origin.y - px(((m.north - y) * scale) as f32),
            )
        }
    }
}

#[derive(Clone, Copy)]
struct Drag {
    start: Screen,
    center: (f64, f64),
    moved: bool,
}

pub(super) struct Plot {
    layers: Arc<Vec<MapLayer>>,
    selected: usize,
    layer: usize,
    segmented: bool,
    filters: bool,
    indoor: bool,
    camera: Camera,
    frame: Rc<Cell<Frame>>,
    drag: Option<Drag>,
}

impl Plot {
    pub fn new(layers: Vec<MapLayer>, segmented: bool, size_m: f64, filters: bool) -> Option<Self> {
        if layers.is_empty() {
            return None;
        }
        let camera = Camera::fit(&layers, size_m);
        Some(Self {
            layers: Arc::new(layers),
            layer: 0,
            selected: 0,
            segmented,
            filters,
            indoor: false,
            camera,
            frame: Default::default(),
            drag: None,
        })
    }

    fn points(&self) -> &[Marker] {
        &self.layers[self.layer].points
    }

    fn current(&self) -> Marker {
        self.points()[self.selected]
    }

    #[cfg(all(test, feature = "ui-tests"))]
    pub(super) fn screen_position(&self, index: usize) -> Screen {
        self.camera.project(self.frame.get())(&self.points()[index])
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
        self.reveal();
    }

    fn reveal(&mut self) {
        if self.camera.step != 0 {
            self.camera.focus(self.current())
        }
    }

    fn zoom(&mut self, by: i8) {
        self.camera.step = self.camera.step.saturating_add_signed(by).min(MAX_ZOOM);
        if self.camera.step == 0 {
            self.camera.reset();
        } else {
            self.reveal();
        }
    }

    fn pick(&mut self, position: Screen) {
        let frame = self.frame.get();
        let project = self.camera.project(frame);
        let mut distance = 15.;
        let mut selected = self.selected;
        for (i, marker) in self.points().iter().enumerate() {
            let at = project(marker);
            if !frame.contains(&at) {
                continue;
            }
            let d = f32::from(at.x - position.x).hypot(f32::from(at.y - position.y));
            if d < distance {
                distance = d;
                selected = i;
            }
        }
        self.selected = selected;
    }
}

#[derive(Clone, Copy)]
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
            Self::Poor => p.error,
            Self::Gap => p.subtle,
            Self::Measured => rgb(if p.dark { 0x86b9ff } else { 0x336cad }).into(),
        }
    }
    fn of(reading: Reading, filters: bool, indoor: bool) -> Self {
        match reading {
            Reading::Generated => Self::Gap,
            Reading::Coverage {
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

struct Scene {
    layers: Arc<Vec<MapLayer>>,
    layer: usize,
    camera: Camera,
    filters: bool,
    indoor: bool,
    selected: usize,
    segmented: bool,
}

impl Scene {
    fn paint(&self, frame: Frame, p: Palette, window: &mut Window, cx: &mut App) {
        let project = self.camera.project(frame);
        let radius = (self.camera.scale(frame) * self.camera.size_m * 0.4).clamp(2.1, 6.) as f32;
        // A metric graticule moves with the data, including at high zoom.
        let s = self.camera.scale(frame);
        let target = 52. / s;
        let base = 10f64.powf(target.log10().floor());
        let step = [1., 2., 5., 10.]
            .into_iter()
            .map(|n| n * base)
            .find(|n| *n >= target)
            .unwrap_or(base);
        let interval = step * s;
        let (x, y) = self.camera.center;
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
        let points = &self.layers[self.layer].points;
        for m in points {
            let at = project(m);
            if !frame.contains(&at) {
                continue;
            }
            let color = Outcome::of(m.reading, self.filters, self.indoor).color(p);
            dot(window, at, radius, color, self.segmented);
            if m.reading == Reading::Generated {
                dot(window, at, radius * 0.55, p.panel, self.segmented);
            }
        }
        let mark = &points[self.selected];
        let at = project(mark);
        if frame.contains(&at) {
            for (r, color) in [
                (10., p.ink),
                (8., p.bg),
                (
                    5.,
                    Outcome::of(mark.reading, self.filters, self.indoor).color(p),
                ),
            ] {
                dot(window, at, r, color, true)
            }
        }
    }
}

fn legend(plot: &Plot, p: Palette) -> Div {
    use Outcome::*;
    let entries: &[(Outcome, &str)] =
        if !matches!(plot.current().reading, Reading::Frequencies { .. }) {
            &[(Good, "Vyhovuje"), (Poor, "Nevyhovuje"), (Gap, "Doplnené")]
        } else if plot.filters {
            &[
                (Good, "Zhoda BW na všetkých frekvenciách"),
                (Partial, "Čiastočná zhoda"),
                (Poor, "Bez zhody BW"),
            ]
        } else {
            &[(Measured, "Merania bez kontroly filtrov")]
        };
    let mut list = row().gap_4().flex_wrap();
    for &(outcome, text) in entries {
        let color = outcome.color(p);
        list = list.child(
            row()
                .gap_2()
                .child(
                    div()
                        .size(px(9.))
                        .rounded_full()
                        .bg(color)
                        .when(matches!(outcome, Gap), |v| {
                            v.bg(p.bg).border_2().border_color(color)
                        }),
                )
                .child(note(text, p)),
        );
    }
    list
}

fn describe(m: Marker, plot: &Plot) -> (String, String) {
    match m.reading {
        Reading::Signal { rsrp, sinr, good } => {
            let quality = sinr
                .map(|q| format!("    SINR  {q:.2} dB"))
                .unwrap_or_default();
            (
                if good { "Vyhovuje" } else { "Nevyhovuje" }.into(),
                format!("RSRP  {rsrp:.2} dBm{quality}"),
            )
        }
        Reading::Coverage {
            power,
            sinr,
            outside,
            inside,
            lte,
        } => {
            let title = if plot.layers[plot.layer].technology == Some("GSM") {
                "Výkon"
            } else {
                "RSRP"
            };
            let good = if plot.indoor { inside } else { outside };
            let quality = sinr
                .map(|q| format!(" · SINR {q:.2} dB"))
                .unwrap_or_default();
            let anchor = match lte.map(|(a, b)| if plot.indoor { b } else { a }) {
                Some(true) => " · LTE áno",
                Some(false) => " · LTE nevyhovuje",
                None => "",
            };
            (
                (if good { "Vyhovuje" } else { "Nevyhovuje" }).to_owned(),
                format!("{title} {power:.2} dBm{quality}{anchor}"),
            )
        }
        Reading::Generated => (
            "Doplnené".into(),
            "V tomto mieste chýba meranie operátora.".into(),
        ),
        Reading::Frequencies {
            strongest,
            channels,
            matching,
            matching_bw,
        } => (
            if plot.filters {
                format!("Zhoda BW  {matching_bw} / {channels}")
            } else {
                format!("Frekvencie  {channels}")
            },
            if plot.filters {
                format!(
                    "Zhoda v strede  {matching} / {channels}    ·    Max. RSRP  {strongest:.2} dBm"
                )
            } else {
                format!("Max. RSRP  {strongest:.2} dBm    ·    Filtre vypnuté")
            },
        ),
    }
}

impl Desktop {
    fn plot_mut(&mut self) -> Option<&mut Plot> {
        self.result.as_mut()?.map.as_mut()
    }

    pub(super) fn move_map_selection(&mut self, step: isize, cx: &mut Cx) {
        if let Some(plot) = self.plot_mut() {
            plot.selected = plot
                .selected
                .saturating_add_signed(step)
                .min(plot.points().len() - 1);
            plot.reveal();
            cx.notify();
        }
    }

    fn map_surface(&self, plot: &Plot, p: Palette, cx: &Cx) -> impl IntoElement {
        let frame = plot.frame.clone();
        let scene = Scene {
            layers: plot.layers.clone(),
            layer: plot.layer,
            camera: plot.camera,
            filters: plot.filters,
            indoor: plot.indoor,
            selected: plot.selected,
            segmented: plot.segmented,
        };
        div()
            .id("map-surface")
            .role(Role::Group)
            .aria_label(format!("Mapa meraní · {} bodov", plot.points().len()))
            .relative()
            .overflow_hidden()
            .w_full()
            .h(px(if self.compact { 223. } else { 321. }))
            .flex_shrink_0()
            .border_1()
            .border_color(p.line)
            .rounded(px(11.))
            .bg(p.panel)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, e: &MouseDownEvent, _, _| {
                    if let Some(plot) = app.plot_mut() {
                        plot.drag = Some(Drag {
                            start: e.position,
                            center: plot.camera.center,
                            moved: false,
                        });
                    }
                }),
            )
            .on_mouse_move(cx.listener(|app, e: &MouseMoveEvent, _, cx| {
                if let Some(plot) = app.plot_mut()
                    && let Some(drag) = &mut plot.drag
                    && plot.camera.step > 0
                    && e.dragging()
                    && (drag.moved
                        || f32::from(e.position.x - drag.start.x)
                            .hypot(f32::from(e.position.y - drag.start.y))
                            > 3.)
                {
                    drag.moved = true;
                    plot.camera.pan(*drag, e.position, plot.frame.get());
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|app, e: &MouseUpEvent, _, cx| {
                    if let Some(plot) = app.plot_mut()
                        && plot.drag.take().is_some_and(|d| !d.moved)
                    {
                        plot.pick(e.position);
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|app, _: &MouseUpEvent, _, _| {
                    if let Some(plot) = app.plot_mut() {
                        plot.drag = None;
                    }
                }),
            )
            .child(
                canvas(
                    move |bounds, _, _| frame.set(bounds),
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
            .test_support()
    }

    fn map_info(&self, plot: &Plot, p: Palette, cx: &Cx) -> Div {
        let m = plot.current();
        let (lat, lon) = m.coordinates();
        let gps = format!("{lat}, {lon}");
        let at = if plot.segmented {
            let group = self
                .result
                .as_ref()
                .and_then(|r| r.summary.diagnostics.as_ref())
                .filter(|d| d.route_starts.len() > 1)
                .and_then(|d| d.route_segment(m.cell.0 as u64));
            let distance =
                group.map_or(m.cell.0 as u64, |(_, local)| local) as f64 * plot.camera.size_m;
            let unit = if distance >= 1000. {
                format!("{:.2} km", distance / 1000.)
            } else {
                format!("{distance:.1} m")
            };
            let prefix = group.map_or_else(String::new, |(route, _)| format!("Trasa {route}  ·  "));
            format!("{prefix}Úsek {}  ·  {}", m.cell.0, unit.replace('.', ","))
        } else {
            match self.result.as_ref().map(|r| r.task) {
                Some(Mode::Area) => format!("Zóna ID {}", m.cell.0),
                Some(Mode::Points) => format!("Stanovište {}", m.cell.0),
                _ => format!("Zóna {} × {}", m.cell.0, m.cell.1),
            }
        };
        let (status, data) = describe(m, plot);
        let color = Outcome::of(m.reading, plot.filters, plot.indoor).color(p);
        let navigate = |delta, glyph, hint: &'static str| {
            tool(if delta < 0 { "map-prev" } else { "map-next" }, glyph, hint)
                .small()
                .disabled(if delta < 0 {
                    plot.selected == 0
                } else {
                    plot.selected + 1 == plot.points().len()
                })
                .on_click(cx.listener(move |a, _, _, cx| a.move_map_selection(delta, cx)))
        };
        panel(p)
            .gap_1()
            .px_3()
            .py_2()
            .child(
                row()
                    .gap_2()
                    .child(label(at.clone()).truncate())
                    .child(spring())
                    .child(note(
                        format!("{} / {}", plot.selected + 1, plot.points().len()),
                        p,
                    ))
                    .child(navigate(-1, Glyph::ChevronLeft, "Predchádzajúci bod"))
                    .child(navigate(1, Glyph::ChevronRight, "Nasledujúci bod")),
            )
            .child(
                row()
                    .gap_3()
                    .id("map-reading")
                    .role(Role::Group)
                    .aria_label(format!("{at} · {status} · {data}"))
                    .child(label(status).text_color(color))
                    .child(note(data, p))
                    .test_support(),
            )
            .child(
                row()
                    .gap_2()
                    .child(note(gps.clone(), p).font_family(cx.theme().mono_font_family.clone()))
                    .child(
                        tool("map-copy", Glyph::Copy, "Skopírovať GPS súradnice")
                            .small()
                            .on_click(cx.listener(move |app, _, _, cx| {
                                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                    gps.clone(),
                                ));
                                app.flash("GPS súradnice skopírované.", cx)
                            })),
                    ),
            )
    }

    pub(super) fn map_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let Some(plot) = self.result.as_ref().and_then(|r| r.map.as_ref()) else {
            return col().child(note("Mapa sa zobrazí po spracovaní meraní s GPS.", p));
        };
        let done = self.result.as_ref().unwrap();
        let mut layers = row().gap_2().flex_wrap();
        for (i, layer) in plot.layers.iter().enumerate() {
            let id = format!("{} / {}", layer.mcc, layer.mnc);
            let name = match layer.technology {
                Some(t) => format!("{}  ·  {id}", t.to_uppercase()),
                None => id,
            };
            let active = plot.layer == i;
            let button = Button::new(("map-layer", i))
                .small()
                .label(name.clone())
                .accessibility_label(name)
                .on_click(cx.listener(move |a, _, _, cx| {
                    if let Some(plot) = a.plot_mut() {
                        plot.choose_layer(i);
                        cx.notify();
                    }
                }));
            layers = layers.child(if active {
                button.primary()
            } else {
                button.outline()
            });
        }
        let zoom = |by, glyph, hint: &'static str| {
            tool(
                if by > 0 {
                    "map-zoom-in"
                } else {
                    "map-zoom-out"
                },
                glyph,
                hint,
            )
            .small()
            .disabled(if by > 0 {
                plot.camera.step == MAX_ZOOM
            } else {
                plot.camera.step == 0
            })
            .on_click(cx.listener(move |app, _, _, cx| {
                if let Some(plot) = app.plot_mut() {
                    plot.zoom(by);
                    cx.notify();
                }
            }))
        };
        col()
            .gap(px(if self.compact { 8. } else { 13. }))
            .child(
                row()
                    .gap_2()
                    .child(
                        action("map-back", Glyph::ArrowLeft, "Výsledky")
                            .small()
                            .ghost()
                            .on_click(cx.listener(|a, _, _, cx| a.navigate(Page::Results, cx))),
                    )
                    .child(heading(if plot.segmented {
                        "Mapa úsekov"
                    } else if done.task == Mode::Points {
                        "Mapa stanovíšť"
                    } else {
                        "Mapa zón"
                    }))
                    .child(spring())
                    .child(zoom(-1, Glyph::Minus, "Oddialiť"))
                    .child(tag(format!("{}×", 1u32 << plot.camera.step), false, p))
                    .child(zoom(1, Glyph::Plus, "Priblížiť vybraný bod"))
                    .child(
                        tool("map-fit", Glyph::Maximize, "Zobraziť celú trasu")
                            .small()
                            .on_click(cx.listener(|a, _, _, cx| {
                                if let Some(plot) = a.plot_mut() {
                                    plot.camera.reset();
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .child(layers)
            .child(self.map_surface(plot, p, cx))
            .child(row().gap_2().flex_wrap().child(legend(plot, p)).when(
                done.task.is_coverage(),
                |v| {
                    v.child(spring()).child(
                        Button::new("map-environment")
                            .small()
                            .outline()
                            .label(if plot.indoor { "Vnútri" } else { "Vonku" })
                            .tooltip("Prepnúť prostredie hodnotenia")
                            .on_click(cx.listener(|a, _, _, cx| {
                                if let Some(plot) = a.plot_mut() {
                                    plot.indoor = !plot.indoor;
                                    cx.notify();
                                }
                            })),
                    )
                },
            ))
            .child(self.map_info(plot, p, cx))
            .when(done.task == Mode::Coverage && plot.segmented, |v| {
                v.child(self.route_actions(done, plot, p, cx))
            })
            .child(note(
                "Kliknutím alebo šípkami vyber bod. Po priblížení môžeš mapu posúvať ťahaním.",
                p,
            ))
    }
}

impl Desktop {
    fn route_actions(&self, done: &Finished, plot: &Plot, p: Palette, cx: &Cx) -> Div {
        if self.task != Mode::Coverage
            || self.zone != 0
            || !self.sources.iter().map(|s| &s.path).eq(&done.sources)
            || done.route != self.route_inputs(cx)
        {
            return note("Pre výber rozsahu znovu spracuj aktuálnu trasu.", p);
        }
        let id = plot.current().cell.0;
        let mut actions = row().gap_2().flex_wrap();
        for (i, title) in ["Od úseku", "Po úsek"].into_iter().enumerate() {
            let text = self.coverage.span[i]
                .map(|n| format!("{title} {n}"))
                .unwrap_or_else(|| title.into());
            actions = actions.child(
                Button::new(("range", i))
                    .small()
                    .outline()
                    .label(text)
                    .disabled(self.locked())
                    .on_click(cx.listener(move |a, _, _, cx| {
                        let mut span = a.coverage.span;
                        span[i] = Some(id as u64);
                        if let [Some(first), Some(last)] = span
                            && first > last
                        {
                            span[1 - i] = None;
                        }
                        a.coverage.span = span;
                        a.change(cx);
                    })),
            );
        }
        actions = actions.child(
            Button::new("map-range-reset")
                .small()
                .ghost()
                .label("Celá trasa")
                .disabled(self.locked())
                .on_click(cx.listener(|a, _, _, cx| {
                    a.coverage.clear_span();
                    a.change(cx);
                })),
        );
        let mut box_ = panel(p)
            .gap_2()
            .p_3()
            .child(label("Rozsah ďalšieho výpočtu"))
            .child(actions);
        if let Some(times) = done.summary.segment_times.get(&id) {
            for (&source, &(from, to)) in times {
                let start = self.coverage.cut_start;
                let label_text = match start {
                    None => "Začať výrez",
                    Some((s, _, _)) if s == source || self.coverage.contiguous => "Ukončiť výrez",
                    _ => "Iný prejazd",
                };
                let Ok([date, time]) = local_fields(from) else {
                    continue;
                };
                let title = format!("{} · {date} {time}", filename(&done.sources[source]));
                box_ = box_.child(
                    row()
                        .gap_2()
                        .child(note(title, p).flex_1().truncate().text_ellipsis_middle())
                        .child(
                            Button::new(("map-cut", source))
                                .small()
                                .outline()
                                .label(label_text)
                                .disabled(
                                    self.locked()
                                        || start.is_some_and(|(s, _, _)| {
                                            s != source && !self.coverage.contiguous
                                        }),
                                )
                                .on_click(cx.listener(move |a, _, w, cx| {
                                    if let Some((source_id, x, y)) = a.coverage.cut_start {
                                        if source_id != source && !a.coverage.contiguous {
                                            return;
                                        }
                                        match (local_fields(from.min(x)), local_fields(to.max(y))) {
                                            (Ok([d0, t0]), Ok([d1, t1])) => {
                                                a.coverage.cut_start = None;
                                                a.add_interval(w, cx);
                                                let interval = a.timings.last().unwrap();
                                                for (f, v) in
                                                    interval.fields.iter().zip([d0, t0, d1, t1])
                                                {
                                                    f.update(cx, |field, cx| {
                                                        field.set_value(v, w, cx)
                                                    });
                                                }
                                                a.navigate(Page::Time, cx);
                                                a.flash("Skontroluj časy a potvrď interval.", cx);
                                            }
                                            _ => a.fail("Čas sa nedá previesť na miestny dátum."),
                                        }
                                    } else {
                                        a.coverage.cut_start = Some((source, from, to));
                                        a.change(cx);
                                    }
                                })),
                        ),
                );
            }
        } else {
            box_ = box_.child(note(
                "Tento úsek nemá časovú značku. Výrez začni alebo ukonči na meranom úseku.",
                p,
            ));
        }
        if let Some((_, start, _)) = self.coverage.cut_start
            && let Ok([date, time]) = local_fields(start)
        {
            box_ = box_.child(
                row()
                    .gap_2()
                    .child(note(format!("Začiatok výrezu · {date} {time}"), p))
                    .child(spring())
                    .child(
                        Button::new("discard-cut")
                            .small()
                            .ghost()
                            .label("Zrušiť výber")
                            .on_click(cx.listener(|a, _, _, cx| {
                                a.coverage.cut_start = None;
                                a.change(cx);
                            })),
                    ),
            );
        }
        box_
    }
}

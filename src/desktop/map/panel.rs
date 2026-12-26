use super::*;
use gpui_kit::component::{
    menu::{DropdownMenu as _, PopupMenuItem},
    scroll::ScrollableElement,
};
use std::collections::BTreeSet;
pub(super) fn entries(plot: &Plot) -> &'static [(Outcome, &'static str)] {
    use Outcome::*;
    let entries: &[(Outcome, &str)] =
        if !matches!(plot.current().reading, Reading::Frequencies { .. }) {
            &[
                (Good, "Vyhovuje"),
                (Poor, "Nevyhovuje"),
                (Gap, "Bez meraní"),
            ]
        } else if plot.filters {
            &[
                (Good, "Zhoda BW na všetkých frekvenciách"),
                (Partial, "Čiastočná zhoda"),
                (Poor, "Bez zhody BW"),
            ]
        } else {
            &[(Measured, "Merania bez kontroly filtrov")]
        };
    entries
}
fn legend_entry(
    stamp: symbols::Stamp,
    color: Hsla,
    mark: Option<Outcome>,
    text: impl Into<SharedString>,
    p: Palette,
) -> Div {
    row()
        .gap_2()
        .child(
            gpui_canvas(
                |_, _, _| (),
                move |bounds, _, w, cx| {
                    stamp.draw(
                        &mut Painter::Screen(w, cx, None),
                        bounds.center(),
                        color,
                        p,
                        mark,
                        false,
                    )
                },
            )
            .size(px(15.)),
        )
        .child(note(text, p))
}

fn legend(plot: &Plot, p: Palette, style: Style) -> Div {
    let stamp = style.result_stamp(plot, 6.5).legend();
    let mut list = row().gap_4().flex_wrap();
    for &(outcome, text) in entries(plot) {
        let mark = (style.marks || outcome == Outcome::Gap).then_some(outcome);
        list = list.child(legend_entry(
            stamp,
            style.outcome(outcome, p),
            mark,
            text,
            p,
        ));
    }
    list
}

fn describe(m: Marker, plot: &Plot) -> (String, String) {
    match m.reading {
        Reading::Indication { outside, inside } => (
            if if plot.indoor { inside } else { outside } {
                "Vyhovuje"
            } else {
                "Nevyhovuje"
            }
            .to_owned(),
            "Hodnotí sa vyhovujúca bunka LTE s indikáciou NR pre túto sieť.".to_owned(),
        ),
        Reading::Combined { measured: 0, .. } => (
            "Bez meraní".into(),
            "Na tomto mieste nemá meranie žiadna sieť.".into(),
        ),
        Reading::Combined {
            measured,
            outside,
            inside,
        } => {
            let n = if plot.indoor { inside } else { outside };
            (
                (if n > 0 { "Pokryté" } else { "Nepokryté" }).into(),
                format!("Vyhovujúce siete · {n} z {measured} meraných"),
            )
        }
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
                format!("{title} {power:.2} dBm{quality}{anchor}").replace('.', ","),
            )
        }
        Reading::Generated => (
            "Bez meraní".into(),
            "V tomto mieste chýba meranie operátora. Skutočnú silu signálu nepoznáme.".into(),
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

struct Detail {
    at: String,
    status: String,
    color: Hsla,
    data: String,
    gps: String,
    index: usize,
    count: usize,
}

fn chip(color: Hsla, text: impl Into<SharedString>, p: Palette) -> Div {
    row()
        .gap_1()
        .child(div().rounded_full().size(px(9.)).bg(color))
        .child(note(text, p))
}

fn mhz(hz: f64) -> String {
    let v = format!("{:.6}", hz / 1e6);
    format!(
        "{} MHz",
        v.trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', ",")
    )
}

impl Desktop {
    fn inspector(&self, detail: Detail, p: Palette, cx: &Cx) -> Div {
        let Detail {
            at,
            status,
            color,
            data,
            gps,
            index,
            count,
        } = detail;
        let nav = |delta, glyph, hint: &'static str| {
            tool(if delta < 0 { "map-prev" } else { "map-next" }, glyph, hint)
                .small()
                .disabled(if delta < 0 {
                    index == 0
                } else {
                    index + 1 == count
                })
                .on_click(cx.listener(move |a, _, _, cx| a.move_map_selection(delta, cx)))
        };
        panel(p)
            .gap_1()
            .px_3()
            .py_2()
            .child(
                row()
                    .gap_1()
                    .child(note(format!("{} / {}", index + 1, count), p))
                    .child(spring())
                    .child(nav(-1, Glyph::ChevronLeft, "Predchádzajúci bod"))
                    .child(nav(1, Glyph::ChevronRight, "Nasledujúci bod"))
                    .child(
                        tool("map-locate", Glyph::LocateFixed, "Vycentrovať vybraný bod")
                            .small()
                            .on_click(cx.listener(|app, _, _, cx| {
                                if let Some(xy) = app.selected_location() {
                                    app.map.camera.center = xy;
                                    app.map.camera.moved = true;
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .child(
                label(at.clone())
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                col()
                    .gap_1()
                    .id("map-reading")
                    .role(Role::Group)
                    .aria_label(format!("{at} · {status} · {data}"))
                    .child(label(status).text_color(color))
                    .child(note(data, p))
                    .test_support(),
            )
            .child(
                row()
                    .gap_1()
                    .child(
                        note(gps.clone(), p)
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(12.))
                            .truncate(),
                    )
                    .child(spring())
                    .child(
                        tool("map-copy", Glyph::Copy, "Skopírovať GPS súradnice")
                            .small()
                            .on_click(cx.listener(move |app, _, _, cx| {
                                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                    gps.clone(),
                                ));
                                app.flash("GPS súradnice skopírované.", cx);
                            })),
                    ),
            )
    }

    fn result_inspector(&self, plot: &Plot, p: Palette, cx: &Cx) -> Div {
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
            let distance = group.map_or(m.cell.0 as u64, |(_, local)| local) as f64 * plot.size_m;
            let unit = if distance >= 1000. {
                format!("{:.2} km", distance / 1000.)
            } else {
                format!("{distance:.1} m")
            };
            let prefix = group.map_or_else(String::new, |(route, _)| format!("Trasa {route}  ·  "));
            format!("{prefix}Úsek {}  ·  {}", m.cell.0, unit.replace('.', ","))
        } else {
            match self.result.as_ref().map(Finished::task) {
                Some(Mode::Area) => format!("Zóna ID {}", m.cell.0),
                Some(Mode::Points) => format!("Stanovište {}", m.cell.0),
                _ => format!("Zóna {} × {}", m.cell.0, m.cell.1),
            }
        };
        let (status, data) = describe(m, plot);
        let color = self
            .map
            .style
            .outcome(Outcome::of(m.reading, plot.filters, plot.indoor), p);

        let mut lines = vec![data];
        if matches!(m.reading, Reading::Combined { .. }) {
            let active = &plot.layers[plot.layer];
            let mut names = Vec::new();
            let mut best = None;
            for layer in plot.layers.iter() {
                if layer.technology != active.technology || layer.combined() {
                    continue;
                }
                let Ok(idx) = layer.points.binary_search_by_key(&m.cell, |p| p.cell) else {
                    continue;
                };
                let point = layer.points[idx];
                if let Some(plmn) = m.detail.best_network
                    && (layer.mcc.parse().ok(), layer.mnc.parse().ok())
                        == (Some(plmn.0), Some(plmn.1))
                {
                    best = Some((plmn, point));
                }
                if Outcome::of(point.reading, plot.filters, plot.indoor) == Outcome::Good {
                    names.push(format!("{}/{}", layer.mcc, layer.mnc));
                }
            }
            if !names.is_empty() {
                lines.push(format!("Vyhoveli · {}", names.join(", ")));
            }
            if let Some(((mcc, mnc), winner)) = best {
                let code = format!("{mcc}/{mnc}");
                let name = network((mcc, mnc));
                let operator = if name == code {
                    code
                } else {
                    format!("{name} ({code})")
                };
                lines.push(format!("Najlepší operátor · {operator}"));
                lines.push(describe(winner, plot).1);
            }
        }
        if let Some((_, residents)) = m.detail.area {
            lines.push(format!("Obyvatelia zóny · {residents}"));
        }
        if plot.task == Mode::Points {
            lines.push(format!(
                "Polomer · {} m",
                (plot.size_m * 0.5).to_string().replace('.', ",")
            ));
        }
        if let Some((inside, outside)) = m.detail.radius_counts {
            lines.push(format!("V polomere · {inside} bodov, mimo · {outside}"));
        }
        if m.detail.samples > 0 {
            let mut extra = vec![format!("Vzoriek {}", m.detail.samples)];
            if let Some(v) = m.detail.pci {
                extra.push(format!("PCI {v}"));
            }
            if let Some(v) = m.detail.frequency_hz {
                extra.push(mhz(v));
            }
            if let Some(nr) = m.detail.nr {
                extra.push(if nr { "NR áno" } else { "NR nie" }.into())
            }
            lines.push(extra.join(" · "));
        }
        let mut info = col().gap_2().child(self.inspector(
            Detail {
                at,
                status,
                color,
                data: lines.join("\n"),
                gps,
                index: plot.selected,
                count: plot.points().len(),
            },
            p,
            cx,
        ));
        if matches!(m.reading, Reading::Coverage { .. }) {
            info = info.child(self.explanation(plot, m, p));
        }
        if let Some(channels) = plot.layers[plot.layer].channels.get(&m.cell) {
            for c in channels {
                let bandwidth = if !plot.filters {
                    ""
                } else if c.matching_bw {
                    " · BW áno"
                } else if c.matching {
                    " · len stred"
                } else {
                    " · bez zhody"
                };
                info = info.child(note(
                    format!("{} · {:.2} dBm{bandwidth}", mhz(c.hz), c.power),
                    p,
                ));
            }
        }
        info
    }

    fn raw_inspector(&self, raw: &Raw, p: Palette, cx: &Cx) -> Div {
        let Some((f, m)) = raw.current() else {
            return col()
                .gap_1()
                .child(label("Bez zobraziteľných bodov"))
                .child(note(
                    "Skontrolujte GPS stĺpce, kódovanie alebo výber súboru.",
                    p,
                ));
        };
        let mut lines = vec![f.name.clone()];
        if let Some([date, time]) = m.time.and_then(|t| interval_fields(t).ok()) {
            lines.push(format!("{date} · {time}"));
        }
        let network = m
            .network
            .map(|(a, b)| format!("{a} / {b}"))
            .unwrap_or_else(|| "Bez MCC a MNC".into());
        let mut radio = vec![];
        if let Some(power) = m.power {
            radio.push(format!("{} {power:.2} dBm", f.data.power_column));
        }
        if let Some(sinr) = m.sinr {
            radio.push(format!("SINR {sinr:.2} dB"));
        }
        if !radio.is_empty() {
            lines.push(radio.join(" · "));
        }
        let mut channel = vec![];
        if let Some(pci) = m.pci {
            channel.push(format!("PCI {pci}"));
        }
        if let Some(freq) = m.frequency {
            let col = &f.data.frequency_column;
            channel.push(
                if matches!(
                    engine::token(col).as_str(),
                    "frequency" | "ssref" | "frekvenciahz"
                ) {
                    mhz(freq)
                } else {
                    format!("{col} {freq}")
                },
            );
        }
        if !channel.is_empty() {
            lines.push(channel.join(" · "));
        }
        if self.can_reference()
            && let Some(place) = self.map.preview.point_label(m)
        {
            lines.push(place);
        }
        self.inspector(
            Detail {
                at: format!("{} · riadok {}", f.data.technology, m.row),
                status: network,
                data: lines.join("\n"),
                gps: format!("{:.7}, {:.7}", m.latitude, m.longitude),
                index: raw.selected,
                count: raw.visible.len,
                color: if self.map.signal && self.map.stage == Stage::Raw {
                    self.map.style.power(m.power, p)
                } else {
                    self.map.style.ink(Key::Raw, p)
                },
            },
            p,
            cx,
        )
    }

    pub(super) fn raw_filters(&self, raw: &Raw, p: Palette, cx: &Cx) -> Div {
        let selected = raw.file;
        let network = raw.network;
        let mut files = vec![format!("Všetky merania ({})", raw.files.len())];
        files.extend(
            raw.files
                .iter()
                .enumerate()
                .map(|(i, f)| format!("{} · {}", i + 1, f.name)),
        );
        let index = selected.map_or(0, |i| i + 1);
        let mut content = col().gap_2();
        if files.len() > 2 {
            let title = files[index].clone();
            let entity = cx.weak_entity();
            content = content.child(
                Button::new("map-file")
                    .outline()
                    .small()
                    .w_full()
                    .accessibility_label(title.clone())
                    .tooltip(title.clone())
                    .child(
                        label(title)
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_ellipsis_middle(),
                    )
                    .icon(Glyph::ChevronDown)
                    .dropdown_menu(move |mut menu, _, _| {
                        for (i, s) in files.iter().enumerate() {
                            let entity = entity.clone();
                            menu = menu.item(
                                PopupMenuItem::new(s.clone()).checked(i == index).on_click(
                                    move |_, _, cx| {
                                        let _ = entity.update(cx, |a, cx| {
                                            a.filter_map(i.checked_sub(1), None, cx)
                                        });
                                    },
                                ),
                            );
                        }
                        menu.max_h(px(320.)).scrollable(true)
                    }),
            );
        }
        let networks: BTreeSet<_> = raw
            .shown_files()
            .flat_map(|f| f.networks.iter().copied())
            .collect();
        if !networks.is_empty() {
            let entity = cx.weak_entity();
            let title = network
                .map(|(a, b)| format!("Sieť {a} / {b}"))
                .unwrap_or_else(|| "Všetky siete".into());
            content = content.child(
                Button::new("map-network")
                    .outline()
                    .small()
                    .w_full()
                    .label(title.clone())
                    .accessibility_label(title)
                    .icon(Glyph::ChevronDown)
                    .dropdown_menu(move |mut menu, _, _| {
                        for net in std::iter::once(None).chain(networks.iter().copied().map(Some)) {
                            let entity = entity.clone();
                            let name = net
                                .map(|(a, b)| format!("{a} / {b}"))
                                .unwrap_or_else(|| "Všetky siete".into());
                            menu = menu.item(
                                PopupMenuItem::new(name).checked(net == network).on_click(
                                    move |_, _, cx| {
                                        let _ = entity
                                            .update(cx, |a, cx| a.filter_map(selected, net, cx));
                                    },
                                ),
                            );
                        }
                        menu.max_h(px(300.)).scrollable(true)
                    }),
            );
        }
        let skipped: usize = raw.shown_files().map(|f| f.data.skipped_gps).sum();
        let stats = format!(
            "Body s GPS · {}   /   Preskočené GPS · {skipped}",
            raw.visible.len
        );
        content = content.child(
            div()
                .id("map-count")
                .role(Role::Group)
                .aria_label(stats.clone())
                .child(note(stats, p))
                .test_support(),
        );
        for f in raw.shown_files() {
            if let Some(error) = &f.error {
                content =
                    content.child(note(format!("{} · {error}", f.name), p).text_color(p.error));
            }
        }
        content
    }

    fn filter_map(
        &mut self,
        file: Option<usize>,
        network: Option<measurements::Network>,
        cx: &mut Cx,
    ) {
        if let Some(raw) = &mut self.map.raw {
            if (raw.file, raw.network) == (file, network) {
                return;
            }
            raw.filter(file, network);
            if let Some(cut) = &mut self.map.cut {
                cut.reset();
            }
            self.map.preview.selected = None;
            self.map.inspect_raw = raw.visible.len != 0 || self.map.stage == Stage::Raw;
            self.fit_map();
            cx.notify();
        }
    }

    pub(in crate::desktop) fn environment_switch(&self, p: Palette, cx: &Cx) -> Div {
        let mut choice = row().gap_1().rounded(px(10.)).p_1().bg(p.panel);
        for (i, (glyph, name)) in [(Glyph::Sun, "Vonku"), (Glyph::House, "Vnútri")]
            .into_iter()
            .enumerate()
        {
            let indoor = i == 1;
            choice = choice.child(
                action(("location", i), glyph, name)
                    .when(self.page == Page::Map, |b| b.small())
                    .when(indoor == self.indoor, |b| b.outline())
                    .when(indoor != self.indoor, |b| b.ghost())
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.set_indoor(indoor);
                        if a.page == Page::Map {
                            a.map.preview.selected = None;
                            a.map.inspect_raw = false;
                        }
                        cx.notify();
                    })),
            );
        }
        choice
    }

    fn result_layers(&self, plot: &Plot, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut layers = col().gap_1();
        for (i, layer) in plot.layers.iter().enumerate() {
            let name = if layer.combined() {
                "Aspoň jedna sieť".to_owned()
            } else {
                match (layer.mcc.parse(), layer.mnc.parse()) {
                    (Ok(mcc), Ok(mnc)) => network((mcc, mnc)),
                    _ => format!("{}/{}", layer.mcc, layer.mnc),
                }
            };
            let id = if layer.combined() {
                "Spolu".into()
            } else {
                format!("{}/{}", layer.mcc, layer.mnc)
            };
            let tech = layer.technology.unwrap_or("");
            let stats = self.result.as_ref().and_then(|done| {
                if layer.combined() {
                    return done
                        .summary
                        .overall_coverage
                        .iter()
                        .find(|s| s.technology == tech);
                }
                done.summary
                    .coverage_stats
                    .iter()
                    .find(|stats| {
                        stats.technology == tech
                            && stats.mcc.to_string() == layer.mcc
                            && stats.mnc.to_string() == layer.mnc
                    })
                    .map(|s| &s.totals)
            });
            let (good, percent, missing) = stats.map_or_else(
                || (id.clone(), tech.to_uppercase(), false),
                |s| {
                    let (n, value) = if plot.indoor {
                        (s.inside, s.inside_percent)
                    } else {
                        (s.outside, s.outside_percent)
                    };
                    if s.missing == s.zones {
                        (String::new(), "Bez meraní".into(), true)
                    } else {
                        (
                            format!("{} z {}", count(n), count(s.zones)),
                            format!("{} %", decimal(value)),
                            false,
                        )
                    }
                },
            );
            let active = plot.layer == i;
            let name = if stats.is_some()
                && self
                    .result
                    .as_ref()
                    .is_some_and(|d| d.draft.config().coverage.technology.label() != tech)
            {
                format!("{name} · {tech}")
            } else {
                name
            };
            let text = if stats.is_some() {
                format!("{name} · {id} · {good} {percent}")
            } else {
                format!("{name} · {} · {id}", tech.to_uppercase())
            };
            let cell = row()
                .w_full()
                .h_full()
                .gap_2()
                .px_2()
                .rounded(px(7.))
                .border_1()
                .border_color(if active { p.accent } else { p.line })
                .when(active, |v| v.bg(p.tinted))
                .child(
                    row()
                        .size(px(13.))
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(if active { p.accent } else { p.subtle })
                        .when(active, |v| {
                            v.child(div().rounded_full().size(px(7.)).bg(p.accent))
                        }),
                )
                .child(label(name).flex_1().truncate().text_color(p.ink))
                .child(note(good, p).text_size(px(12.5)))
                .child(
                    label(percent)
                        .w(px(79.))
                        .text_right()
                        .text_size(px(13.))
                        .text_color(if missing { p.subtle } else { p.ink }),
                );
            layers = layers.child(
                Button::new(("map-layer", i))
                    .ghost()
                    .compact()
                    .p_0()
                    .h(px(36.))
                    .w_full()
                    .accessibility_label(text.clone())
                    .tooltip(text)
                    .child(cell)
                    .on_click(cx.listener(move |a, _, _, cx| {
                        if let Some(plot) = a.plot_mut() {
                            plot.choose_layer(i);
                            a.map.preview.selected = None;
                            a.map.inspect_raw = false;
                            cx.notify();
                        }
                    })),
            );
        }
        layers
    }

    fn map_header(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let title = if self.map.cut.is_some() {
            "Časový výrez na mape"
        } else if self.map.stage == Stage::Raw {
            "Pôvodné merania"
        } else if self.map.stage == Stage::Both {
            "Merania a výsledky"
        } else {
            "Mapa výsledkov"
        };
        let target = match self.map.back {
            _ if self.map.cut.is_some() => "Zrušiť výber",
            Page::Results => "Späť na výsledky",
            Page::Pdf => "Späť k protokolu",
            Page::Review => "Späť na kontrolu",
            Page::Files => "Späť na súbory",
            _ => "Späť",
        };
        let mut header = row()
            .flex_shrink_0()
            .h(px(if self.compact { 50. } else { 60. }))
            .px_5()
            .gap_3()
            .bg(rgb(0x153b33))
            .text_color(rgb(0xffffff))
            .child(icon(Glyph::Radio, 23., rgb(0x78dfbf).into()))
            .child(section(title))
            .child(spring());
        if self.map.cut.is_none() && !self.sources.is_empty() {
            let mismatch = self.map.stage != Stage::Raw
                && self
                    .result
                    .as_ref()
                    .is_some_and(|r| !self.same_import(r, cx));
            header = header.child(
                action("map-time", Glyph::Clock, "Časový výrez")
                    .outline()
                    .tooltip(if mismatch {
                        "Vstupy sa zmenili. Prejdite na Merania a vyberte výrez z aktuálnych meraní."
                    } else {
                        "Vybrať dva GPS body a vynechať čas medzi nimi"
                    })
                    .disabled(self.locked() || self.loading || mismatch)
                    .on_click(cx.listener(|a, _, _, cx| a.pick_time_on_map(None, cx))),
            );
        }
        if let Some(t) = self.plot().filter(|t| {
            self.map.stage != Stage::Raw
                && (matches!(t.task, Mode::Area | Mode::Points) || t.segmented)
        }) {
            let name = if t.segmented {
                "Číslo úseku"
            } else if t.task == Mode::Points {
                "Stanovište"
            } else {
                "Číslo zóny"
            };
            header = header.child(
                row()
                    .gap_2()
                    .child(label(name))
                    .child(
                        div().w(px(134.)).text_color(p.ink).child(
                            Input::new(&self.zone_search)
                                .small()
                                .id("map-id")
                                .aria_label(name),
                        ),
                    )
                    .child(
                        Button::new("map-search")
                            .outline()
                            .small()
                            .label("Nájsť")
                            .on_click(cx.listener(|a, _, w, cx| a.search_map(w, cx))),
                    ),
            );
        }
        header.child(
            action("map-back", Glyph::ArrowLeft, target)
                .outline()
                .on_click(cx.listener(|a, _, _, cx| a.close_map(cx))),
        )
    }

    fn explanation(&self, plot: &Plot, m: Marker, p: Palette) -> Div {
        let Some(done) = &self.result else {
            return div();
        };
        let cfg = done.config();
        let layer = &plot.layers[plot.layer];
        let tech = match layer.technology {
            Some("GSM") => Technology::Gsm,
            Some("LTE") => Technology::Lte,
            _ => cfg.coverage.technology,
        };
        let Reading::Coverage {
            power, sinr, lte, ..
        } = m.reading
        else {
            return div();
        };
        let limits = engine::SignalLimits::from_config(cfg, tech, plot.indoor);
        let mut reasons = vec![];
        let difference = |v: f64| {
            if v < 0.005 {
                "menej ako 0,01".to_string()
            } else {
                decimal(v)
            }
        };
        if let Some(diff) = limits.power_deficit(power) {
            reasons.push(format!("Výkon je o {} dB pod minimom.", difference(diff)));
        }
        if let Some(min) = limits.quality
            && let Some(measured) = sinr
            && measured < min
        {
            reasons.push(format!(
                "Kvalita je o {} dB pod minimom.",
                difference(min - measured)
            ));
        }
        if let Some((a, b)) = lte
            && !(if plot.indoor { b } else { a })
        {
            reasons.push(
                match done.task() {
                    Mode::Area => {
                        "V tejto zóne chýba vyhovujúca bunka LTE s príznakom NR pre rovnakú sieť."
                    }
                    Mode::Points => "V polomere chýba potvrdenie NR z párového LTE merania.",
                    _ => "V časovom okne chýba potvrdenie NR zo siete LTE.",
                }
                .to_string(),
            );
        }
        let pass = reasons.is_empty();
        let text = if pass {
            "Všetky požadované podmienky sú splnené.".into()
        } else {
            reasons.join(" ")
        };
        let mut v =
            col()
                .gap_2()
                .child(note(text, p).text_color(if pass { p.accent } else { p.warn }));
        let mut line = format!("Minimum {} dBm", decimal(limits.power));
        if let Some(q) = limits.quality {
            line.push_str(&format!("  ·  SINR {} dB", decimal(q)));
        }
        v = v.child(note(line, p));
        if let Some((i, row)) = m.detail.source {
            let sources = if tech == cfg.coverage.technology {
                &done.config().input_file_paths
            } else if tech == Technology::Gsm {
                &cfg.coverage.gsm.input_file_paths
            } else {
                &cfg.coverage.lte.input_file_paths
            };
            if let Some(path) = sources.get(i) {
                v = v.child(note(
                    format!("{} · prvá vzorka v riadku {row}", filename(path)),
                    p,
                ));
            }
        }
        v
    }
}

impl Desktop {
    fn map_toolbar(&self, cx: &Cx) -> Div {
        let map = &self.map;
        let result = self.result.as_ref().filter(|r| r.map.is_some());
        let compatible = result.is_some_and(|r| self.same_import(r, cx));
        let mut bar = row().gap_1().flex_shrink_0();
        if let Some(cut) = &map.cut {
            bar = bar
                .child(label(cut.instruction()).font_weight(FontWeight::SEMIBOLD))
                .child(
                    Button::new("cut-reset")
                        .small()
                        .ghost()
                        .label("Znova")
                        .on_click(cx.listener(|a, _, _, cx| {
                            if let Some(cut) = &mut a.map.cut {
                                cut.reset();
                                cx.notify();
                            }
                        })),
                );
        } else {
            for (stage, id, title) in [
                (Stage::Raw, "map-raw", "Merania"),
                (Stage::Results, "map-results", "Výsledky"),
                (Stage::Both, "map-both", "Obe vrstvy"),
            ] {
                let disable = match stage {
                    Stage::Both => !compatible,
                    Stage::Results => result.is_none(),
                    _ => false,
                };
                let tip = match stage {
                    Stage::Raw => "Pôvodné GPS body zo vstupov pred filtrami a výrezmi",
                    Stage::Results if disable => "Najprv spusti spracovanie",
                    Stage::Results => "Mapa posledného úspešného výpočtu",
                    Stage::Both if result.is_none() => "Spoločná mapa sa sprístupní po výpočte",
                    Stage::Both if disable => "Vstupy sa zmenili. Spusti výpočet znova.",
                    Stage::Both => "Pôvodné body nad výsledkom vybranej siete",
                };
                let button = Button::new(id)
                    .label(title)
                    .small()
                    .disabled(disable)
                    .tooltip(tip)
                    .on_click(cx.listener(move |a, _, w, cx| {
                        a.switch_stage(stage, cx);
                        if a.map.editing_style {
                            a.sync_color(w, cx);
                        }
                    }));
                bar = bar.child(if stage == map.stage {
                    button.primary()
                } else {
                    button.ghost()
                });
            }
        }
        let zoom = |id, by, glyph, hint| {
            tool(id, glyph, hint)
                .small()
                .disabled(if by > 1. {
                    map.camera.view(map.frame.get()).scale >= 499.99
                } else {
                    !map.camera.can_zoom_out(map.frame.get())
                })
                .on_click(cx.listener(move |a, _, _, cx| a.map_zoom(by, cx)))
        };
        bar.child(spring())
            .when(self.can_reference(), |b| {
                let active = map.preview.enabled();
                let toggle = Button::new("map-reference")
                    .small()
                    .label("Zóny")
                    .tooltip(if active {
                        "Skryť hranice zón"
                    } else if self.task == Mode::Area {
                        "Načítať zóny z definičného súboru"
                    } else {
                        "Ukázať štvorce podľa nastavenej veľkosti"
                    })
                    .on_click(cx.listener(|a, _, _, cx| a.toggle_reference(cx)));
                b.child(if active {
                    toggle.primary()
                } else {
                    toggle.outline()
                })
            })
            .child(
                tool("map-grid", Glyph::Grid3x3, "Metrická mriežka")
                    .small()
                    .when(map.grid, |b| b.outline())
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.map.grid = !a.map.grid;
                        cx.notify();
                    })),
            )
            .child(div().w(px(1.)).h(px(18.)).bg(Palette::new(cx).line).mx_1())
            .child(
                tool("map-country", Glyph::Earth, "Celé Slovensko")
                    .small()
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.map.camera = Camera::default();
                        a.map.camera.moved = true;
                        cx.notify();
                    })),
            )
            .child(zoom("map-zoom-out", 0.5, Glyph::Minus, "Oddialiť"))
            .child(zoom(
                "map-zoom-in",
                2.,
                Glyph::Plus,
                "Priblížiť vybraný bod",
            ))
            .child(
                tool("map-fit", Glyph::Maximize, "Zobraziť všetky viditeľné body")
                    .small()
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.fit_map();
                        cx.notify();
                    })),
            )
    }
    fn map_legend(&self, p: Palette, cx: &Cx) -> Div {
        if self.map.cut.is_some() {
            return row()
                .gap_4()
                .flex_wrap()
                .child(chip(Outcome::Measured.color(p), "Meranie s časom", p))
                .child(chip(time::color(p), "Čas vo výreze", p))
                .when(
                    self.map
                        .raw
                        .as_ref()
                        .is_some_and(|r| r.visible.timed < r.visible.len),
                    |v| v.child(chip(p.subtle, "Bez času", p)),
                );
        }
        let raw_stamp = self.map.style.raw.stamp(6.5, true).legend();
        if self.map.stage == Stage::Raw {
            let mut list = row().gap_3().flex_wrap();
            if self.map.signal {
                list = list.child(label("dBm"));
                for (n, title) in [
                    (Some(-130.), "< −120"),
                    (Some(-120.), "od −120"),
                    (Some(-105.), "od −105"),
                    (Some(-90.), "od −90"),
                    (None, "bez údaja"),
                ] {
                    list = list.child(legend_entry(
                        raw_stamp,
                        self.map.style.power(n, p),
                        None,
                        title,
                        p,
                    ));
                }
            } else {
                list = list.child(legend_entry(
                    raw_stamp,
                    self.map.style.ink(Key::Raw, p),
                    None,
                    "Pôvodné body",
                    p,
                ));
            }
            return list.child(spring()).child(
                Button::new("map-power")
                    .outline()
                    .small()
                    .label(if self.map.signal {
                        "Jedna farba"
                    } else {
                        "Podľa výkonu"
                    })
                    .tooltip("Farebná stupnica slúži iba na zobrazenie výkonu")
                    .on_click(cx.listener(|a, _, w, cx| {
                        a.map.signal = !a.map.signal;
                        if a.map.editing_style {
                            a.sync_color(w, cx);
                        }
                        cx.notify();
                    })),
            );
        }
        let Some(plot) = self.plot() else {
            return row();
        };
        row()
            .gap_3()
            .flex_wrap()
            .child(legend(plot, p, self.map.style))
            .when(self.map.stage == Stage::Both, |v| {
                let source = self
                    .map
                    .raw
                    .as_ref()
                    .and_then(|r| r.network)
                    .map(|(a, b)| format!("Merania · {a} / {b}"))
                    .unwrap_or_else(|| "Merania · všetky siete".into());
                v.child(legend_entry(
                    raw_stamp,
                    self.map.style.ink(Key::Raw, p),
                    None,
                    source,
                    p,
                ))
            })
    }

    fn map_details(&self, p: Palette, cx: &Cx) -> Div {
        if let Some(cut) = &self.map.cut {
            return self.time_picker_panel(cut, p, cx);
        }
        let raw = self
            .map
            .raw
            .as_ref()
            .filter(|_| self.map.stage != Stage::Results);
        let done = self
            .result
            .as_ref()
            .filter(|_| self.map.stage != Stage::Raw);
        let plot = done.and_then(|r| r.map.as_ref());
        let title = match plot {
            _ if self.map.preview.selected.is_some() => "Definičná zóna",
            _ if self.map.inspect_raw => "Pôvodné merania",
            Some(t) if t.segmented => "Výsledky úsekov",
            Some(t) if t.task == Mode::Points => "Stanovištia",
            _ => "Výsledky zón",
        };
        let mut side = col().gap_3().flex_shrink_0().child(
            row()
                .gap_1()
                .child(
                    label(title)
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(spring())
                .when(self.map.stage != Stage::Results, |v| {
                    v.child(
                        tool("map-refresh", Glyph::RefreshCw, "Znova načítať merania")
                            .small()
                            .disabled(self.locked() || self.loading || self.sources.is_empty())
                            .on_click(cx.listener(|a, _, w, cx| a.reload(true, w, cx))),
                    )
                }),
        );
        if self.map.stage != Stage::Results {
            if self.loading || self.map.reader.is_some() {
                side = side.child(note("Načítavam GPS body…", p));
            } else if self.sources.is_empty() {
                side = side.child(note("Presuňte na mapu CSV alebo SQC s polohou GPS. Súbor môžete vybrať aj z disku.", p)).child(
                    action("map-add", Glyph::Files, "Vybrať meranie")
                        .outline()
                        .disabled(self.locked())
                        .on_click(cx.listener(|a, _, w, cx| a.pick(List::Main, w, cx))),
                );
            }
            if let Some(msg) = &self.map.failure {
                side = side.child(note(msg.clone(), p).text_color(p.error));
            }
        }
        if self.can_reference()
            && let Some(info) = self.reference_info(p, cx)
        {
            side = side.child(info);
        }
        if self.map.inspect_raw
            && self.map.preview.selected.is_none()
            && let Some(r) = raw
        {
            side = side.child(self.raw_inspector(r, p, cx));
        }
        if !self.map.inspect_raw
            && self.map.preview.selected.is_none()
            && let Some(t) = plot
        {
            side = side.child(self.result_inspector(t, p, cx));
        }
        if let (Some(t), Some(result)) = (plot, done) {
            side = side
                .child(
                    row()
                        .gap_1()
                        .child(label(if t.task.is_coverage() {
                            "Sieť"
                        } else {
                            "Sieť a technológia"
                        }))
                        .child(spring())
                        .when(t.task.is_coverage(), |v| {
                            v.child(self.environment_switch(p, cx))
                        }),
                )
                .child(self.result_layers(t, cx));
            if !t.segmented {
                let name = if t.task == Mode::Points {
                    "Polomery stanovíšť"
                } else {
                    "Hranice zón"
                };
                side = side.child(
                    row().child(label(name)).child(spring()).child(
                        Switch::new("map-shapes")
                            .accessibility_label(name)
                            .checked(self.map.shapes)
                            .color(p.accent)
                            .on_change(cx.listener(|a, b: &bool, _, cx| {
                                a.map.shapes = *b;
                                cx.notify();
                            })),
                    ),
                );
            }
            if t.task == Mode::Coverage && t.segmented && !self.map.inspect_raw {
                side = side.child(self.route_actions(result, t, p, cx));
            }
            if self.map.stage == Stage::Results && !self.same_import(result, cx) {
                side = side.child(note("Výsledky patria k predchádzajúcim vstupom.", p));
            }
        }
        if let Some(r) = raw {
            side = side
                .child(rule(p))
                .child(label("Vstupné merania"))
                .child(self.raw_filters(r, p, cx))
                .child(note(
                    "Body pred filtrami, výrezmi a priemerovaním. Výber na mape nemení výpočet.",
                    p,
                ));
        }
        side
    }

    pub(in crate::desktop) fn map_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let pad = px(if self.compact { 12. } else { 17. });
        let side = col()
            .w(px(if self.compact { 329. } else { 374. }))
            .h_full()
            .min_h_0()
            .flex_shrink_0()
            .bg(p.panel)
            .border_l_1()
            .border_color(p.line)
            .child(
                col()
                    .id("map-details")
                    .flex_1()
                    .min_h_0()
                    .child(col().p(pad).flex_shrink_0().child(
                        if self.map.editing_style && self.map.cut.is_none() {
                            self.appearance(p, cx)
                        } else {
                            self.map_details(p, cx)
                        },
                    ))
                    .overflow_y_scrollbar(),
            )
            .when_some(self.map.cut.as_ref(), |v, cut| {
                v.child(
                    col().p_3().border_t_1().border_color(p.line).child(
                        action(
                            "cut-apply",
                            Glyph::Check,
                            if self.pause_intervals {
                                "Zapnúť výrezy a vynechať čas"
                            } else {
                                "Použiť časový výrez"
                            },
                        )
                        .primary()
                        .large()
                        .w_full()
                        .disabled(!cut.ready() || self.locked())
                        .on_click(cx.listener(|a, _, w, cx| a.use_time_pick(w, cx))),
                    ),
                )
            })
            .when(
                self.map.cut.is_none()
                    && self.result.is_some()
                    && (self.map.stage != Stage::Raw
                        || (matches!(self.map.back, Page::Results | Page::Pdf)
                            && self
                                .result
                                .as_ref()
                                .is_some_and(|r| self.same_import(r, cx)))),
                |v| {
                    let mut actions = col().gap_2().p_3().border_t_1().border_color(p.line);
                    if self.map.back == Page::Pdf {
                        actions = actions.child(
                            action("map-to-pdf", Glyph::Check, "Použiť mapu v PDF")
                                .primary()
                                .large()
                                .w_full()
                                .disabled(self.map.reader.is_some())
                                .on_click(cx.listener(|a, _, _, cx| {
                                    a.include_map();
                                    a.navigate(Page::Pdf, cx)
                                })),
                        );
                    } else {
                        actions = actions.child(
                            self.pdf_button("map-pdf", cx)
                                .w_full()
                                .disabled(self.map.reader.is_some()),
                        );
                        if self.map.stage != Stage::Raw {
                            actions = actions.child(
                                action(
                                    "map-export",
                                    Glyph::Download,
                                    if !self.current_result(cx) {
                                        "Uložiť pôvodný výpočet"
                                    } else if self.reporting() {
                                        "Uložiť XLSX"
                                    } else {
                                        "Uložiť výsledky"
                                    },
                                )
                                .large()
                                .primary()
                                .w_full()
                                .on_click(cx.listener(
                                    |a, _, _, cx| {
                                        a.navigate(Page::Results, cx);
                                        a.navigate(Page::Output, cx);
                                    },
                                )),
                            );
                        }
                    }
                    v.child(actions)
                },
            );
        let body = col()
            .flex_1()
            .min_h_0()
            .h_full()
            .gap_2()
            .p(pad)
            .child(self.map_toolbar(cx))
            .child(self.background_controls(p, cx))
            .child(self.map_surface(p, cx))
            .child(self.map_legend(p, cx).min_h(px(28.)))
            .child(self.map_hint(p).min_h(px(24.)));
        col()
            .flex_1()
            .min_h_0()
            .child(self.map_header(cx))
            .child(row().flex_1().min_h_0().child(body).child(side))
    }
}

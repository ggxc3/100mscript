use super::*;
use symbols::{Orientation, Shape, Symbol};

#[derive(Clone, Copy)]
enum Setting {
    Width,
    Height,
    Border,
    Edge,
    Opacity,
}

impl MapState {
    fn editing_raw(&self) -> bool {
        self.stage == Stage::Raw || (self.stage == Stage::Both && self.style_raw)
    }
    fn symbol_mut(&mut self) -> &mut Symbol {
        if self.editing_raw() {
            &mut self.style.raw
        } else {
            &mut self.style.results
        }
    }

    fn set_number(&mut self, field: Setting, value: u8) {
        match field {
            Setting::Width => self.symbol_mut().width = Some(value),
            Setting::Height => self.symbol_mut().height = value,
            Setting::Border => self.symbol_mut().border = value,
            Setting::Edge => self.style.line = value,
            Setting::Opacity => self.style.opacity = Some(value),
        }
    }
}

fn hex(color: Hsla) -> String {
    let c = color.to_rgb();
    let byte = |n: f32| (n * 255.).round() as u8;
    format!("#{:02X}{:02X}{:02X}", byte(c.r), byte(c.g), byte(c.b))
}
fn parse_color(text: &str) -> Option<u32> {
    let s = text.strip_prefix('#').unwrap_or(text);
    (s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(s, 16).ok())
        .flatten()
}

impl Desktop {
    fn stepper(&self, setting: Setting, shown: Option<u8>, cx: &Cx) -> Div {
        let map = &self.map;
        let scale = map.camera.view(map.frame.get()).scale;
        let raw = map.editing_raw();
        let radius = self.plot().filter(|_| !raw).map_or_else(
            || symbols::raw_radius(map.stage == Stage::Both),
            |p| p.marker_radius(scale),
        );
        let opacity = self.plot().map_or(13, |p| {
            p.fill_percent(scale, map.stage == Stage::Results, false)
        });
        let (name, unit, min, max, step, initial) = match setting {
            Setting::Width => ("Šírka", "px", 3, 40, 1, (radius * 2.).round() as u8),
            Setting::Height => ("Výška", "px", 3, 40, 1, 7),
            Setting::Border => ("Lem bodu", "px", 0, 5, 1, 1),
            Setting::Edge => ("Hranica zóny", "px", 1, 6, 1, 1),
            Setting::Opacity => ("Krytie výplne", "%", 0, 100, 5, opacity),
        };
        let i = setting as usize;
        let button = |plus: bool| {
            let previous = shown.unwrap_or(initial);
            let next = if plus {
                previous.saturating_add(step).min(max)
            } else {
                previous.saturating_sub(step).max(min)
            };
            let title = if plus { "Zväčšiť" } else { "Zmenšiť" };
            Button::new((if plus { "style-more" } else { "style-less" }, i))
                .outline()
                .small()
                .label(if plus { "+" } else { "−" })
                .w(px(31.))
                .tooltip(format!("{title} · {name}"))
                .disabled(shown == Some(next))
                .on_click(cx.listener(move |a, _, _, cx| {
                    a.map.set_number(setting, next);
                    cx.notify()
                }))
        };
        row()
            .gap_1()
            .child(label(name))
            .child(spring())
            .child(button(false))
            .child(
                label(shown.map_or_else(|| "Auto".to_string(), |v| format!("{v} {unit}")))
                    .w(px(61.))
                    .text_center(),
            )
            .child(button(true))
    }

    fn color_options(&self) -> Vec<(Key, &'static str)> {
        let map = &self.map;
        let mut keys = vec![];
        if map.editing_raw() {
            if map.signal && map.stage == Stage::Raw {
                keys.extend([
                    (Key::Strong, "od −90 dBm"),
                    (Key::Medium, "od −105 dBm"),
                    (Key::Weak, "od −120 dBm"),
                    (Key::VeryWeak, "< −120 dBm"),
                    (Key::Unknown, "Bez údaja"),
                ]);
            } else {
                keys.push((Key::Raw, "Merania"));
            }
        } else if let Some(plot) = self.plot() {
            for &(outcome, name) in panel::entries(plot) {
                let name = match outcome {
                    Outcome::Partial => "Čiastočná zhoda",
                    Outcome::Measured => "Merania",
                    Outcome::Good if plot.task == Mode::Frequencies => "Zhoda BW",
                    _ => name,
                };
                keys.push((Key::Result(outcome), name));
            }
        }
        if self.can_reference() && map.preview.enabled() {
            keys.push((Key::Reference, "Zóny"))
        }
        if map.grid {
            keys.push((Key::Grid, "Mriežka"))
        }
        if map.tunnels {
            keys.push((Key::Tunnels, "Tunely"))
        }
        keys
    }
    pub(super) fn sync_color(&mut self, w: &mut Window, cx: &mut Cx) {
        let choices = self.color_options();
        if let Some((key, _)) = choices
            .iter()
            .find(|(k, _)| Some(*k) == self.map.selected_color)
            .or_else(|| choices.first())
        {
            self.choose_color(*key, w, cx);
        }
    }

    fn choose_color(&mut self, key: Key, w: &mut Window, cx: &mut Cx) {
        self.map.selected_color = Some(key);
        let code = hex(self.map.style.ink(key, Palette::new(cx)));
        self.map_color.update(cx, |v, cx| v.set_value(code, w, cx));
        cx.notify();
    }
    fn colors(&self, p: Palette, cx: &Cx) -> Div {
        let options = self.color_options();
        let Some((first, _)) = options.first().copied() else {
            return col();
        };
        let key = self
            .map
            .selected_color
            .filter(|k| options.iter().any(|(id, _)| id == k))
            .unwrap_or(first);
        let current = hex(self.map.style.ink(key, p));
        let mut fields = row().gap_1().flex_wrap();
        for (i, (kind, title)) in options.into_iter().enumerate() {
            let ink = self.map.style.ink(kind, p);
            fields = fields.child(
                row()
                    .id(("style-color", i))
                    .cursor_pointer()
                    .px_2()
                    .py_1()
                    .gap_1()
                    .rounded_md()
                    .border_1()
                    .border_color(if key == kind { p.accent } else { p.line })
                    .bg(if key == kind { p.tinted } else { p.bg })
                    .child(div().size(px(12.)).rounded_full().bg(ink))
                    .child(div().text_size(px(13.)).child(title))
                    .on_click(cx.listener(move |a, _, w, cx| a.choose_color(kind, w, cx)))
                    .test_support(),
            );
        }
        let mut swatches = row().gap_1();
        for (i, ink) in [
            0x07805b, 0x1264cf, 0x008da4, 0x8c44b7, 0xc32e44, 0xd97513, 0xffcb35, 0x243342,
            0x808a90, 0xffffff,
        ]
        .into_iter()
        .enumerate()
        {
            let color = Hsla::from(rgb(ink));
            let code = hex(color);
            swatches = swatches.child(
                div()
                    .id(("style-swatch", i))
                    .cursor_pointer()
                    .flex_1()
                    .h(px(26.))
                    .rounded(px(6.))
                    .p(px(2.))
                    .border_1()
                    .border_color(if code == current { p.ink } else { p.line })
                    .aria_label(format!("Farba {code}"))
                    .child(div().size_full().rounded(px(4.)).bg(color))
                    .on_click(cx.listener(move |a, _, w, cx| {
                        a.map.style.set(key, Some(ink));
                        a.choose_color(key, w, cx);
                    }))
                    .test_support(),
            );
        }
        let input = value(&self.map_color, cx);
        let custom = parse_color(&input);
        col()
            .gap_2()
            .child(
                row()
                    .child(label("Farba na mape"))
                    .child(spring())
                    .child(note(current, p)),
            )
            .child(fields)
            .child(swatches)
            .child(
                row()
                    .gap_1()
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.map_color)
                                .id("style-hex")
                                .aria_label("Kód farby RGB")
                                .small(),
                        ),
                    )
                    .child(
                        Button::new("style-custom")
                            .small()
                            .outline()
                            .label("Použiť")
                            .disabled(custom.is_none())
                            .on_click(cx.listener(move |a, _, w, cx| {
                                if let Some(code) = parse_color(&value(&a.map_color, cx)) {
                                    a.map.style.set(key, Some(code));
                                    a.choose_color(key, w, cx)
                                }
                            })),
                    )
                    .child(
                        Button::new("style-color-default")
                            .small()
                            .ghost()
                            .label("Pôvodná")
                            .on_click(cx.listener(move |a, _, w, cx| {
                                a.map.style.set(key, None);
                                a.choose_color(key, w, cx)
                            })),
                    ),
            )
            .when(!input.is_empty() && custom.is_none(), |v| {
                v.child(
                    note("Zadajte šesť znakov farby, napríklad #1460B8.", p).text_color(p.error),
                )
            })
    }

    pub(super) fn appearance(&self, p: Palette, cx: &Cx) -> Div {
        let map = &self.map;
        let raw = map.editing_raw();
        let symbol = if raw {
            map.style.raw
        } else {
            map.style.results
        };
        let profile = |id, title, is_raw| {
            let b = Button::new(id)
                .label(title)
                .small()
                .flex_1()
                .on_click(cx.listener(move |a, _, w, cx| {
                    a.map.style_raw = is_raw;
                    a.map.selected_color = None;
                    a.sync_color(w, cx);
                    cx.notify()
                }));
            if raw == is_raw {
                b.primary()
            } else {
                b.outline()
            }
        };
        let mut content = col()
            .gap_3()
            .child(
                row().child(section("Vzhľad mapy")).child(spring()).child(
                    Button::new("style-done")
                        .small()
                        .primary()
                        .label("Hotovo")
                        .on_click(cx.listener(|a, _, _, cx| {
                            a.map.editing_style = false;
                            cx.notify()
                        })),
                ),
            )
            .when(map.stage == Stage::Both, |v| {
                v.child(
                    row()
                        .gap_2()
                        .child(profile("style-result-layer", "Výsledky", false))
                        .child(profile("style-raw-layer", "Merania", true)),
                )
            })
            .child(note(
                "Zmeny uvidíte hneď aj v PDF. Výpočet a rozmery zón ostávajú rovnaké.",
                p,
            ));
        let mut shapes = col().gap_1().child(label(if raw {
            "Značky meraní"
        } else {
            "Značky výsledkov"
        }));
        for group in [
            [
                (Shape::Auto, "Auto"),
                (Shape::Circle, "Kruh"),
                (Shape::Ellipse, "Elipsa"),
            ],
            [
                (Shape::Square, "Štvorec"),
                (Shape::Diamond, "Kosoštvorec"),
                (Shape::Triangle, "Trojuholník"),
            ],
        ] {
            let mut line = row().gap_1();
            for (shape, name) in group {
                let b = Button::new(("style-shape", shape as usize))
                    .small()
                    .compact()
                    .flex_1()
                    .label(name)
                    .on_click(cx.listener(move |a, _, _, cx| {
                        let s = a.map.symbol_mut();
                        s.shape = shape;
                        if shape == Shape::Ellipse && s.width.is_none() {
                            s.width = Some(12)
                        }
                        if shape == Shape::Auto {
                            s.width = None
                        }
                        cx.notify()
                    }));
                line = line.child(if symbol.shape == shape {
                    b.primary()
                } else {
                    b.outline()
                });
            }
            shapes = shapes.child(line);
        }
        content = content.child(shapes).child(
            col()
                .gap_1()
                .child(self.stepper(Setting::Width, symbol.width, cx))
                .when(symbol.shape == Shape::Ellipse, |v| {
                    v.child(self.stepper(Setting::Height, Some(symbol.height), cx))
                })
                .child(self.stepper(Setting::Border, Some(symbol.border), cx)),
        );
        if raw || self.plot().is_some_and(|p| p.task != Mode::Points) {
            let mut orientation = row().gap_1();
            for (id, value, name) in [
                ("style-fixed", Orientation::Fixed, "Pevné"),
                ("style-direction", Orientation::Along, "V smere"),
                ("style-across", Orientation::Across, "Kolmo 90°"),
            ] {
                let b = Button::new(id)
                    .small()
                    .compact()
                    .flex_1()
                    .label(name)
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.map.symbol_mut().orientation = value;
                        cx.notify()
                    }));
                orientation = orientation.child(if symbol.orientation == value {
                    b.primary()
                } else {
                    b.outline()
                });
            }
            let hint = match symbol.shape {
                Shape::Circle => "Pri kruhu smer nevidno. Skúste elipsu alebo trojuholník.",
                Shape::Ellipse if symbol.width == Some(symbol.height) => {
                    "Pre viditeľný smer nastavte rozdielnu šírku a výšku."
                }
                Shape::Auto | Shape::Ellipse if symbol.orientation == Orientation::Across => {
                    "Dlhšia os elipsy pretína trasu kolmo."
                }
                Shape::Auto => "V režime Auto sa použije elipsa v smere jazdy.",
                _ => "Bez smeru z GPS zostane značka neotočená.",
            };
            content = content.child(
                col()
                    .gap_1()
                    .child(label("Natočenie podľa trasy GPS"))
                    .child(orientation)
                    .when(symbol.orientation != Orientation::Fixed, |v| {
                        v.child(note(hint, p))
                    }),
            );
        }
        content = content
            .child(rule(p))
            .child(self.colors(p, cx))
            .child(rule(p));
        if !raw && self.plot().is_some_and(|p| !p.segmented) {
            content = content
                .child(
                    row()
                        .child(label("Obrysy a výplň zón"))
                        .child(spring())
                        .child(
                            Switch::new("style-zones")
                                .accessibility_label("Obrysy a výplň zón")
                                .checked(map.shapes)
                                .color(p.accent)
                                .on_change(cx.listener(|a, b: &bool, _, cx| {
                                    a.map.shapes = *b;
                                    cx.notify()
                                })),
                        ),
                )
                .when(map.shapes, |v| {
                    v.child(
                        col()
                            .gap_1()
                            .child(self.stepper(Setting::Edge, Some(map.style.line), cx))
                            .child(self.stepper(Setting::Opacity, map.style.opacity, cx)),
                    )
                });
        }
        content
            .when(!raw, |v| {
                v.child(
                    row()
                        .child(label("Bodka a čiarka podľa stavu"))
                        .child(spring())
                        .child(
                            Switch::new("style-marks")
                                .accessibility_label("Symboly stavu")
                                .checked(map.style.marks)
                                .color(p.accent)
                                .on_change(cx.listener(|a, b: &bool, _, cx| {
                                    a.map.style.marks = *b;
                                    cx.notify()
                                })),
                        ),
                )
            })
            .child(
                row()
                    .child(label("Zvýrazniť vybraný bod"))
                    .child(spring())
                    .child(
                        Switch::new("style-highlight")
                            .accessibility_label("Zvýrazniť výber")
                            .checked(map.style.highlight)
                            .color(p.accent)
                            .on_change(cx.listener(|a, b: &bool, _, cx| {
                                a.map.style.highlight = *b;
                                cx.notify()
                            })),
                    ),
            )
            .child(
                Button::new("style-reset")
                    .outline()
                    .w_full()
                    .label("Obnoviť pôvodný vzhľad")
                    .on_click(cx.listener(|a, _, w, cx| {
                        a.map.style = Style::default();
                        a.map.shapes = true;
                        a.map.selected_color = None;
                        a.sync_color(w, cx);
                        cx.notify()
                    })),
            )
    }
}

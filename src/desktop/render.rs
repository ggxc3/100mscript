use super::*;

use gpui_kit::{KeyBinding, KeyDownEvent, component::scroll::ScrollableElement};

gpui_kit::actions!(measure, [OpenCsv, Run, Quit, ShowLog, About]);
pub fn setup(cx: &mut App) {
    theme(false, cx);
    let [open, run, log, quit] = if cfg!(target_os = "macos") {
        ["cmd-o", "cmd-enter", "cmd-l", "cmd-q"]
    } else {
        ["ctrl-o", "ctrl-enter", "ctrl-l", "ctrl-q"]
    };
    cx.bind_keys([
        KeyBinding::new(open, OpenCsv, None),
        KeyBinding::new(run, Run, None),
        KeyBinding::new(log, ShowLog, None),
        KeyBinding::new(quit, Quit, None),
    ]);
    #[cfg(target_os = "macos")]
    {
        use gpui_kit::{Menu, MenuItem, OsAction, component::input};
        cx.set_menus([
            Menu::new("100mscript").items([
                MenuItem::action("O aplikácii", About),
                MenuItem::separator(),
                MenuItem::action("Ukončiť 100mscript", Quit),
            ]),
            Menu::new("Súbor").items([
                MenuItem::action("Pridať merania…", OpenCsv),
                MenuItem::action("Spustiť spracovanie", Run),
                MenuItem::action("Technický denník", ShowLog),
            ]),
            Menu::new("Upraviť").items([
                MenuItem::os_action("Späť", input::Undo, OsAction::Undo),
                MenuItem::os_action("Znova", input::Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Vystrihnúť", input::Cut, OsAction::Cut),
                MenuItem::os_action("Kopírovať", input::Copy, OsAction::Copy),
                MenuItem::os_action("Vložiť", input::Paste, OsAction::Paste),
                MenuItem::os_action("Vybrať všetko", input::SelectAll, OsAction::SelectAll),
            ]),
        ]);
    }
}

fn brand(p: Palette) -> Div {
    let mut mark = row().items_end().gap(px(3.)).h(px(26.));
    for (i, h) in [10., 16., 24., 19., 12.].into_iter().enumerate() {
        mark = mark.child(
            div()
                .w(px(4.))
                .h(px(h))
                .rounded_full()
                .bg(p.accent.opacity(if i == 4 { 0.45 } else { 1. })),
        );
    }
    row().gap(px(11.)).child(mark).child(
        row()
            .text_size(px(21.))
            .font_weight(FontWeight::BOLD)
            .child("100m")
            .child(div().font_weight(FontWeight::MEDIUM).child("script")),
    )
}

impl Desktop {
    fn header(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut mode = row().gap_1().rounded(px(10.)).p(px(4.)).bg(p.faint);
        for (task, title, glyph) in [
            (self.coverage.last, "Pokrytie", Glyph::Map),
            (Mode::Frequencies, "Frekvencie", Glyph::Radio),
            (Mode::Zones, "Pôvodné zóny", Glyph::Grid2x2),
        ] {
            let active = self.task == task;
            let el = action(("mode", (task as usize).min(2)), glyph, title)
                .ghost()
                .when(self.compact, |b| b.small())
                .disabled(self.locked())
                .on_click(cx.listener(move |a, _, _, cx| {
                    if a.task != task {
                        a.task = task;
                        a.selection.clear();
                        a.error = None;
                        a.navigate(Page::Files, cx);
                    }
                }));
            mode = mode.child(
                div()
                    .rounded(px(7.))
                    .when(active, |v| v.bg(p.bg).shadow_sm())
                    .child(el),
            );
        }
        row()
            .w_full()
            .h(px(if self.compact { 59. } else { 73. }))
            .flex_shrink_0()
            .px(px(30.))
            .gap_2()
            .bg(p.bg)
            .border_b_1()
            .border_color(p.line)
            .child(brand(p))
            .child(spring())
            .child(mode)
            .child(spring())
            .child(
                action("show-log", Glyph::Logs, "Denník")
                    .ghost()
                    .tooltip("Technický denník")
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.navigate(
                            if a.page == Page::Log {
                                a.previous
                            } else {
                                Page::Log
                            },
                            cx,
                        )
                    })),
            )
            .child(div().h(px(20.)).w(px(1.)).bg(p.line).mx_1())
            .child(
                tool(
                    "color-mode",
                    if p.dark { Glyph::Sun } else { Glyph::Moon },
                    if p.dark {
                        "Svetlý vzhľad"
                    } else {
                        "Tmavý vzhľad"
                    },
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    theme(!p.dark, cx);
                    cx.notify()
                })),
            )
            .child(
                tool("about", Glyph::Info, "O aplikácii").on_click(cx.listener(|a, _, _, cx| {
                    a.navigate(
                        if a.page == Page::About {
                            a.previous
                        } else {
                            Page::About
                        },
                        cx,
                    )
                })),
            )
    }
    fn tabs(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut tabs = row()
            .flex_shrink_0()
            .gap(px(if self.compact { 2. } else { 9. }))
            .border_b_1()
            .border_color(p.line)
            .h(px(if self.compact { 46. } else { 58. }));
        for (page, text, glyph) in [
            (Page::Files, "Súbory", Glyph::Files),
            (Page::Mapping, "Mapovanie", Glyph::TableProperties),
            (Page::Filters, "Filtre", Glyph::Funnel),
            (Page::Time, "Časové výrezy", Glyph::Clock),
            (Page::Map, "Mapa", Glyph::MapPin),
        ] {
            let active = self.page == page;
            let count = match page {
                Page::Files => self.sources.len(),
                Page::Time if !self.pause_intervals => self.timings.len(),
                _ => 0,
            };
            tabs = tabs.child(
                row()
                    .h_full()
                    .gap_1()
                    .border_b_2()
                    .border_color(if active { p.accent } else { p.bg })
                    .child(
                        action(("page", page as usize), glyph, text)
                            .when(self.compact, |b| b.small())
                            .ghost()
                            .compact()
                            .text_color(if active { p.accent } else { p.subtle })
                            .on_click(cx.listener(move |a, _, _, cx| a.navigate(page, cx))),
                    )
                    .when(count > 0, |v| v.child(tag(count.to_string(), active, p))),
            );
        }
        if self.result.is_some() || self.job.is_some() {
            let name = if self.job.is_some() {
                "Priebeh"
            } else {
                "Výsledky"
            };
            tabs = tabs.child(spring()).child(
                action("show-result", Glyph::ChartColumn, name)
                    .small()
                    .ghost()
                    .tooltip("Posledné spracovanie")
                    .on_click(cx.listener(|a, _, _, cx| a.navigate(Page::Results, cx))),
            );
        }
        tabs
    }
    fn content(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        if self.page == Page::Map {
            return col()
                .flex_1()
                .min_h_0()
                .bg(p.bg)
                .child(
                    div()
                        .px(px(if self.compact { 20. } else { 29. }))
                        .child(self.tabs(cx)),
                )
                .child(self.map_page(cx))
                .when_some(self.message.as_ref(), |v, (msg, _)| {
                    v.child(
                        row()
                            .bg(p.tinted)
                            .px_5()
                            .py_2()
                            .gap_2()
                            .child(icon(Glyph::Check, 15., p.accent))
                            .child(label(msg.clone())),
                    )
                });
        }
        let page = match self.page {
            Page::Files => self.files_page(cx),
            Page::Mapping => self.mapping_page(cx),
            Page::Filters => self.filter_page(cx),
            Page::Time => self.time_page(cx),
            Page::Log => self.log_page(cx),
            Page::About => self.about_page(cx),
            Page::Output => self.output_page(cx),
            Page::Results => self.result_page(cx),
            Page::Map => unreachable!(),
        };
        let transient = matches!(
            self.page,
            Page::About | Page::Log | Page::Output | Page::Results
        );
        col()
            .flex_1()
            .min_h_0()
            .bg(p.bg)
            .child(
                div()
                    .px(px(if self.compact { 20. } else { 29. }))
                    .child(self.tabs(cx)),
            )
            .child(
                col()
                    .id(("page-scroll", self.page as usize))
                    .flex_1()
                    .min_h_0()
                    .child(
                        col()
                            .p(px(if self.compact { 20. } else { 30. }))
                            .gap_4()
                            .flex_shrink_0()
                            .w_full()
                            .when(transient, |v| {
                                v.child(
                                    row().child(
                                        action("back", Glyph::ArrowLeft, "Späť")
                                            .small()
                                            .ghost()
                                            .on_click(cx.listener(|a, _, _, cx| {
                                                a.navigate(a.previous, cx)
                                            })),
                                    ),
                                )
                            })
                            .child(page),
                    )
                    .overflow_y_scrollbar(),
            )
            .when_some(self.message.as_ref(), |v, (message, _)| {
                v.child(
                    row()
                        .bg(p.tinted)
                        .px_5()
                        .py_2()
                        .gap_2()
                        .child(icon(Glyph::Check, 15., p.accent))
                        .child(label(message.clone())),
                )
            })
    }
    fn geometry(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        if matches!(self.task, Mode::Area | Mode::Points) {
            return self.coverage_sidebar(cx);
        }
        let height = px(if self.compact { 35. } else { 51. });
        let mut modes = col().gap(px(if self.compact { 5. } else { 7. }));
        for (i, (glyph, title, explanation)) in [
            (Glyph::Route, "Úseky po trase", "Začiatok každého úseku"),
            (Glyph::Grid2x2, "Štvorce · stred", "Stred štvorcovej zóny"),
            (
                Glyph::MapPin,
                "Štvorce · prvý bod",
                "Pôvodná poloha merania",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let active = self.zone == i;
            let color = if active { p.accent } else { p.subtle };
            let locked = self.locked();
            let tile = row()
                .w_full()
                .h(height)
                .px_3()
                .gap_3()
                .border_1()
                .rounded(px(9.))
                .border_color(if active { p.accent } else { p.line })
                .bg(if active { p.tinted } else { p.bg })
                .child(icon(glyph, 19., color))
                .child(
                    col()
                        .flex_1()
                        .child(label(title).text_color(if active { color } else { p.ink }))
                        .when(!self.compact, |v| {
                            v.child(note(explanation, p).text_size(px(11.5)))
                        }),
                )
                .child(
                    row()
                        .size(px(15.))
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(if active { p.accent } else { p.muted_line })
                        .when(active, |v| {
                            v.child(div().size(px(9.)).rounded_full().bg(p.accent))
                        }),
                )
                .when(!locked, |v| v.hover(move |v| v.border_color(p.accent)));
            modes = modes.child(
                Button::new(("geometry", i))
                    .ghost()
                    .compact()
                    .p_0()
                    .h(height)
                    .w_full()
                    .disabled(locked)
                    .accessibility_label(if active {
                        format!("{title}, zvolené")
                    } else {
                        title.into()
                    })
                    .when(self.compact, |v| v.tooltip(explanation))
                    .child(tile)
                    .on_click(cx.listener(move |a, _, _, cx| {
                        if a.zone != i {
                            a.coverage.clear_span();
                        }
                        a.zone = i;
                        a.change(cx)
                    })),
            );
        }
        col()
            .gap(px(if self.compact { 8. } else { 13. }))
            .child(
                row()
                    .gap_2()
                    .child(icon(Glyph::SlidersHorizontal, 18., p.accent))
                    .child(
                        label("Nastavenia výpočtu")
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            )
            .child(modes)
            .child(self.editor(
                &self.form.size,
                if self.zone == 0 {
                    "Dĺžka úseku"
                } else {
                    "Strana štvorca"
                },
                "m",
                p,
            ))
            .child(if self.frequency() {
                pair(
                    self.editor(&self.form.bandwidth[0], "BW pre LTE", "± MHz", p),
                    self.editor(&self.form.bandwidth[1], "BW pre 5G", "± MHz", p),
                )
            } else if self.task.is_coverage() {
                self.coverage_thresholds(cx)
            } else {
                pair(
                    self.editor(&self.form.rsrp, "Hranica RSRP", "dBm", p),
                    self.editor(&self.form.sinr, "Hranica SINR", "dB", p),
                )
            })
    }
    fn destinations(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut v = col().gap(px(if self.compact { 4. } else { 8. })).child(
            row()
                .gap_2()
                .child(icon(Glyph::FileOutput, 18., p.accent))
                .child(
                    label("Výstupné súbory")
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(spring())
                .child(
                    tool("edit-files", Glyph::SquarePen, "Upraviť výstupné cesty")
                        .disabled(self.locked())
                        .on_click(cx.listener(|a, _, _, cx| a.navigate(Page::Output, cx))),
                ),
        );
        let paths = self.paths(cx);
        for (i, title) in self.output_labels().into_iter().enumerate() {
            let custom = !value(&self.current_outputs()[i], cx).is_empty();
            let text = if self.sources.is_empty() && !custom {
                filename(&paths[i]).replacen("merania", "…", 1)
            } else {
                filename(&paths[i])
            };
            v = v.child(
                row()
                    .gap_2()
                    .child(
                        col()
                            .gap(px(2.))
                            .flex_1()
                            .child(label(title))
                            .child(note(text, p).truncate().text_ellipsis_middle()),
                    )
                    .child(
                        tool(("destination", i), Glyph::FolderOpen, paths[i].clone())
                            .disabled(self.locked())
                            .on_click(
                                cx.listener(move |a, _, w, cx| a.save_dialog(Some(i), w, cx)),
                            ),
                    ),
            );
        }
        if let Some(path) = self.workbook_path(cx) {
            v = v.child(
                row()
                    .gap_2()
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .child(label("Excel"))
                            .child(note(filename(&path), p).truncate().text_ellipsis_middle()),
                    )
                    .child(
                        tool("workbook-dest", Glyph::FolderOpen, path)
                            .disabled(self.locked())
                            .on_click(cx.listener(|a, _, w, cx| {
                                a.coverage_dialog(coverage::File::Workbook, w, cx)
                            })),
                    ),
            );
        }
        if self
            .current_outputs()
            .iter()
            .all(|f| value(f, cx).is_empty())
        {
            v = v.child(
                note("Uložia sa vedľa prvého vstupného CSV.", p)
                    .text_size(px(12.))
                    .mt_1(),
            );
        }
        v
    }
    pub(super) fn run_bar(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut body = col()
            .flex_shrink_0()
            .gap(px(11.))
            .p(px(if self.compact { 14. } else { 22. }))
            .border_t_1()
            .border_color(p.line)
            .bg(p.panel);
        if let Some(job) = &self.job {
            let stopping = job.stop.is_cancelled();
            let committing = job.stop.is_committing();
            let status = if stopping {
                "Ruším spracovanie…".to_string()
            } else if committing {
                "Ukladám výstupy…".to_string()
            } else {
                format!("Spracúvam · {} %", job.percent)
            };
            body = body
                .child(row().child(label(job.phase)).child(spring()).child(note(
                    format!("{:.1} s", job.start.elapsed().as_secs_f32()),
                    p,
                )))
                .child(
                    div().rounded_full().w_full().h(px(5.)).bg(p.line).child(
                        div()
                            .rounded_full()
                            .h_full()
                            .bg(p.accent)
                            .w(relative(job.percent as f32 / 100.)),
                    ),
                )
                .child(
                    row()
                        .h(px(42.))
                        .gap_2()
                        .child(label(status).text_color(p.accent))
                        .child(spring())
                        .child(
                            Button::new("cancel-job")
                                .outline()
                                .label("Zrušiť")
                                .accessibility_label("Zrušiť spracovanie")
                                .disabled(stopping || committing)
                                .on_click(cx.listener(|app, _, _, cx| {
                                    if let Some(job) = &app.job {
                                        job.stop.cancel();
                                        cx.notify();
                                    }
                                })),
                        ),
                );
        } else {
            let condition = self.config(cx);
            let ready = condition.is_ok();
            if let Some(e) = &self.error {
                body = body.child(
                    row()
                        .items_start()
                        .gap_2()
                        .child(icon(Glyph::CircleAlert, 17., p.error))
                        .child(
                            note(e.clone(), p)
                                .text_color(p.error)
                                .flex_1()
                                .line_clamp(4),
                        )
                        .child(
                            tool("dismiss-error", Glyph::X, "Zavrieť")
                                .small()
                                .on_click(cx.listener(|a, _, _, cx| a.change(cx))),
                        ),
                );
            } else {
                let desc = condition.err().map_or_else(
                    || "Pripravené na spracovanie".to_string(),
                    |e| e.to_string(),
                );
                body = body.child(
                    row()
                        .gap_2()
                        .child(icon(
                            if ready {
                                Glyph::CircleCheck
                            } else {
                                Glyph::CircleDashed
                            },
                            16.,
                            if ready { p.accent } else { p.subtle },
                        ))
                        .child(
                            note(desc, p)
                                .min_w_0()
                                .flex_1()
                                .line_clamp(3)
                                .text_color(if ready { p.accent } else { p.subtle }),
                        ),
                );
            }
            body = body.child(
                action("process", Glyph::Play, "Spustiť spracovanie")
                    .primary()
                    .w_full()
                    .h(px(43.))
                    .disabled(!ready || self.locked())
                    .on_click(cx.listener(|a, _, w, cx| a.start(w, cx))),
            );
        }
        body
    }
    fn sidebar(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        col()
            .w(px(if self.compact { 324. } else { 355. }))
            .flex_shrink_0()
            .min_h_0()
            .bg(p.panel)
            .border_l_1()
            .border_color(p.line)
            .child(
                col()
                    .id("options-scroll")
                    .flex_1()
                    .min_h_0()
                    .child(
                        col()
                            .flex_shrink_0()
                            .p(px(if self.compact { 14. } else { 22. }))
                            .gap(px(if self.compact { 10. } else { 21. }))
                            .child(self.geometry(cx))
                            .child(rule(p))
                            .child(self.destinations(cx)),
                    )
                    .overflow_y_scrollbar(),
            )
            .child(self.run_bar(cx))
    }
}
impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Cx) -> impl IntoElement {
        if std::mem::take(&mut self.focus_page) {
            self.focus.focus(window, cx);
        }
        let size = window.bounds().size;
        self.compact = size.width < px(1120.) || size.height < px(760.);
        let p = Palette::new(cx);
        col()
            .track_focus(&self.focus)
            .key_context("Measurements")
            .size_full()
            .overflow_hidden()
            .bg(p.bg)
            .text_color(p.ink)
            .text_size(px(14.))
            .line_height(px(20.))
            .on_action(cx.listener(|a, _: &OpenCsv, w, cx| {
                a.navigate(Page::Files, cx);
                a.pick(List::Main, w, cx)
            }))
            .on_action(cx.listener(|a, _: &Run, w, cx| a.start(w, cx)))
            .on_action(cx.listener(|a, _: &ShowLog, _, cx| a.navigate(Page::Log, cx)))
            .on_action(cx.listener(|a, _: &About, _, cx| a.navigate(Page::About, cx)))
            .on_action(cx.listener(|a, _: &Quit, _, cx| {
                if !a.locked() {
                    cx.quit()
                } else {
                    a.flash("Počkaj na dokončenie spracovania.", cx)
                }
            }))
            .on_key_down(cx.listener(|a, e: &KeyDownEvent, _, cx| {
                if a.page == Page::Map {
                    match e.keystroke.key.as_str() {
                        "escape" => a.close_map(cx),
                        "left" => a.move_map_selection(-1, cx),
                        "right" => a.move_map_selection(1, cx),
                        "+" | "=" => a.map_zoom(2., cx),
                        "-" => a.map_zoom(0.5, cx),
                        "0" => {
                            a.fit_map();
                            cx.notify();
                        }
                        _ => {}
                    }
                    return;
                }
                if e.keystroke.key == "escape"
                    && matches!(
                        a.page,
                        Page::Log | Page::About | Page::Results | Page::Output
                    )
                {
                    a.navigate(a.previous, cx)
                }
            }))
            .child(self.header(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.content(cx))
                    .when(self.page != Page::Map, |v| v.child(self.sidebar(cx))),
            )
    }
}

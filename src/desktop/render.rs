use super::*;
use gpui_kit::TestSupportExt;

use gpui_kit::{Focusable, KeyBinding, KeyDownEvent, component::scroll::ScrollableElement};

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
                MenuItem::action("Pokračovať na ďalší krok", Run),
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
    let mut mark = row().gap(px(3.)).h(px(26.));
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

use gpui_kit::{Image, ImageFormat, img};
use std::sync::LazyLock;

pub(super) static SCENES: LazyLock<[Arc<Image>; 4]> = LazyLock::new(|| {
    [
        include_bytes!("../../assets/area.svg").as_slice(),
        include_bytes!("../../assets/route.svg"),
        include_bytes!("../../assets/points.svg"),
        include_bytes!("../../assets/hills.svg"),
    ]
    .map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec())))
});

impl Desktop {
    fn rail(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let width = if self.compact { 220. } else { 258. };
        let pad = if self.compact { 20. } else { 30. };
        let step = self.current_step();
        let checked = self.checked_now(cx);
        let visited = self
            .checked
            .as_ref()
            .filter(|v| v.config.task() == self.task);
        let current = self.current_result(cx);
        let allowed = [
            true,
            step > 1 || !self.sources.is_empty(),
            visited.is_some() || step >= 3,
            visited.is_some_and(|v| v.accepted) || step >= 4,
            self.result.is_some(),
        ];
        let complete = [
            step > 1 || !self.sources.is_empty(),
            visited.is_some() && self.file_hint(cx).is_none(),
            checked.is_some_and(|v| v.accepted),
            current,
            current,
        ];
        let warnings = checked.is_some_and(|v| v.report.needs_confirmation());
        let mut steps = col().px(px(pad - 6.)).gap_0();
        for (i, (title, sub)) in [
            (
                "Výber úlohy",
                if step == 1 {
                    "Čo chcete vytvoriť?"
                } else {
                    self.task_name()
                },
            ),
            (
                if step == 1 || self.reporting() {
                    "Podklady"
                } else {
                    "Súbory"
                },
                if step == 1 {
                    "Podľa vybranej úlohy"
                } else if self.reporting() {
                    "Merania a šablóna"
                } else {
                    "Merania a podklady"
                },
            ),
            (
                "Kontrola dát",
                if warnings {
                    "S upozorneniami"
                } else if checked.is_some() {
                    "Skontrolované"
                } else if visited.is_some() {
                    "Treba skontrolovať"
                } else {
                    "Priradenie sietí"
                },
            ),
            (
                "Nastavenia",
                if self.frequency() {
                    "Frekvencie a pásma"
                } else if self.compact {
                    "Prahy signálu"
                } else {
                    "Podmienky pokrytia"
                },
            ),
            (
                if step == 1 {
                    "Výstup"
                } else if self.reporting() {
                    "Protokol"
                } else {
                    "Výsledky"
                },
                if step == 1 {
                    "CSV alebo XLSX"
                } else if !current && self.result.is_some() {
                    "Predošlý výpočet"
                } else if self.unsaved() {
                    "Na uloženie"
                } else if self.reporting() {
                    if self.result.is_some() {
                        "Uložené XLSX"
                    } else {
                        "Uloženie XLSX"
                    }
                } else {
                    "Mapa a výstupy"
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let active = step == i + 1;
            let done = complete[i] && !active;
            let enabled = allowed[i] && !self.locked();
            let color = if active || done { p.accent } else { p.subtle };
            let circle = row()
                .size(px(32.))
                .rounded_full()
                .flex_shrink_0()
                .justify_center()
                .text_color(if active { p.bg } else { color })
                .border_1()
                .border_color(if active { p.accent } else { p.muted_line })
                .when(active, |v| v.bg(p.accent))
                .when(done, |v| {
                    v.bg(p.tinted).child(icon(Glyph::Check, 16., color))
                })
                .when(!done, |v| v.child(label((i + 1).to_string())));
            let contents = row()
                .w_full()
                .h_full()
                .gap(px(12.))
                .px(px(6.))
                .rounded(px(9.))
                .child(circle)
                .child(
                    col()
                        .flex_1()
                        .gap(px(2.))
                        .child(
                            label(title)
                                .text_size(px(15.))
                                .text_color(color)
                                .when(active, |v| v.font_weight(FontWeight::BOLD)),
                        )
                        .child(note(sub, p).text_size(px(12.5)).truncate()),
                );
            steps = steps.child(
                Button::new(("step", i))
                    .ghost()
                    .compact()
                    .p_0()
                    .w_full()
                    .h(px(48.))
                    .disabled(!enabled)
                    .accessibility_label(format!("Krok {} · {title} · {sub}", i + 1))
                    .child(contents)
                    .on_click(cx.listener(move |a, _, _, cx| {
                        a.navigate(Page::STEPS[i], cx);
                    })),
            );
            if i < 4 {
                steps = steps.child(
                    div()
                        .ml(px(22.))
                        .w(px(1.))
                        .h(px(if self.compact { 10. } else { 22. }))
                        .bg(if done {
                            p.accent.opacity(0.45)
                        } else {
                            p.muted_line.opacity(0.68)
                        }),
                );
            }
        }
        col()
            .h_full()
            .w(px(width))
            .flex_shrink_0()
            .bg(p.rail)
            .border_r_1()
            .border_color(p.line)
            .child(
                col()
                    .px(px(pad))
                    .pt(px(if self.compact { 22. } else { 34. }))
                    .child(brand(p))
                    .child(
                        label(if step == 1 {
                            "VÝBER ÚLOHY"
                        } else if self.reporting() {
                            "PROTOKOL XLSX"
                        } else if self.unsaved() {
                            "ROZPRACOVANÉ"
                        } else if self.result.is_some() {
                            "VYHODNOTENIE"
                        } else {
                            "NOVÉ MERANIE"
                        })
                        .mt(px(if self.compact { 27. } else { 44. }))
                        .mb_3()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.subtle),
                    ),
            )
            .child(steps)
            .child(spring())
            .child(
                img(SCENES[3].clone())
                    .w_full()
                    .h(px(width * 0.7))
                    .flex_shrink_0()
                    .when(p.dark, |v| v.opacity(0.72)),
            )
    }

    fn header(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        row()
            .flex_shrink_0()
            .px(px(if self.compact { 20. } else { 34. }))
            .gap_2()
            .h(px(if self.compact { 53. } else { 66. }))
            .text_color(p.subtle)
            .child(label(format!("Krok {} z 5", self.current_step())))
            .when(self.page != Page::Welcome, |v| {
                v.child(tag(self.task_name(), true, p))
            })
            .child(spring())
            .when(
                self.page != Page::Welcome || !self.sources.is_empty(),
                |v| {
                    v.child(
                        action(
                            "reset",
                            Glyph::Plus,
                            if self.reporting() {
                                "Nový protokol"
                            } else {
                                "Nové meranie"
                            },
                        )
                        .ghost()
                        .disabled(self.locked())
                        .on_click(cx.listener(|a, _, _, cx| a.ask_reset(false, cx))),
                    )
                },
            )
            .child(self.jump(
                "help",
                Glyph::CircleQuestionMark,
                "Potrebujem poradiť",
                Page::Help,
                cx,
            ))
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
                tool("log", Glyph::Logs, "Technický denník")
                    .disabled(self.locked())
                    .on_click(cx.listener(|a, _, _, cx| {
                        if a.page == Page::Log {
                            a.back(cx)
                        } else {
                            a.navigate(Page::Log, cx)
                        }
                    })),
            )
    }

    fn progress_page(&self, j: &Job, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let (heading, sub) = match j.operation {
            Operation::Check if self.reporting() => (
                "Kontrolujem podklady protokolu",
                "Overujem šablónu Excelu, dáta a priradenie sietí.",
            ),
            Operation::Calculate if self.reporting() => (
                "Pripravujem protokol",
                "Po výpočte si prezriete hodnoty v kópii šablóny.",
            ),
            Operation::Save if self.reporting() => (
                "Ukladám protokol",
                "Ukladám vyplnenú kópiu XLSX. Vstupná šablóna zostane zachovaná.",
            ),
            Operation::Check => (
                "Kontrolujem údaje",
                "Overujem súbory a priradenia bez zápisu výsledkov.",
            ),
            Operation::Calculate => (
                "Počítam výsledky",
                "Pred uložením si budete môcť pozrieť výsledky aj mapu.",
            ),
            Operation::Save => (
                "Ukladám výsledky",
                "Pripravujem výstupy vo vybraných priečinkoch.",
            ),
        };
        let stopping = j.stop.is_cancelled();
        col()
            .gap_5()
            .child(intro(heading, sub, p))
            .when_some(j.file.as_ref(), |v, path| {
                v.child(
                    row()
                        .gap_2()
                        .child(icon(Glyph::FileSpreadsheet, 17., p.accent))
                        .child(label(filename(path)).truncate().text_ellipsis_middle()),
                )
            })
            .child(
                row()
                    .child(section(j.phase))
                    .child(spring())
                    .child(label(format!("{} %", j.percent))),
            )
            .child(
                div().rounded_full().w_full().h(px(7.)).bg(p.line).child(
                    div()
                        .rounded_full()
                        .h_full()
                        .bg(p.accent)
                        .w(relative(j.percent as f32 / 100.)),
                ),
            )
            .child(
                row()
                    .child(note(format!("{:.1} s", j.start.elapsed().as_secs_f32()), p))
                    .child(spring())
                    .child(
                        Button::new("cancel-job")
                            .outline()
                            .label(if stopping { "Ruším…" } else { "Zrušiť" })
                            .disabled(stopping || j.stop.is_committing())
                            .on_click(cx.listener(|a, _, _, cx| {
                                if let Some(j) = &a.job {
                                    j.stop.cancel();
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .child(self.phases(&j.steps, j.start.elapsed().as_secs_f64(), false, p))
    }
    fn reset_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let title = if self.closing {
            "Ukončiť aplikáciu?"
        } else if self.reporting() {
            "Začať nový protokol?"
        } else {
            "Začať nové meranie?"
        };
        let sub = if self.closing {
            "Po zatvorení sa neuložené výsledky stratia."
        } else if self.reporting() {
            "Vymažú sa iba podklady a výsledok tohto protokolu. Ostatné úlohy a súbory na disku zostanú zachované."
        } else {
            "Zoznam súborov a výber na mape sa vyprázdnia. Súbory na disku zostanú nezmenené."
        };
        col()
            .gap_4()
            .child(intro(title, sub, p))
            .when(self.closing && self.any_unsaved(), |v| v.child(self.pending_links(cx)))
            .when(!self.closing && self.unsaved(), |v| {
                v.child(notice(if self.reporting() { "Protokol ste ešte neuložili. Ak si ho chcete ponechať, vráťte sa a vyberte Uložiť protokol." } else { "Výsledky ste ešte neuložili. Ak si ich chcete ponechať, vráťte sa k nim a vyberte Uložiť výsledky." }, true, p)).child(
                    row().child(
                        self.jump(
                            "reset-review",
                            Glyph::ChartColumn,
                            if self.reporting() {"Vrátiť sa k protokolu"} else {"Vrátiť sa k výsledkom"},
                            Page::Results,
                            cx,
                        )
                        .outline(),
                    ),
                )
            })
            .when(!self.closing, |v| v.child(note("Pri opakovaní zachováme typ merania, technológiu, prahy, korekcie a veľkosť zón alebo polomer. Filtre, stĺpce, čas a cesty nastavíme nanovo.", p)))
            .child(
                row()
                    .gap_3()
                    .child(
                        Button::new("reset-discard")
                            .outline()
                            .label(if self.closing {
                                "Zavrieť bez uloženia"
                            } else {
                                "Začať odznova"
                            })
                            .on_click(cx.listener(|a, _, w, cx| a.reset(false, w, cx))),
                    )
                    .when(!self.closing, |v| {
                        v.child(
                            Button::new("reset-reuse")
                                .primary()
                                .label("Použiť nastavenia")
                                .on_click(cx.listener(|a, _, w, cx| a.reset(true, w, cx))),
                        )
                    }),
            )
    }

    fn problem(&self, message: &str, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let detail = message.to_string();
        let display = if self.reporting() && self.page == Page::Files {
            self.concise_input_error(message, cx)
        } else {
            detail.clone()
        };
        let advice = match self.page {
            Page::Files if self.reporting() && self.error_part.is_some() => match self.error_part {
                Some(protocol::Part::Template) => {
                    "V riadku Šablóna protokolu vyberte Vymeniť a zvoľte správny vzor XLSX."
                }
                Some(protocol::Part::Grid) => {
                    "Skontrolujte kód obce alebo vymeňte mriežku za CSV so stredmi zón v UTM 34N."
                }
                _ => {
                    "Pri označenom meraní vyberte Upraviť. Skontrolujte súbor, jeho stĺpce a nastavenia merania."
                }
            },
            Page::Pdf => {
                "Skontrolujte označené pole a cestu k súboru PDF. Výpočet máte stále k dispozícii."
            }
            Page::Output if self.reporting() => {
                "Zvoľte iný názov kópie XLSX alebo zatvorte otvorený výstup v Exceli. Protokol zostal v aplikácii."
            }
            Page::Output => {
                "Zatvorte otvorený výstup v Exceli alebo zvoľte iný názov a skúste znova. Výpočet zostal v aplikácii."
            }
            Page::Review => {
                "Opravte označený vstup a zopakujte kontrolu. Pôvodné merania zostali nezmenené."
            }
            Page::Settings => "Skontrolujte označené pole alebo sa vráťte ku kontrole dát.",
            _ => "Opravte údaj a zopakujte posledný krok.",
        };
        row()
            .items_start()
            .gap_3()
            .p_3()
            .bg(p.error.opacity(0.08))
            .rounded(px(11.))
            .child(icon(Glyph::CircleAlert, 20., p.error))
            .child(
                col()
                    .flex_1()
                    .gap_1()
                    .child(label(display).text_color(p.error))
                    .child(note(advice, p)),
            )
            .child(
                tool("copy-error", Glyph::Copy, "Skopírovať podrobnosti chyby").on_click(
                    cx.listener(move |a, _, _, cx| {
                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(detail.clone()));
                        a.flash("Podrobnosti chyby sú skopírované.", cx);
                    }),
                ),
            )
            .child(
                tool("dismiss-error", Glyph::X, "Zavrieť hlásenie").on_click(cx.listener(
                    |a, _, _, cx| {
                        a.error = None;
                        cx.notify();
                    },
                )),
            )
    }
    fn footer(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut v = row()
            .gap_3()
            .flex_shrink_0()
            .border_t_1()
            .border_color(p.line)
            .py(px(if self.compact { 10. } else { 16. }))
            .child(
                action(
                    "back",
                    Glyph::ArrowLeft,
                    if self.page == Page::Reset {
                        "Zrušiť"
                    } else {
                        "Späť"
                    },
                )
                .large()
                .ghost()
                .disabled(self.locked())
                .on_click(cx.listener(|a, _, _, cx| a.back(cx))),
            )
            .child(spring());
        match self.page {
            Page::Files => {
                if let Some(hint) = self.file_hint(cx) {
                    v = v
                        .child(icon(Glyph::CircleDashed, 17., p.subtle))
                        .child(note(hint, p));
                } else {
                    v = v.child(
                        action(
                            "inspect",
                            Glyph::ArrowRight,
                            if self.reporting() {
                                "Skontrolovať podklady"
                            } else {
                                "Skontrolovať dáta"
                            },
                        )
                        .large()
                        .primary()
                        .disabled(self.locked())
                        .on_click(cx.listener(|a, _, w, cx| a.check(w, cx))),
                    );
                }
            }
            Page::Review => match self.checked_now(cx) {
                None => {
                    v = v.child(
                        action("recheck", Glyph::RefreshCw, "Zopakovať kontrolu")
                            .large()
                            .primary()
                            .disabled(self.locked() || self.loading)
                            .on_click(cx.listener(|a, _, w, cx| a.check(w, cx))),
                    )
                }
                Some(checked) if checked.report.blocked.is_some() => {
                    v = v.child(
                        self.jump(
                            "fix-inputs",
                            Glyph::Files,
                            "Opraviť vstupy",
                            Page::Files,
                            cx,
                        )
                        .large()
                        .primary(),
                    );
                }
                Some(checked) => {
                    let warn = checked.report.needs_confirmation();
                    if warn {
                        v = v.child(
                            note(
                                if self.compact {
                                    "S upozorneniami"
                                } else {
                                    "Skontrolujte dosah na výsledok."
                                },
                                p,
                            )
                            .text_color(p.warn),
                        );
                    }
                    v = v.child(
                        action(
                            "continue",
                            Glyph::ArrowRight,
                            if warn {
                                "Pokračovať s upozorneniami"
                            } else {
                                "Prejsť na nastavenia"
                            },
                        )
                        .when(warn, |b| b.large().outline())
                        .when(!warn, |b| b.large().primary())
                        .disabled(self.locked())
                        .on_click(cx.listener(|a, _, _, cx| a.accept_check(cx))),
                    );
                }
            },
            Page::Settings => {
                if self.unsaved() {
                    v = v.child(
                        note(
                            if self.reporting() {
                                "Nahradíte neuložený protokol."
                            } else {
                                "Nový výpočet nahradí neuložený výsledok."
                            },
                            p,
                        )
                        .text_color(p.warn),
                    );
                }
                v = v.child(
                    action(
                        "process",
                        Glyph::Play,
                        if self.checked_now(cx).is_some_and(|c| c.accepted) {
                            if self.reporting() {
                                "Pripraviť protokol"
                            } else {
                                "Vypočítať výsledky"
                            }
                        } else if self.reporting() {
                            "Skontrolovať a pripraviť"
                        } else {
                            "Skontrolovať a vypočítať"
                        },
                    )
                    .large()
                    .primary()
                    .disabled(self.locked() || self.loading)
                    .on_click(cx.listener(|a, _, w, cx| a.start(w, cx))),
                );
            }
            Page::Results => {
                if let Some(done) = &self.result {
                    let same = self.current_result(cx);
                    if !same {
                        v = v.child(
                            self.jump(
                                "results-fix",
                                Glyph::SlidersHorizontal,
                                "Nastavenia",
                                Page::Settings,
                                cx,
                            )
                            .outline(),
                        );
                    }
                    v = v.child(
                        self.jump(
                            "paths",
                            Glyph::Download,
                            if !same {
                                if self.reporting() {
                                    "Uložiť pôvodný protokol"
                                } else {
                                    "Uložiť pôvodný výpočet"
                                }
                            } else if done.saved.is_empty() {
                                if self.reporting() {
                                    "Uložiť protokol"
                                } else {
                                    "Uložiť výsledky"
                                }
                            } else {
                                "Uložiť znova"
                            },
                            Page::Output,
                            cx,
                        )
                        .large()
                        .when(done.map.is_some(), |b| b.outline())
                        .when(done.map.is_none(), |b| b.primary()),
                    );
                    if done.map.is_some() {
                        v = v.child(
                            self.jump("results-map", Glyph::Map, "Pozrieť na mape", Page::Map, cx)
                                .large()
                                .primary(),
                        );
                    }
                }
            }
            Page::Pdf => {
                let replace = !self.collisions.is_empty();
                if replace {
                    v = v.child(
                        Button::new("pdf-keep")
                            .outline()
                            .label("Zmeniť cestu")
                            .on_click(cx.listener(|a, _, _, cx| {
                                a.collisions.clear();
                                cx.notify()
                            })),
                    );
                }
                v = v.child(
                    action(
                        if replace { "pdf-confirm" } else { "pdf-export" },
                        Glyph::Download,
                        if replace {
                            "Prepísať PDF"
                        } else {
                            "Uložiť PDF"
                        },
                    )
                    .primary()
                    .large()
                    .disabled(self.locked())
                    .on_click(cx.listener(move |a, _, _, cx| a.save_pdf(replace, cx))),
                );
            }
            Page::Output => {
                if !self.collisions.is_empty() {
                    v = v
                        .child(
                            Button::new("keep-existing")
                                .outline()
                                .label("Zmeniť cestu")
                                .on_click(cx.listener(|a, _, _, cx| {
                                    a.collisions.clear();
                                    cx.notify();
                                })),
                        )
                        .child(
                            action(
                                "confirm-replace",
                                Glyph::FileOutput,
                                if self.reporting() {
                                    "Prepísať tento súbor"
                                } else {
                                    "Prepísať uvedené súbory"
                                },
                            )
                            .large()
                            .primary()
                            .on_click(cx.listener(|a, _, _, cx| a.save(true, cx))),
                        );
                } else {
                    v = v.child(
                        action(
                            "export",
                            Glyph::Download,
                            if self.error.is_some() {
                                "Skúsiť znova"
                            } else if self.reporting() {
                                "Uložiť XLSX"
                            } else if let Some(done) = &self.result
                                && done.task().is_coverage()
                            {
                                done.csv.save_label()
                            } else {
                                "Uložiť súbory"
                            },
                        )
                        .large()
                        .primary()
                        .disabled(
                            self.locked() || self.result.as_ref().is_some_and(|r| !r.csv.valid()),
                        )
                        .on_click(cx.listener(|a, _, _, cx| a.save(false, cx))),
                    );
                }
            }
            Page::Filters | Page::Mapping | Page::Time => {
                v = v.child(
                    action("recheck", Glyph::RefreshCw, "Skontrolovať dáta")
                        .large()
                        .primary()
                        .disabled(self.locked() || self.loading)
                        .on_click(cx.listener(|a, _, w, cx| a.check(w, cx))),
                );
            }
            _ => {}
        }
        v
    }

    fn content(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let body = if let Some(j) = &self.job {
            self.progress_page(j, cx)
        } else {
            match self.page {
                Page::Welcome => self.welcome(cx),
                Page::Files => self.files_page(cx),
                Page::Review => self.review_page(cx),
                Page::Settings => self.settings_page(cx),
                Page::Mapping => self.mapping_page(cx),
                Page::Filters => self.filter_page(cx),
                Page::Time => self.time_page(cx),
                Page::Log => self.log_page(cx),
                Page::About => self.about_page(cx),
                Page::Output => self.output_page(cx),
                Page::Pdf => self.pdf_page(cx),
                Page::Results => self.result_page(cx),
                Page::Help => self.help_page(cx),
                Page::Reset => self.reset_page(cx),
                Page::Map => unreachable!(),
            }
        };
        let pad = px(if self.compact { 20. } else { 38. });
        let column = || {
            col()
                .w_full()
                .max_w(px(if self.page == Page::Welcome {
                    856.
                } else {
                    918.
                }))
                .px(pad)
        };
        row().size_full().items_start().child(self.rail(cx)).child(
            col()
                .flex_1()
                .h_full()
                .min_h_0()
                .child(self.header(cx))
                .child(
                    col()
                        .id(("page-scroll", self.page as usize))
                        .flex_1()
                        .min_h_0()
                        .test_support()
                        .child(
                            col()
                                .id("scroll-inner")
                                .flex_1()
                                .min_h_0()
                                .items_center()
                                .when(self.page == Page::Welcome, |v| v.child(spring()))
                                .child(
                                    column()
                                        .pt(px(if self.compact { 7. } else { 19. }))
                                        .pb(px(24.))
                                        .flex_shrink_0()
                                        .child(body),
                                )
                                .when(self.page == Page::Welcome, |v| {
                                    v.child(spring()).child(spring())
                                })
                                .overflow_y_scrollbar(),
                        ),
                )
                .child(
                    col().items_center().flex_shrink_0().child(
                        column()
                            .when_some(self.message.as_ref(), |v, (msg, _)| {
                                v.child(notice(msg.clone(), false, p).mb_2())
                            })
                            .when_some(
                                self.error.as_ref().filter(|_| {
                                    !matches!(
                                        self.page,
                                        Page::Log | Page::About | Page::Help | Page::Reset
                                    )
                                }),
                                |v, err| {
                                    v.child(
                                        col()
                                            .id("problem")
                                            .max_h(px(128.))
                                            .mb_2()
                                            .child(self.problem(err, cx))
                                            .overflow_y_scrollbar(),
                                    )
                                },
                            )
                            .when(self.page != Page::Welcome && self.job.is_none(), |v| {
                                v.child(self.footer(cx))
                            }),
                    ),
                ),
        )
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
                if a.locked() {
                    return;
                }
                a.navigate(Page::Files, cx);
                a.pick(List::Main, w, cx)
            }))
            .on_action(cx.listener(|a, _: &Run, w, cx| a.start(w, cx)))
            .on_action(cx.listener(|a, _: &ShowLog, _, cx| {
                if !a.locked() {
                    a.navigate(Page::Log, cx)
                }
            }))
            .on_action(cx.listener(|a, _: &About, _, cx| {
                if !a.locked() {
                    a.navigate(Page::About, cx)
                }
            }))
            .on_action(cx.listener(|a, _: &Quit, _, cx| {
                if a.any_unsaved() && !a.locked() {
                    a.ask_reset(true, cx);
                } else if !a.locked() {
                    cx.quit()
                } else {
                    a.flash("Počkajte na dokončenie spracovania.", cx)
                }
            }))
            .on_key_down(cx.listener(|a, e: &KeyDownEvent, w, cx| {
                if a.page == Page::Map {
                    if a.zone_search.read(cx).focus_handle(cx).is_focused(w)
                        || a.map_color.read(cx).focus_handle(cx).is_focused(w)
                    {
                        if e.keystroke.key == "escape" {
                            a.focus.focus(w, cx);
                        }
                        return;
                    }
                    match e.keystroke.key.as_str() {
                        "escape" => a.escape_map(cx),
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
                if e.keystroke.key == "escape" {
                    a.back(cx);
                }
            }))
            .child(if self.page == Page::Map {
                col()
                    .size_full()
                    .child(self.map_page(cx))
                    .when_some(self.message.as_ref(), |v, (message, _)| {
                        v.child(notice(message.clone(), false, p))
                    })
            } else {
                self.content(cx)
            })
    }
}

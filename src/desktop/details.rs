use super::*;

impl Desktop {
    pub(super) fn checklist(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let count = self.sources.len();
        let loaded = self.sources.iter().filter(|s| s.schema.is_some()).count();
        let names = self.columns.each_ref().map(|m| m.names(cx));
        let mapped = self
            .sources
            .iter()
            .filter(|s| {
                let Some(schema) = &s.schema else {
                    return false;
                };
                if self.task.is_coverage() {
                    return engine::validate_coverage_mapping(schema, &self.coverage_mapping(cx))
                        .is_ok();
                }
                let kind = if !self.frequency() {
                    0
                } else if s.technology == "lte" {
                    1
                } else if s.technology == "5g" {
                    2
                } else {
                    return false;
                };
                engine::validate_mapping(
                    schema,
                    &names[kind],
                    self.frequency().then(|| s.input(cx)).as_ref(),
                )
                .is_ok()
            })
            .count();
        let windows = self.timings.len();
        let applied = self
            .timings
            .iter()
            .filter(|t| t.applied(cx).is_some())
            .count();
        let mut checks = vec![
            (
                "Načítané hlavičky CSV",
                format!("{loaded} / {count}"),
                loaded == count && !self.loading,
                Page::Files,
            ),
            (
                "Povinné stĺpce",
                format!("{mapped} / {count}"),
                mapped == count && !self.loading,
                Page::Mapping,
            ),
        ];
        if self.frequency() {
            let tech = self
                .sources
                .iter()
                .filter(|s| !s.technology.is_empty())
                .count();
            checks.push((
                "Zvolená technológia",
                format!("{tech} / {count}"),
                tech == count,
                Page::Files,
            ));
        } else if self.task == Mode::Zones && self.mobile {
            checks.push((
                "Súbory NSA LTE",
                self.nsa.len().to_string(),
                !self.nsa.is_empty(),
                Page::Files,
            ));
        } else if self.task.is_coverage() {
            let f = &self.coverage;
            let mut required = |title, ready| {
                checks.push((
                    title,
                    if ready { "Vybrané" } else { "Chýba" }.into(),
                    ready,
                    Page::Files,
                ));
            };
            if self.task == Mode::Area {
                required("Mriežka UTM 34N", !value(&f.grid, cx).is_empty());
            }
            if self.workbook_path(cx).is_some() {
                required(
                    "Šablóna XLSX",
                    !value(self.coverage_field(coverage::File::Template), cx).is_empty(),
                );
                if self.task == Mode::Area {
                    required("Merania GSM", !f.gsm.is_empty());
                    if f.technology != Technology::Lte {
                        required("Merania LTE", !f.lte.is_empty());
                    }
                }
            }
            if self.task == Mode::Points && f.technology == Technology::Nsa && !f.lte.is_empty() {
                checks.push((
                    "Dvojice 5G a LTE",
                    format!("{} / {count}", f.lte.len()),
                    f.lte.len() == count,
                    Page::Files,
                ));
            }
        }
        checks.push((
            "Časové výrezy",
            if self.pause_intervals {
                "Vypnuté".to_owned()
            } else if windows == 0 {
                "Bez výrezov".to_owned()
            } else {
                format!("{applied} / {windows}")
            },
            self.pause_intervals || windows == applied,
            Page::Time,
        ));
        let mut body = col().gap_1().px_3().py_2().rounded(px(11.)).bg(p.panel);
        for (i, (title, detail, ready, page)) in checks.into_iter().enumerate() {
            let glyph = if ready {
                Glyph::CircleCheck
            } else {
                Glyph::CircleDashed
            };
            let text = row()
                .w_full()
                .gap_2()
                .child(icon(glyph, 15., if ready { p.accent } else { p.subtle }))
                .child(note(title, p).text_color(p.ink))
                .child(spring())
                .child(note(detail.clone(), p));
            if page != Page::Files {
                body = body.child(
                    Button::new(("review", i))
                        .ghost()
                        .w_full()
                        .px_1()
                        .accessibility_label(format!("{title} · {detail}"))
                        .child(text.child(icon(Glyph::ChevronRight, 14., p.subtle)))
                        .on_click(cx.listener(move |a, _, _, cx| a.navigate(page, cx))),
                );
            } else {
                body = body.child(text.px_1().pr(px(26.)).h(px(28.)));
            }
        }
        col().gap_2().child(label("Kontrola vstupov")).child(body)
    }

    pub(super) fn phases(&self, steps: &[Step], duration: f64, complete: bool, p: Palette) -> Div {
        let mut list = panel(p).px_4().py_2();
        for (i, step) in steps.iter().enumerate() {
            if step.label == "Dokončené" {
                continue;
            }
            let end = steps.get(i + 1).map(|s| s.start.as_secs_f64());
            let active = end.is_none() && !complete;
            let seconds = (end.unwrap_or(duration) - step.start.as_secs_f64()).max(0.);
            let elapsed = if seconds >= 1. {
                format!("{seconds:.2} s")
            } else {
                format!("{:.0} ms", seconds * 1000.)
            };
            list = list.child(
                row()
                    .gap_2()
                    .py_1()
                    .child(icon(
                        if active { Glyph::Loader } else { Glyph::Check },
                        15.,
                        p.accent,
                    ))
                    .child(note(step.label, p).text_color(if active { p.accent } else { p.ink }))
                    .child(spring())
                    .child(note(elapsed, p)),
            );
        }
        list
    }
}

impl Desktop {
    pub(super) fn output_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut v = col().gap_5().child(page_title(
            "Výstupné cesty",
            "Pri prázdnych poliach sa CSV uložia vedľa prvého vstupu a Excel vedľa výsledku so zónami alebo stanovišťami. Cesty môžeš zmeniť nezávisle.",
            p,
        ));
        let paths = self.paths(cx);
        for (i, title) in self.output_labels().into_iter().enumerate() {
            v = v.child(
                col()
                    .gap_2()
                    .child(label(title))
                    .child(
                        row()
                            .gap_2()
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.current_outputs()[i])
                                        .id(("output-path", i))
                                        .aria_label(format!("Výstupná cesta · {title}"))
                                        .disabled(self.locked()),
                                ),
                            )
                            .child(
                                action(("save-as", i), Glyph::FolderOpen, "Vybrať…")
                                    .outline()
                                    .disabled(self.locked())
                                    .on_click(cx.listener(move |a, _, w, cx| {
                                        a.save_dialog(Some(i), w, cx)
                                    })),
                            ),
                    )
                    .child(
                        row()
                            .gap_2()
                            .child(
                                note(paths[i].clone(), p)
                                    .flex_1()
                                    .truncate()
                                    .text_ellipsis_middle(),
                            )
                            .child(
                                self.copy_button(("copy-output", i), paths[i].clone(), cx)
                                    .small(),
                            ),
                    ),
            );
        }
        if self.workbook_path(cx).is_some() {
            v = v.child(self.coverage_file(coverage::File::Workbook, cx));
        }
        v.child(
            row()
                .gap_2()
                .child(
                    action("reset-paths", Glyph::RotateCcw, "Obnoviť automatické cesty")
                        .outline()
                        .disabled(self.locked())
                        .on_click(cx.listener(|a, _, w, cx| {
                            for field in a.current_outputs() {
                                field.update(cx, |v, cx| v.set_value("", w, cx));
                            }
                            if a.workbook_path(cx).is_some() {
                                a.coverage_field(coverage::File::Workbook)
                                    .update(cx, |v, cx| v.set_value("", w, cx));
                            }
                            a.change(cx);
                        })),
                )
                .child(spring())
                .child(
                    Button::new("paths-done")
                        .primary()
                        .label("Hotovo")
                        .on_click(cx.listener(|a, _, _, cx| a.navigate(a.previous, cx))),
                ),
        )
    }

    pub(super) fn log_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut v =
            col().gap_4().child(
                row()
                    .gap_2()
                    .child(heading("Technický denník"))
                    .child(spring())
                    .child(tool("erase-log", Glyph::Trash, "Vyčistiť denník").on_click(
                        cx.listener(|a, _, _, cx| {
                            a.logs.clear();
                            cx.notify()
                        }),
                    ))
                    .child(
                        tool("copy-log", Glyph::Copy, "Kopírovať denník").on_click(cx.listener(
                            |a, _, _, cx| {
                                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                    a.logs.join("\n"),
                                ));
                                a.flash("Denník skopírovaný.", cx);
                            },
                        )),
                    )
                    .child(
                        action("export-log", Glyph::Download, "Uložiť TXT")
                            .outline()
                            .disabled(self.busy_dialog)
                            .on_click(cx.listener(|a, _, w, cx| a.save_dialog(None, w, cx))),
                    ),
            );
        if self.logs.is_empty() {
            return v.child(note("Denník je prázdny.", p));
        }
        let mut messages = col().gap_1().p_3().bg(p.panel).rounded_lg();
        for line in self.logs.iter().rev() {
            messages = messages.child(
                note(line.clone(), p)
                    .font_family(cx.theme().mono_font_family.clone())
                    .when(line.contains("Chyba ·"), |v| v.text_color(p.error)),
            );
        }
        v = v.child(messages);
        v
    }

    pub(super) fn about_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let cmd = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl +"
        };
        let shortcuts = format!(
            "{cmd} O   Pridať CSV        {cmd} Enter   Spustiť        {cmd} L   Denník        Esc   Späť"
        );
        col().gap_5()
            .child(heading(format!("100mscript  ·  {}", env!("CARGO_PKG_VERSION"))))
            .child(note("Merania mobilných sietí sa vyhodnocujú priamo na tomto počítači.", p))
            .child(rule(p))
            .child(page_title(
                "Mapa",
                "Merania zobrazia body z CSV pred výpočtom. V režime Spolu sú modré body pôvodné merania nad výsledkom vybranej siete. Koliesko približuje, ťahanie posúva, kláves 0 zobrazí všetky body. Podklad Slovenska funguje offline.",
                p,
            ))
            .child(Button::new("about-basemap").ghost().small()
                .label("© OpenStreetMap contributors · ODbL 1.0 · Geofabrik")
                .on_click(|_,_,cx| cx.open_url("https://www.openstreetmap.org/copyright")))
            .child(page_title(
                "Pokrytie",
                "Vyber GSM, LTE, 5G NSA alebo 5G SA. Každá sieť má vlastný výsledok vonku aj vnútri. Chýbajúce merania sa počítajú ako nepokryté. V QGIS použi X_SJTSK a Y_SJTSK s EPSG 5514.",
                p,
            ))
            .child(page_title(
                "Trasa a štvorce",
                "Samostatné prejazdy sa zarovnajú podľa GPS. Rozdelený záznam môžeš spojiť v poradí súborov. Na mape vyber rozsah úsekov alebo časový výrez pre ďalší výpočet.",
                p,
            ))
            .child(page_title(
                "Územie a stanovištia",
                "Pre obec pridaj mriežku UTM 34N s počtom obyvateľov. Každá navštívená zóna sa započíta raz. Na stanovištiach patrí každému miestu samostatný súbor. Výsledky môžeš zapísať aj do kópie šablóny XLSX.",
                p,
            ))
            .child(page_title(
                "Pôvodné zóny",
                "Zachovávajú pôvodný formát CSV, výber podľa kanála a PCI, voliteľné dopĺňanie prázdnych úsekov aj časovú synchronizáciu NSA.",
                p,
            ))
            .child(page_title(
                "Frekvencie LTE + 5G",
                "Vyberie najsilnejšie meranie pre každú fyzickú frekvenciu v Hz. BW určuje odchýlku na každú stranu v MHz. Výsledky uloží osobitne pre LTE a 5G.",
                p,
            ))
            .child(rule(p))
            .child(note(shortcuts, p))
            .child(note("Jakub Vysocan  ·  Rust a GPUI", p))
    }
}

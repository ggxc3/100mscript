use super::*;

impl Desktop {
    fn dropzone(&self, which: List, cx: &Cx) -> impl IntoElement {
        let p = Palette::new(cx);
        let main = which == List::Main;
        let (title, details, button) = match which {
            List::Main => (
                "Pridaj merania",
                "Presuň sem CSV súbory alebo ich vyber z disku.",
                "Vybrať CSV",
            ),
            List::Nsa => (
                "NSA LTE",
                "Pridaj jeden alebo viac súborov na synchronizáciu.",
                "Vybrať LTE",
            ),
            List::Lte => (
                "Merania LTE",
                "Pridaj podporné merania vo formáte CSV.",
                "Vybrať LTE",
            ),
            List::Gsm => (
                "Merania GSM",
                "Pridaj súbory GSM pre protokol obce.",
                "Vybrať GSM",
            ),
            List::Rules => (
                "Vlastné filtre",
                "Presuň sem filtračné súbory vo formáte TXT.",
                "Vybrať filtre",
            ),
        };
        let id = which as usize;
        let locked = self.locked();
        row()
            .id(("drop", id))
            .w_full()
            .flex_shrink_0()
            .h(px(if main && !self.task.is_coverage() {
                206.
            } else {
                148.
            }))
            .relative()
            .overflow_hidden()
            .rounded(px(13.))
            .border_1()
            .border_color(p.accent.opacity(0.25))
            .bg(p.tinted)
            .drag_over::<ExternalPaths>(move |v, _, _, _| v.border_color(p.accent))
            .on_drop(cx.listener(move |app, paths: &ExternalPaths, w, cx| {
                app.add(which, paths.paths().to_vec(), w, cx)
            }))
            .when(main, |v| {
                v.child(
                    div().absolute().right(px(-32.)).top(px(-3.)).child(
                        svg()
                            .data(include_bytes!("../../assets/terrain.svg"))
                            .w(px(if self.compact { 260. } else { 320. }))
                            .h(px(210.))
                            .text_color(p.accent),
                    ),
                )
            })
            .child(
                col()
                    .relative()
                    .flex_1()
                    .gap(px(7.))
                    .px(px(26.))
                    .child(
                        div()
                            .text_size(px(if main { 23. } else { 17. }))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(note(details, p).max_w(px(if main { 318. } else { 440. })))
                    .child(
                        row().mt(px(11.)).child(
                            action(
                                ("browse", id),
                                if main { Glyph::FolderOpen } else { Glyph::Plus },
                                button,
                            )
                            .primary()
                            .disabled(locked)
                            .on_click(cx.listener(move |app, _, w, cx| app.pick(which, w, cx))),
                        ),
                    ),
            )
    }
    pub(super) fn file_list(&self, which: List, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let items: Vec<_> = match which {
            List::Main => self.sources.iter().map(|s| &s.path).collect(),
            List::Nsa => self.nsa.iter().collect(),
            List::Lte => self.coverage.lte.iter().collect(),
            List::Gsm => self.coverage.gsm.iter().collect(),
            List::Rules => self.current_filters().manual.iter().collect(),
        };
        if items.is_empty() {
            return col().child(self.dropzone(which, cx));
        }
        let selected = self.selection.iter().filter(|(k, _)| *k == which).count();
        let kind = which as usize;
        let locked = self.locked();
        let mut list = panel(p)
            .id(("list", kind))
            .drag_over::<ExternalPaths>(move |v, _, _, _| v.border_color(p.accent))
            .on_drop(cx.listener(move |app, paths: &ExternalPaths, w, cx| {
                app.add(which, paths.paths().to_vec(), w, cx)
            }))
            .child(
                row()
                    .px_3()
                    .py_2()
                    .gap_1()
                    .child(tag(format!("{} súb.", items.len()), true, p))
                    .child(spring())
                    .when(selected > 0, |v| {
                        v.child(
                            Button::new(("remove-selected", kind))
                                .small()
                                .ghost()
                                .icon(Glyph::Trash)
                                .label(format!("Odstrániť ({selected})"))
                                .disabled(locked)
                                .on_click(
                                    cx.listener(move |a, _, w, cx| a.remove(which, false, w, cx)),
                                ),
                        )
                    })
                    .when(which == List::Main, |v| {
                        v.child(
                            tool("reload", Glyph::RefreshCw, "Znova načítať hlavičky")
                                .small()
                                .disabled(locked || self.loading)
                                .on_click(cx.listener(|a, _, w, cx| a.reload(true, w, cx))),
                        )
                    })
                    .child(
                        tool(("clear", kind), Glyph::Trash, "Vyčistiť zoznam")
                            .small()
                            .disabled(locked)
                            .on_click(cx.listener(move |a, _, w, cx| a.remove(which, true, w, cx))),
                    )
                    .child(
                        action(("append", kind), Glyph::Plus, "Pridať")
                            .small()
                            .outline()
                            .disabled(locked)
                            .on_click(cx.listener(move |a, _, w, cx| a.pick(which, w, cx))),
                    ),
            );
        for (i, path) in items.into_iter().enumerate() {
            let id = kind * 1_000_000 + i;
            let source = (which == List::Main).then(|| &self.sources[i]);
            let key = (which, path.clone());
            let checked = self.selection.contains(&key);
            let name = filename(path);
            let mut item = col()
                .flex_shrink_0()
                .gap_3()
                .p_3()
                .border_t_1()
                .border_color(p.line)
                .when(checked, |v| v.bg(p.tinted))
                .child(
                    row()
                        .gap_3()
                        .child(
                            Checkbox::new(("select", id))
                                .checked(checked)
                                .accessibility_label(name.clone())
                                .disabled(locked)
                                .on_change(cx.listener(move |a, v: &bool, _, cx| {
                                    if *v {
                                        a.selection.insert(key.clone());
                                    } else {
                                        a.selection.remove(&key);
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(icon(
                            if which == List::Rules {
                                Glyph::FileText
                            } else {
                                Glyph::FileSpreadsheet
                            },
                            20.,
                            p.accent,
                        ))
                        .child(
                            col()
                                .flex_1()
                                .gap_1()
                                .child(label(name).truncate().text_ellipsis_middle())
                                .child(note(path.clone(), p).truncate().text_ellipsis_middle()),
                        )
                        .when_some(source.and_then(|s| s.schema.as_ref()), |v, s| {
                            v.child(tag(format!("{} stĺpcov", s.columns.len()), false, p))
                                .when(s.technology != "unknown", |v| {
                                    v.child(tag(s.technology.to_uppercase(), true, p))
                                })
                        })
                        .when(
                            which == List::Main
                                && self.task == Mode::Coverage
                                && self.zone == 0
                                && self.coverage.contiguous
                                && self.sources.len() > 1,
                            |v| {
                                v.child(
                                    tool(
                                        ("part-up", i),
                                        Glyph::ChevronLeft,
                                        "Presunúť časť jazdy vyššie",
                                    )
                                    .small()
                                    .disabled(locked || self.loading || i == 0)
                                    .on_click(cx.listener(
                                        move |a, _, w, cx| {
                                            if i > 0 && i < a.sources.len() {
                                                a.sources.swap(i, i - 1);
                                                a.coverage.clear_span();
                                                a.rebuild(false, w, cx);
                                                a.change(cx);
                                            }
                                        },
                                    )),
                                )
                            },
                        )
                        .child(self.folder_button(("open-file", id), path.clone()).small())
                        .child(
                            tool(("remove", id), Glyph::X, "Odstrániť zo zoznamu")
                                .small()
                                .disabled(locked)
                                .on_click(cx.listener(move |a, _, w, cx| {
                                    a.selection.retain(|(k, _)| *k != which);
                                    let name = match which {
                                        List::Main => a.sources[i].path.clone(),
                                        List::Nsa => a.nsa[i].clone(),
                                        List::Lte => a.coverage.lte[i].clone(),
                                        List::Gsm => a.coverage.gsm[i].clone(),
                                        List::Rules => a.current_filters().manual[i].clone(),
                                    };
                                    a.selection.insert((which, name));
                                    a.remove(which, false, w, cx);
                                })),
                        ),
                );
            if let Some(s) = source {
                if let Some(e) = &s.error {
                    item = item.child(note(e.clone(), p).text_color(p.error));
                }
                if self.frequency()
                    && let (Some(f), Some(plmn)) = (&s.frequency, &s.plmn)
                {
                    let mut tech = row().gap_1();
                    for (n, title) in ["lte", "5g"].iter().copied().enumerate() {
                        let active = s.technology == title;
                        let b = Button::new(("radio", i * 2 + n))
                            .label(title.to_uppercase())
                            .w(px(54.))
                            .disabled(locked)
                            .on_click(cx.listener(move |a, _, w, cx| {
                                a.sources[i].technology = title.into();
                                a.rebuild(false, w, cx);
                                a.change(cx);
                            }));
                        tech = tech.child(if active { b.primary() } else { b.outline() });
                    }
                    item = item.child(
                        row()
                            .gap_3()
                            .items_start()
                            .child(col().gap(px(6.)).child(label("Technológia")).child(tech))
                            .child(col().flex_1().child(self.dropdown(
                                f,
                                "Frekvencia v Hz",
                                "Vyber stĺpec",
                                false,
                            )))
                            .child(col().flex_1().child(self.dropdown(
                                plmn,
                                "PLMN",
                                "Automaticky",
                                true,
                            ))),
                    );
                }
            }
            list = list.child(item);
        }
        col().child(list)
    }

    pub(super) fn files_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut v = col()
            .gap(px(if self.compact { 12. } else { 19. }))
            .when(self.task.is_coverage(), |v| {
                v.child(self.coverage_header(cx))
            })
            .child(
                row()
                    .gap(px(10.))
                    .child(heading(if self.task.is_coverage() {
                        "Hlavné merania"
                    } else {
                        "Vstupné súbory"
                    }))
                    .when(self.task.is_coverage(), |v| {
                        v.child(tag(self.coverage.technology.label(), true, p))
                    })
                    .when(self.loading, |v| v.child(note("Načítavam stĺpce…", p))),
            )
            .child(self.file_list(List::Main, cx));
        if self.task.is_coverage() {
            v = v.child(self.coverage_options(cx));
        } else if self.frequency() {
            v = v.child(note(
                    "Pri každom súbore potvrď LTE alebo 5G. Pre LTE vyber Frequency, pre 5G SSRef. PLMN slúži na opravu MNC.",
                    p,
                ))
                .child(rule(p))
                .child(page_title(
                    "Výber meraní",
                    "Pre každého operátora, frekvenciu a technológiu sa v zóne použije najsilnejšie RSRP. Ostatné PCI sa uložia do samostatného stĺpca.",
                    p,
                ));
        } else {
            v = v.child(
                col()
                    .child(self.toggle(
                        "Synchronizovať 5G NR s NSA LTE",
                        "Priradí stav siete podľa času merania, MCC a MNC.",
                        self.mobile,
                        cx,
                        |a, b| a.mobile = b,
                    ))
                    .when(self.mobile, |v| {
                        v.child(
                            col()
                                .pb_4()
                                .gap_3()
                                .when(self.sources.iter().any(|s|s.schema.as_ref().is_some_and(|h|h.technology=="lte")), |v| v.child(
                                    row().items_start().gap_2().rounded_md().p_3().bg(p.faint)
                                        .child(icon(Glyph::TriangleAlert, 17., p.error))
                                        .child(note("Medzi hlavnými vstupmi je LTE. Pri synchronizácii sa zvyčajne používa hlavné meranie 5G NR a doplnkové NSA LTE. Skontroluj výber súborov.",p).flex_1())
                                ))
                                .child(self.file_list(List::Nsa, cx))
                                .child(div().w(px(210.)).child(self.editor(
                                    &self.form.tolerance,
                                    "Tolerancia času",
                                    "ms",
                                    p,
                                ))),
                        )
                    })
                    .child(rule(p))
                    .child(self.toggle(
                        "Doplniť prázdne zóny a úseky",
                        "Vygeneruje chýbajúce merania operátorov s RSRP −174 dBm.",
                        self.empty,
                        cx,
                        |a, b| a.empty = b,
                    ))
                    .when(self.empty, |v| {
                        v.child(rule(p)).child(self.toggle(
                            "Pridať vlastných operátorov",
                            "Zadaj MCC:MNC alebo MCC:MNC:PCI. Viac operátorov oddeľ medzerou.",
                            self.custom,
                            cx,
                            |a, b| a.custom = b,
                        ))
                    })
                    .when(self.empty && self.custom, |v| {
                        v.child(Input::new(&self.form.operators)
                            .id("operators")
                            .aria_label("Vlastní operátori")
                            .disabled(self.locked()))
                    }),
            );
        }
        let filters = self.current_filters();
        let n = if filters.disable_auto {
            0
        } else {
            self.auto_filters.len()
        };
        v = v.child(rule(p)).child(
            row()
                .gap_2()
                .child(icon(Glyph::ListFilter, 17., p.subtle))
                .child(note(
                    format!(
                        "Automatické filtre · {n}    /    Vlastné · {}",
                        if filters.manual_off {
                            0
                        } else {
                            filters.manual.len()
                        }
                    ),
                    p,
                ))
                .child(spring())
                .child(
                    Button::new("open-filters")
                        .label("Upraviť filtre")
                        .ghost()
                        .small()
                        .icon(Glyph::ChevronRight)
                        .on_click(cx.listener(|a, _, _, cx| a.navigate(Page::Filters, cx))),
                ),
        );
        if !self.sources.is_empty() {
            v = v.child(self.checklist(cx));
        }
        v
    }

    pub(super) fn filter_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let filters = self.current_filters();
        let description = if self.frequency() {
            "Pravidlá pre LTE a 5G kontrolujú zhodu operátora v strede a na oboch okrajoch pásma."
        } else {
            "Pri zhode viacerých filtrov má prednosť pravidlo s najväčším počtom splnených podmienok."
        };
        let mut v = col()
            .gap(px(10.))
            .child(page_title("Filtre", description, p))
            .child(self.toggle(
                "Použiť automatické filtre",
                "Načítajú sa z priečinkov filters a filtre_5G.",
                !filters.disable_auto,
                cx,
                |a, b| a.filters[a.task as usize].disable_auto = !b,
            ));
        if !filters.disable_auto {
            let mut list = panel(p).px_3().py_2().child(
                row()
                    .child(label(format!(
                        "Nájdené pravidlá · {}",
                        self.auto_filters.len()
                    )))
                    .child(spring())
                    .child(
                        tool("reload-rules", Glyph::RefreshCw, "Znova vyhľadať filtre")
                            .disabled(self.locked())
                            .on_click(cx.listener(|a, _, _, cx| {
                                a.refresh_filters();
                                cx.notify()
                            })),
                    ),
            );
            for (i, path) in self.auto_filters.iter().enumerate() {
                list = list.child(
                    row()
                        .gap_2()
                        .child(icon(Glyph::FileText, 14., p.subtle))
                        .child(note(filename(path), p).truncate().flex_1())
                        .child(self.folder_button(("filter", i), path.clone()).small()),
                );
            }
            v = v.child(list);
        }
        if !self.frequency() {
            v = v.child(self.toggle(
                if self.task.is_coverage() {
                    "Započítať zdieľanie siete"
                } else {
                    "Ponechať aj pôvodné riadky"
                },
                if self.task.is_coverage() {
                    "Ak filter zmení sieť, meranie pripíš aj pôvodnému operátorovi."
                } else {
                    "Pri zhode sa zachová pôvodné meranie aj jeho upravené verzie."
                },
                if self.task.is_coverage() {
                    self.coverage.share
                } else {
                    self.originals
                },
                cx,
                |a, b| {
                    if a.task.is_coverage() {
                        a.coverage.share = b
                    } else {
                        a.originals = b
                    }
                },
            ));
        }
        v.child(rule(p))
            .child(self.toggle(
                "Použiť vlastné filtre",
                "Dodatočné pravidlá zo súborov .txt.",
                !filters.manual_off,
                cx,
                |a, b| a.filters[a.task as usize].manual_off = !b,
            ))
            .when(!filters.manual_off, |v| {
                v.child(self.file_list(List::Rules, cx))
            })
    }
    pub(super) fn mapping_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut v = col().gap_4().child(
            row()
                .gap_3()
                .child(heading("Mapovanie stĺpcov"))
                .child(spring())
                .child(
                    action("auto-map", Glyph::RotateCcw, "Navrhnúť znova")
                        .small()
                        .outline()
                        .disabled(self.locked() || self.sources.is_empty())
                        .on_click(cx.listener(|a, _, w, cx| {
                            a.rebuild(true, w, cx);
                            a.change(cx);
                        })),
                ),
        );
        if self.sources.is_empty() {
            return v.child(note("Najprv pridaj vstupné súbory.", p));
        }
        if self.frequency() && self.sources.iter().any(|s| s.technology.is_empty()) {
            v = v.child(
                note(
                    "Na karte Súbory treba priradiť technológiu ku každému CSV.",
                    p,
                )
                .text_color(p.error),
            );
        }
        let mut names = [
            "Zemepisná šírka",
            "Zemepisná dĺžka",
            "Kanál / frekvencia",
            "PCI",
            "MCC",
            "MNC",
            "RSRP",
            "SINR · voliteľné",
        ];
        if self.task.is_coverage() {
            names[6] = if self.coverage.technology == Technology::Gsm {
                "Výkon GSM"
            } else {
                "RSRP"
            };
            if self.coverage.use_sinr {
                names[7] = "SINR";
            }
            let hint = if self.coverage.technology == Technology::Gsm {
                "Vyber TotalPower alebo SCHPower. Frequency sa uvádza v Hz. Pri GSM nepotrebuješ PCI ani SINR."
            } else {
                "Použi rovnaký druh signálu pre RSRP a SINR. Frequency a SSRef sú v Hz. Na stanovištiach sa v Exceli uvedú MHz."
            };
            v = v.child(note(hint, p));
        }
        for i in if self.frequency() {
            1..3
        } else if self.task.is_coverage() {
            3..4
        } else {
            0..1
        } {
            let cols = &self.columns[i];
            if cols.items.is_empty() {
                continue;
            }
            let title = [
                "Všetky súbory",
                "LTE",
                "5G",
                self.coverage.technology.label(),
            ][i];
            v = v.child(row().gap_2().child(label(title)).child(tag(
                format!("{} stĺpcov", cols.items.len()),
                false,
                p,
            )));
            let fields: Vec<_> = engine::KEYS
                .into_iter()
                .zip(names)
                .filter_map(|(k, title)| {
                    cols.fields.get(k).map(|state| {
                        self.dropdown(
                            state,
                            title,
                            if k == "sinr" {
                                "Bez SINR"
                            } else {
                                "Vyber stĺpec"
                            },
                            k == "sinr" && !(self.task.is_coverage() && self.coverage.use_sinr),
                        )
                    })
                })
                .collect();
            let mut fields = fields.into_iter();
            while let Some(left) = fields.next() {
                v = v.child(pair(left, fields.next().unwrap_or_else(div)));
            }
        }
        v = v
            .child(rule(p))
            .child(label("Kontrola vstupných hlavičiek"));
        for s in &self.sources {
            let kind = if !self.frequency() {
                0
            } else if s.technology == "lte" {
                1
            } else {
                2
            };
            let result = if let Some(schema) = &s.schema {
                if self.task.is_coverage() {
                    engine::validate_coverage_mapping(schema, &self.coverage_mapping(cx))
                } else {
                    engine::validate_mapping(
                        schema,
                        &self.columns[kind].names(cx),
                        self.frequency().then(|| s.input(cx)).as_ref(),
                    )
                }
                .map_err(|e| e.to_string())
            } else {
                Err(s
                    .error
                    .clone()
                    .unwrap_or_else(|| "Načítavam hlavičku…".to_owned()))
            };
            let name = filename(&s.path);
            v = v.child(
                row()
                    .gap_2()
                    .child(icon(
                        if result.is_ok() {
                            Glyph::CircleCheck
                        } else {
                            Glyph::CircleAlert
                        },
                        16.,
                        if result.is_ok() { p.accent } else { p.error },
                    ))
                    .child(
                        col()
                            .flex_1()
                            .child(label(name.clone()).truncate().text_ellipsis_middle())
                            .when_some(s.schema.as_ref(), |v, schema| {
                                v.child(
                                    note(
                                        format!(
                                            "{}  ·  hlavička v riadku {}",
                                            schema.encoding.to_uppercase(),
                                            schema.header_line + 1
                                        ),
                                        p,
                                    )
                                    .truncate(),
                                )
                            }),
                    )
                    .child(note("Kódovanie", p).flex_shrink_0())
                    .child(
                        div().w(px(150.)).flex_shrink_0().child(
                            Select::new(&s.encoding)
                                .accessibility_label(format!("Kódovanie · {name}"))
                                .w_full()
                                .disabled(self.locked() || self.loading),
                        ),
                    ),
            );
            if let Err(e) = result {
                v = v.child(note(e, p).text_color(p.error));
            }
        }
        v
    }

    pub(super) fn time_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let ready = self
            .timings
            .iter()
            .filter(|t| t.applied(cx).is_some())
            .count();
        let description = if self.zone == 0 && !matches!(self.task, Mode::Area | Mode::Points) {
            "Vyradia sa celé úseky zasiahnuté intervalom vrátane medzier medzi meraniami. Ostatné úseky si zachovajú pôvodné čísla."
        } else {
            "Vyradia sa merania v zadaných intervaloch vrátane začiatku aj konca."
        };
        let mut v = col()
            .gap_4()
            .child(page_title("Časové výrezy", description, p));
        if !self.timings.is_empty() {
            v = v.child(self.toggle(
                "Zohľadniť časové výrezy",
                "Pri vypnutí sa použije celá trasa. Zadané intervaly ostanú uložené v okne.",
                !self.pause_intervals,
                cx,
                |a, b| {
                    a.pause_intervals = !b;
                    a.calendar = None;
                },
            ));
        }
        if self.pause_intervals {
            return v.child(row().child(tag(
                format!("Vypnuté intervaly · {}", self.timings.len()),
                false,
                p,
            )));
        }
        v = v.child(
            row()
                .gap_2()
                .child(tag(format!("Aktívne · {ready}"), true, p))
                .child(tag(
                    format!("Nepotvrdené · {}", self.timings.len() - ready),
                    false,
                    p,
                ))
                .child(spring())
                .when(!self.timings.is_empty(), |v| {
                    v.child(
                        tool("clear-windows", Glyph::Trash, "Vymazať všetky intervaly")
                            .disabled(self.locked())
                            .on_click(cx.listener(|a, _, _, cx| {
                                a.timings.clear();
                                a.calendar = None;
                                a.change(cx)
                            })),
                    )
                }),
        );
        for (i, t) in self.timings.iter().enumerate() {
            let ok = t.applied(cx).is_some();
            let mut form = panel(p).p_4().gap_3().child(
                row()
                    .gap_2()
                    .child(label(format!("Interval {}", i + 1)))
                    .child(tag(if ok { "Aktívny" } else { "Nepotvrdený" }, ok, p))
                    .child(spring())
                    .child(
                        tool(("delete-time", i), Glyph::Trash, "Odstrániť interval")
                            .disabled(self.locked())
                            .on_click(cx.listener(move |a, _, _, cx| {
                                a.timings.remove(i);
                                a.calendar = None;
                                a.change(cx)
                            })),
                    ),
            );
            for (j, prefix) in [(0, "Od"), (2, "Do")] {
                form = form.child(
                    row().gap_3().child(label(prefix).w(px(25.))).child(pair(
                        self.date_field(i * 2 + j / 2, &t.fields[j], cx),
                        Input::new(&t.fields[j + 1])
                            .id(("time-input", i * 2 + j / 2))
                            .aria_label(format!(
                                "Čas {} · interval {}",
                                prefix.to_lowercase(),
                                i + 1
                            ))
                            .disabled(self.locked()),
                    )),
                );
            }
            v = v.child(
                form.child(
                    row()
                        .gap_2()
                        .child(note("Miestny čas · Europe/Bratislava", p))
                        .child(spring())
                        .child(
                            action(("confirm-time", i), Glyph::Check, "Použiť interval")
                                .outline()
                                .disabled(ok || self.locked())
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    match a.timings[i].draft(cx) {
                                        Ok(w) => {
                                            a.timings[i].confirmed = Some(w);
                                            a.change(cx)
                                        }
                                        Err(e) => a.fail(e),
                                    }
                                    cx.notify();
                                })),
                        ),
                ),
            );
        }
        v.child(
            row().child(
                action("add-time", Glyph::Plus, "Pridať interval")
                    .primary()
                    .disabled(self.locked())
                    .on_click(cx.listener(|a, _, w, cx| a.add_interval(w, cx))),
            ),
        )
    }
}

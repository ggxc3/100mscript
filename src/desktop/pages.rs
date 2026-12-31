use super::*;

pub(super) fn grid_like(s: &Source) -> bool {
    s.schema.as_ref().is_some_and(|s| {
        ["id", "pocetobyv", "xutm", "yutm"]
            .iter()
            .all(|k| s.columns.iter().any(|c| engine::token(c) == *k))
    })
}

impl Desktop {
    pub(super) fn sqc_lte_note(&self, list: List, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        row()
            .gap_2()
            .flex_wrap()
            .child(tag("LTE zo SQC", true, p))
            .child(note(
                "Každé meranie 5G má vlastné LTE v tom istom súbore.",
                p,
            ))
            .child(spring())
            .child(
                Button::new("other-lte")
                    .small()
                    .outline()
                    .label("Vybrať iné LTE")
                    .disabled(self.locked())
                    .on_click(cx.listener(move |a, _, w, cx| a.pick(list, w, cx))),
            )
    }

    fn dropzone(&self, which: List, cx: &Cx) -> impl IntoElement {
        let p = Palette::new(cx);
        let id = which as usize;
        let button = match which {
            List::Main => "Vybrať CSV alebo SQC",
            List::Nsa | List::Lte => "Vybrať merania LTE",
            List::Gsm => "Vybrať merania GSM",
            List::Rules => "Pridať pravidlá zo súboru TXT",
        };
        row()
            .id(("drop", id))
            .w_full()
            .flex_shrink_0()
            .h(px(if self.compact { 61. } else { 74. }))
            .px_3()
            .justify_center()
            .rounded(px(13.))
            .border_1()
            .border_color(p.accent.opacity(0.35))
            .bg(if which == List::Main {
                p.tinted
            } else {
                p.panel
            })
            .drag_over::<ExternalPaths>(move |v, _, _, _| v.border_color(p.accent).bg(p.faint))
            .on_drop(cx.listener(move |a, paths: &ExternalPaths, w, cx| {
                a.add(which, paths.paths().to_vec(), w, cx)
            }))
            .child(
                action(
                    ("browse", id),
                    if which == List::Rules {
                        Glyph::FileText
                    } else {
                        Glyph::FileSpreadsheet
                    },
                    button,
                )
                .ghost()
                .text_color(p.accent)
                .h_full()
                .w_full()
                .disabled(self.locked())
                .child(icon(Glyph::Plus, 17., p.accent))
                .on_click(cx.listener(move |a, _, w, cx| a.pick(which, w, cx))),
            )
    }

    pub(super) fn grid_row(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let path = value(&self.coverage.grid, cx);
        let empty = path.is_empty();
        let same = !empty && self.sources.iter().any(|s| s.path == path);
        let err = if same {
            Some("Rovnaký súbor je aj medzi meraniami. Vyberte samostatnú mriežku so stredmi zón.")
        } else {
            self.grid_error.as_deref()
        };
        let mut v = col()
            .gap_2()
            .child(
                row()
                    .gap_2()
                    .child(section("Mriežka územia"))
                    .child(tag("Povinné", false, p))
                    .child(
                        tool(
                            "grid-help",
                            Glyph::CircleQuestionMark,
                            "Ako vyzerá mriežka?",
                        )
                        .small()
                        .on_click(cx.listener(|a, _, _, cx| a.navigate(Page::Help, cx))),
                    ),
            )
            .child(note("CSV so zoznamom zón 100 × 100 m. Obsahuje ID, POCET_OBYV a súradnice stredov X_UTM a Y_UTM v UTM 34N.", p));
        let drop = row()
            .id("drop-grid")
            .w_full()
            .px_3()
            .gap_2()
            .h(px(if self.compact { 61. } else { 74. }))
            .border_1()
            .rounded(px(13.))
            .border_color(if err.is_some() {
                p.error
            } else {
                p.accent.opacity(0.35)
            })
            .bg(if empty { p.panel } else { p.bg })
            .drag_over::<ExternalPaths>(move |v, _, _, _| v.border_color(p.accent).bg(p.tinted))
            .on_drop(cx.listener(|a, paths: &ExternalPaths, w, cx| {
                match paths.paths() {
                    [path]
                        if path
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("csv")) =>
                    {
                        a.set_grid(path.to_string_lossy().into_owned(), w, cx)
                    }
                    _ => {
                        a.fail("Do poľa Mriežka územia presuňte jeden súbor CSV.");
                        cx.notify();
                    }
                }
            }))
            .when(!empty, |v| {
                v.child(icon(Glyph::Grid2x2, 19., p.accent))
                    .child(
                        col()
                            .flex_1()
                            .gap_1()
                            .child(label(filename(&path)).truncate().text_ellipsis_middle())
                            .child(
                                note(
                                    if self.grid_loading {
                                        "Kontrolujem stĺpce…".into()
                                    } else {
                                        path.clone()
                                    },
                                    p,
                                )
                                .truncate()
                                .text_ellipsis_middle(),
                            ),
                    )
                    .child(self.folder_button("grid-folder", path.clone()).small())
            })
            .child(
                action(
                    ("coverage-file", 0usize),
                    if empty {
                        Glyph::Grid2x2
                    } else {
                        Glyph::FolderOpen
                    },
                    if empty {
                        "Vybrať mriežku CSV"
                    } else if err.is_some() {
                        "Vybrať správnu mriežku"
                    } else {
                        "Vymeniť"
                    },
                )
                .when(empty, |b| {
                    b.ghost().text_color(p.accent).w_full().h_full().child(icon(
                        Glyph::Plus,
                        17.,
                        p.accent,
                    ))
                })
                .when(!empty, |b| b.outline())
                .disabled(self.locked())
                .on_click(
                    cx.listener(|a, _, w, cx| a.coverage_dialog(coverage::File::Grid, w, cx)),
                ),
            )
            .when(!empty, |v| {
                v.child(
                    tool("remove-grid", Glyph::X, "Odobrať mriežku")
                        .small()
                        .disabled(self.locked())
                        .on_click(cx.listener(|a, _, w, cx| a.set_grid(String::new(), w, cx))),
                )
            });
        v = v.child(drop);
        if let Some(message) = err {
            v = v.child(label(message.to_string()).text_color(p.error));
        }
        if !same
            && !empty
            && let Some(i) = self.sources.iter().position(grid_like)
        {
            v = v.child(
                row()
                    .gap_3()
                    .child(
                        note("Medzi meraniami je mriežka. Sú súbory zamenené?", p)
                            .text_color(p.warn),
                    )
                    .child(
                        action("swap-grid", Glyph::RefreshCw, "Zameniť súbory")
                            .outline()
                            .disabled(self.locked())
                            .on_click(cx.listener(move |a, _, w, cx| a.swap_grid(i, w, cx))),
                    ),
            );
        }
        if !empty && err.is_none() && !self.grid_loading {
            v = v.child(
                row()
                    .gap_4()
                    .child(div().w(px(189.)).flex_shrink_0().child(self.editor(
                        &self.coverage.code,
                        "Kód obce · voliteľné",
                        "",
                        p,
                    )))
                    .child(note("Zadajte KOD_OBEC aj s úvodnými nulami. Prázdne pole zahrnie všetky navštívené zóny.", p).flex_1()),
            );
        }
        v
    }

    pub(super) fn file_hint(&self, cx: &App) -> Option<&'static str> {
        if self.reporting() {
            return self.protocol_hint(cx);
        }
        if self.sources.is_empty() {
            return Some("Najprv pridajte meranie CSV alebo SQC.");
        }
        if self.loading || self.task == Mode::Area && self.grid_loading {
            return Some("Kontrolujem stĺpce…");
        }
        if self
            .sources
            .iter()
            .any(|s| s.error.is_some() && engine::is_sqc(&s.path))
        {
            return Some("Skontrolujte označené SQC a vybranú technológiu.");
        }
        if self.sources.iter().any(|s| s.error.is_some()) {
            return Some("Skontrolujte označené meranie alebo jeho kódovanie.");
        }
        if self.task == Mode::Area {
            let path = value(&self.coverage.grid, cx);
            if path.is_empty() {
                return Some("Pridajte mriežku územia.");
            }
            if self.grid_error.is_some()
                || self.sources.iter().any(|s| s.path == path || grid_like(s))
            {
                return Some("Opravte výber merania alebo mriežky.");
            }
        }
        if self.task.is_coverage()
            && self.needs_lte()
            && self.coverage.lte.is_empty()
            && self.sources.iter().all(|s| !s.sqc.is_empty())
            && !self.embedded_lte()
        {
            return Some("V meraní SQC chýba LTE. Pridajte zodpovedajúce LTE osobitne.");
        }
        if self.task == Mode::Points
            && self.needs_lte()
            && !self.coverage.lte.is_empty()
            && self.sources.len() != self.coverage.lte.len()
        {
            return Some("Spárujte každé 5G meranie s jedným LTE súborom.");
        }
        if self.task == Mode::Zones && self.mobile && self.nsa.is_empty() && !self.embedded_lte() {
            return Some("Pre synchronizáciu pridajte NSA LTE.");
        }
        if self.frequency()
            && self.sources.iter().any(|s| {
                s.technology.is_empty()
                    || (s.sqc.is_empty() && s.input(cx).frequency_column.is_empty())
            })
        {
            return Some("Pri každom súbore vyberte technológiu a frekvenciu v Hz.");
        }
        None
    }
    pub(super) fn file_list(&self, which: List, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let counts = if which == List::Main {
            self.checked_now(cx)
                .map(|v| v.report.source_rows.as_slice())
                .unwrap_or_default()
        } else {
            &[]
        };
        // A dual scanner recording is one item in this list but has two
        // logical inputs (and two row counts) in frequency mode.
        let counts: Vec<usize> = if self.frequency() && !counts.is_empty() {
            let mut rows = counts.iter();
            self.sources
                .iter()
                .map(|s| {
                    rows.by_ref()
                        .take(if s.technology == "both" { 2 } else { 1 })
                        .sum()
                })
                .collect()
        } else {
            counts.to_vec()
        };
        let items: Vec<_> = match which {
            List::Main => self.sources.iter().map(|s| &s.path).collect(),
            List::Nsa => self.nsa.iter().collect(),
            List::Lte => self.coverage.lte.iter().collect(),
            List::Gsm => self.coverage.gsm.iter().collect(),
            List::Rules => self.current_filters().files.iter().collect(),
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
                    .child(label(if which == List::Rules {
                        format!(
                            "Zapnuté filtre · {} z {}",
                            self.current_filters().enabled.len(),
                            items.len()
                        )
                    } else {
                        format!("Počet súborov · {}", items.len())
                    }))
                    .child(spring())
                    .when(which == List::Rules && items.len() > 1, |v| {
                        let all = self.current_filters().enabled.len() == items.len();
                        v.child(
                            Button::new("switch-all-rules")
                                .small()
                                .ghost()
                                .label(if all {
                                    "Vypnúť všetky"
                                } else {
                                    "Zapnúť všetky"
                                })
                                .disabled(locked)
                                .on_click(cx.listener(|a, _, _, cx| a.switch_all_rules(cx))),
                        )
                    })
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
                        .when(which != List::Rules, |v| {
                            v.child(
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
                        })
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
                                .child(note(path.clone(), p).truncate().text_ellipsis_middle())
                                .when_some(source.and_then(|s| s.schema.as_ref()), |v, s| {
                                    let mut meta = vec![];
                                    if let Some(date) = &s.sample_date {
                                        meta.push(format!("Dátum v meraní · {date}"));
                                    }
                                    if let Some(&n) = counts.get(i) {
                                        meta.push(format!("{} riadkov", count(n)));
                                    }
                                    v.when(!meta.is_empty(), |v| {
                                        v.child(note(meta.join("    ·    "), p))
                                    })
                                }),
                        )
                        .when_some(source.and_then(|s| s.schema.as_ref()), |v, s| {
                            let both = source.is_some_and(|s| {
                                s.sqc.len() == 2 && (!self.frequency() || s.technology == "both")
                            });
                            if both {
                                v.child(tag("SQC · LTE + 5G NR", true, p))
                            } else if s.encoding == "sqc" {
                                v.child(tag(
                                    if s.technology == "5g" {
                                        "SQC · 5G NR"
                                    } else {
                                        "SQC · LTE"
                                    },
                                    true,
                                    p,
                                ))
                            } else {
                                v.child(tag(format!("{} stĺpcov", s.columns.len()), false, p))
                                    .when(s.technology != "unknown", |v| {
                                        v.child(tag(s.technology.to_uppercase(), true, p))
                                    })
                            }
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
                        .when(which == List::Main, |v| {
                            v.child(
                                Button::new(("replace-source", i))
                                    .outline()
                                    .small()
                                    .disabled(locked)
                                    .label("Vymeniť")
                                    .on_click(
                                        cx.listener(move |a, _, w, cx| a.replace_source(i, w, cx)),
                                    ),
                            )
                        })
                        .when(which == List::Rules, |v| {
                            v.child(self.rule_controls(i, path, cx))
                        })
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
                                        List::Rules => a.current_filters().files[i].clone(),
                                    };
                                    a.selection.insert((which, name));
                                    a.remove(which, false, w, cx);
                                })),
                        ),
                );
            if which == List::Rules
                && let Some(detail) = self.rule_preview.as_ref().filter(|v| v.path == *path)
            {
                item = item.child(self.rule_details(detail, p));
            }
            if let Some(s) = source {
                if grid_like(s) {
                    item = item.child(notice(
                        "Toto vyzerá ako mriežka. Sem vložte merania signálu z prístroja.",
                        true,
                        p,
                    ));
                }
                if let Some(e) = &s.error {
                    item = item.child(note(e.clone(), p).text_color(p.error));
                }
                if self.frequency() && !s.sqc.is_empty() {
                    let mut controls = row().gap_2().flex_wrap().child(label("Merania zo SQC"));
                    for (n, (value, title)) in
                        [("both", "LTE + 5G"), ("lte", "LTE"), ("5g", "5G NR")]
                            .into_iter()
                            .enumerate()
                    {
                        if s.sqc.len() < 2 && s.technology != value {
                            continue;
                        }
                        let button = Button::new(("sqc-frequency", i * 3 + n))
                            .label(title)
                            .small()
                            .disabled(locked)
                            .on_click(cx.listener(move |app, _, w, cx| {
                                app.sources[i].technology = value.into();
                                app.rebuild(false, w, cx);
                                app.change(cx);
                                app.load_map_inputs(cx);
                            }));
                        controls = controls.child(if s.technology == value {
                            button.primary()
                        } else {
                            button.outline()
                        });
                    }
                    item = item
                        .child(controls.child(note("Frekvencie v Hz sa načítajú automaticky.", p)));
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
                                "Zvoľte stĺpec",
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

    pub(super) fn shortcuts(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let intervals = if self.pause_intervals {
            0
        } else {
            self.timings.len()
        };
        let short = self.page == Page::Files;
        row()
            .gap_1()
            .flex_wrap()
            .child(self.jump(
                "mapping",
                Glyph::TableProperties,
                if short {
                    "Stĺpce"
                } else {
                    "Stĺpce a kódovanie"
                },
                Page::Mapping,
                cx,
            ))
            .child(self.jump(
                "open-filters",
                Glyph::Funnel,
                if short { "Filtre" } else { "Filtre sietí" },
                Page::Filters,
                cx,
            ))
            .child(tag(self.filter_paths().len().to_string(), false, p))
            .child(self.jump(
                "time",
                Glyph::Clock,
                if short { "Čas" } else { "Časové intervaly" },
                Page::Time,
                cx,
            ))
            .when(intervals > 0, |v| {
                v.child(tag(intervals.to_string(), true, p))
            })
    }

    pub(super) fn files_page(&self, cx: &Cx) -> Div {
        if self.reporting() {
            return self.protocol_inputs(cx);
        }
        let p = Palette::new(cx);
        let (title, details, sub) = match self.task {
            Mode::Area => (
                "Pridajte meranie a mriežku",
                "Meranie určí silu signálu. Mriežka priradí body k zónam a doplní počet obyvateľov.",
                "Vložte pôvodné meranie CSV alebo SQC z ROMES. Pri 5G NSA sa LTE načíta z rovnakého SQC. K CSV pridajte samostatné LTE.",
            ),
            Mode::Coverage => (
                "Pridajte merania z jazdy",
                "Úseky alebo štvorce vytvoríme z polôh v meraní. Mriežku netreba.",
                "Pridajte CSV alebo SQC v poradí jazdy. Pri 5G NSA sa z jedného SQC načítajú obe technológie. K CSV pridajte samostatné LTE.",
            ),
            Mode::Points => (
                "Pridajte súbor pre každé stanovište",
                "Z polôh v každom súbore určíme stred a vyhodnotíme body v zadanom polomere.",
                "Na každé miesto vložte jeden súbor CSV alebo SQC. Pri 5G NSA doplňte k CSV aj LTE v rovnakom poradí. SQC môže obsahovať oboje.",
            ),
            Mode::Frequencies => (
                "Pridajte merania LTE alebo 5G",
                "Skontrolujeme priradenie operátora v strede a na okrajoch pásma.",
                "Z jedného SQC sa dajú načítať LTE aj 5G. Pri CSV vyberte frekvenciu v Hz zo stĺpca Frequency pre LTE alebo SSRef pre 5G.",
            ),
            Mode::Zones => (
                "Pridajte podklady pre pôvodné zóny",
                "Zachová sa pôvodný spôsob výpočtu aj formát oboch CSV.",
                "Pridajte CSV alebo SQC s polohou, sieťou, bunkou, frekvenciou alebo kanálom a výkonom signálu.",
            ),
        };
        let mut v = col()
            .gap(px(if self.compact { 13. } else { 19. }))
            .child(intro(title, details, p))
            .child(
                col()
                    .gap_2()
                    .child(
                        row()
                            .gap_2()
                            .child(section("Meranie z prístroja"))
                            .child(tag("Povinné", false, p))
                            .child(spring())
                            .when(!self.sources.is_empty(), |row| {
                                row.child(self.shortcuts(cx))
                            })
                            .child(self.jump(
                                "raw-map",
                                Glyph::Map,
                                if self.compact {
                                    "Mapa"
                                } else {
                                    "Ukázať na mape"
                                },
                                Page::Map,
                                cx,
                            )),
                    )
                    .child(note(sub, p))
                    .child(self.file_list(List::Main, cx)),
            );
        if self.task.is_coverage() {
            v = v.child(self.coverage_inputs(cx));
        }
        if matches!(self.task, Mode::Coverage | Mode::Zones | Mode::Frequencies)
            && !self.sources.is_empty()
        {
            v = v.child(self.geometry(cx));
        }
        if self.task == Mode::Zones {
            if self.has_sqc() {
                let mut stream = row().gap_2().flex_wrap().child(label("Meranie zo SQC"));
                for (id, kind, title) in
                    [(0usize, SqcStream::Lte, "LTE"), (1, SqcStream::Nr, "5G NR")]
                {
                    let button = Button::new(("sqc-zone", id))
                        .label(title)
                        .disabled(self.locked() || self.mobile || !self.available_in_sqc(kind))
                        .on_click(cx.listener(move |app, _, w, cx| {
                            app.sqc_stream = kind;
                            app.rebuild(false, w, cx);
                            app.change(cx);
                            app.load_map_inputs(cx);
                        }));
                    stream = stream.child(if self.zone_stream() == kind {
                        button.primary()
                    } else {
                        button.outline()
                    });
                }
                v = v.child(stream);
            }
            v = v.child(self.toggle_in(
                "Synchronizovať 5G NR s NSA LTE",
                "Porovnáme 5G s LTE podľa času a kódov siete. Zo SQC sa použijú oba záznamy.",
                self.mobile,
                cx,
                |a, b, w, cx| {
                    a.mobile = b;
                    if a.has_sqc() {
                        a.rebuild(false, w, cx);
                        a.load_map_inputs(cx);
                    }
                },
            ));
            if self.mobile {
                if self
                    .sources
                    .iter()
                    .any(|s| s.schema.as_ref().is_some_and(|h| h.technology == "lte"))
                {
                    v = v.child(notice("Medzi hlavnými vstupmi je LTE. Pri synchronizácii sa zvyčajne používa hlavné meranie 5G NR a doplnkové NSA LTE. Skontrolujte poradie.", true, p));
                }
                v = v
                    .child(section("Doplnkové merania NSA LTE"))
                    .child(if self.embedded_lte() {
                        self.sqc_lte_note(List::Nsa, cx)
                    } else {
                        self.file_list(List::Nsa, cx)
                    });
            }
        }
        v.when(self.sources.is_empty(), |v| {
            v.child(
                row()
                    .gap_2()
                    .flex_wrap()
                    .child(note("Súbory môžete aj presunúť do príslušného poľa.", p))
                    .child(spring())
                    .child(self.guide_link(cx)),
            )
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
            return v.child(note("Najprv pridajte vstupné súbory.", p));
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
                "Vyberte TotalPower alebo SCHPower. Frequency sa uvádza v Hz. Pri GSM nepotrebujete PCI ani SINR."
            } else {
                "Použite rovnaký druh signálu pre RSRP a SINR. Frequency a SSRef sú v Hz. Na stanovištiach sa v Exceli uvedú MHz."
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
                                "Zvoľte stĺpec"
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
                if self.frequency() && !s.sqc.is_empty() {
                    s.sqc_frequencies().try_for_each(|(schema, input)| {
                        let index = if input.technology == "lte" { 1 } else { 2 };
                        engine::validate_mapping(
                            schema,
                            &self.columns[index].names(cx),
                            Some(&input),
                        )
                    })
                } else if self.task.is_coverage() {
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
                                        if engine::is_sqc(&s.path) {
                                            "ROMES SQC · automatické načítanie".to_owned()
                                        } else {
                                            format!(
                                                "{}  ·  hlavička v riadku {}",
                                                schema.encoding.to_uppercase(),
                                                schema.header_line + 1
                                            )
                                        },
                                        p,
                                    )
                                    .truncate(),
                                )
                            }),
                    )
                    .when(!engine::is_sqc(&s.path), |v| {
                        v.child(note("Kódovanie", p).flex_shrink_0()).child(
                            div().w(px(150.)).flex_shrink_0().child(
                                Select::new(&s.encoding)
                                    .accessibility_label(format!("Kódovanie · {name}"))
                                    .w_full()
                                    .disabled(self.locked() || self.loading),
                            ),
                        )
                    }),
            );
            if let Err(e) = result {
                v = v.child(note(e, p).text_color(p.error));
            }
        }
        v
    }

    pub(super) fn cut_segments(&self) -> bool {
        self.zone == 0 && !matches!(self.task, Mode::Area | Mode::Points)
    }

    pub(super) fn cut_effect(&self) -> &'static str {
        if self.cut_segments() {
            "Vo všetkých trasách sa vynechajú celé úseky, ktorých sa čas výrezu dotkne, aj v medzerách medzi bodmi."
        } else {
            "Výrez platí pre všetky spracované súbory a siete. Vynechajú sa merania od začiatku po koniec vrátane oboch časov."
        }
    }

    pub(super) fn time_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let ready = self
            .timings
            .iter()
            .filter(|t| t.applied(cx).is_some())
            .count();
        let mut v = col()
            .gap_4()
            .child(page_title("Časové výrezy", self.cut_effect(), p));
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
        let unavailable = self.sources.is_empty() || self.loading;
        let hint = if self.sources.is_empty() {
            "Ak chcete vybrať čas na mape, pridajte CSV alebo SQC s polohou a časom merania."
        } else if self.loading {
            "Načítavam vstupné súbory…"
        } else {
            "Na mape vyberte dva body alebo kliknite na tunel. Časy sa doplnia z meraní."
        };
        v = v.child(
            panel(p)
                .p_4()
                .gap_2()
                .child(
                    label("Ktorú časť merania chcete vynechať?").font_weight(FontWeight::SEMIBOLD),
                )
                .child(note(hint, p))
                .child(
                    row()
                        .gap_2()
                        .child(
                            action("time-map", Glyph::Map, "Vybrať na mape")
                                .primary()
                                .disabled(self.locked() || unavailable)
                                .on_click(cx.listener(|a, _, _, cx| a.pick_time_on_map(None, cx))),
                        )
                        .child(
                            action("add-time", Glyph::Plus, "Zadať čas ručne")
                                .outline()
                                .disabled(self.locked())
                                .on_click(cx.listener(|a, _, w, cx| a.add_interval(w, cx))),
                        ),
                ),
        );
        if self.timings.is_empty() {
            return v;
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
                        action(("time-edit-map", i), Glyph::Map, "Zmeniť na mape")
                            .small()
                            .outline()
                            .disabled(self.locked() || unavailable)
                            .on_click(
                                cx.listener(move |a, _, _, cx| a.pick_time_on_map(Some(i), cx)),
                            ),
                    )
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
        v
    }
}

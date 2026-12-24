use super::*;
use gpui_kit::{Role, TestSupportExt};

// Show the numerator as well as a percentage. A zero denominator means
// there was no data for this technology, distinct from 0 % passing.
fn proportion(pass: usize, total: usize, p: Palette) -> Div {
    let mut cell = row().gap_3().flex_1();
    if total == 0 {
        return cell.child(spring()).child(note("—", p));
    }
    let part = pass as f32 / total as f32;
    cell = cell.child(
        div()
            .flex_1()
            .min_w_0()
            .h(px(6.))
            .rounded_full()
            .bg(p.line)
            .when(pass > 0, |v| {
                v.child(div().h_full().rounded_full().bg(p.accent).w(relative(part)))
            }),
    );
    cell.child(
        label(format!("{:.1} %", 100. * part).replace('.', ","))
            .text_right()
            .w(px(65.)),
    )
}

fn breakdown(done: &Finished, p: Palette) -> Div {
    let summary = &done.summary;
    if summary.exported_rows == 0 {
        return row()
            .p_4()
            .gap_3()
            .rounded(px(11.))
            .bg(p.panel)
            .child(icon(Glyph::Info, 19., p.subtle))
            .child(
                col()
                    .flex_1()
                    .gap_1()
                    .child(label("Bez výsledných meraní"))
                    .child(note("Skontrolujte GPS, RSRP, mapovanie a nastavené časové výrezy. Výstupy neobsahujú dátové riadky.", p)),
            );
    }
    let freq = !summary.frequency_stats.is_empty();
    let title = if freq {
        "Kontrola operátora"
    } else {
        "Pokrytie podľa operátora"
    };
    let section = col().gap_2().child(label(title));
    if freq
        && done
            .config()
            .filter_paths
            .as_ref()
            .is_none_or(Vec::is_empty)
    {
        let mut counts = row().gap_2();
        for r in &summary.frequency_stats {
            counts = counts.child(tag(
                format!("{} · {}", r.technology.to_uppercase(), r.rows),
                false,
                p,
            ));
        }
        return section.child(counts.child(note("Filtre boli vypnuté.", p)));
    }
    let names = if freq {
        ["Sieť", "Riadky", "Stred", "Aj okraje", "Zhoda s BW"]
    } else {
        [
            "MCC / MNC",
            "Spolu",
            "Vyhovuje",
            "Nevyhovuje",
            "Podiel vyhovujúcich",
        ]
    };
    let widths = [98., 66., 84., 88.];
    let mut head = row().py_2().gap_2();
    for (name, width) in names.iter().zip(widths) {
        head = head.child(note(*name, p).w(px(width)));
    }
    let mut table = panel(p)
        .px_3()
        .child(head.child(note(names[4], p).flex_1().text_right()));
    let add =
        |table: Div, i: usize, name: String, total: usize, a: usize, b: usize, pass: usize| {
            let text = format!(
                "{name} · {} {total} · {} {a} · {} {b}",
                names[1], names[2], names[3]
            );
            let mut entry = row().py_2().gap_2();
            for (text, width) in [name, total.to_string(), a.to_string(), b.to_string()]
                .into_iter()
                .zip(widths)
            {
                entry = entry.child(label(text).w(px(width)).truncate());
            }
            table.child(rule(p)).child(
                entry
                    .id(("breakdown", i))
                    .role(Role::Group)
                    .aria_label(text)
                    .child(proportion(pass, total, p))
                    .test_support(),
            )
        };
    for (i, r) in summary.operator_stats.iter().enumerate() {
        table = add(
            table,
            i,
            format!("{} / {}", r.mcc, r.mnc),
            r.good + r.bad,
            r.good,
            r.bad,
            r.good,
        );
    }
    for (i, r) in summary.frequency_stats.iter().enumerate() {
        table = add(
            table,
            i,
            r.technology.to_uppercase(),
            r.rows,
            r.matching,
            r.matching_bw,
            r.matching_bw,
        );
    }
    section.child(table)
}

impl Desktop {
    pub(super) fn result_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let Some(done) = &self.result else {
            return col().child(note("Zatiaľ bez výsledkov.", p));
        };
        let r = &done.summary;
        let cfg = done.config();
        let freq = done.task() == Mode::Frequencies;
        let protocol = done.draft.protocol_only();
        let same = self.current_result(cx);
        let title = match done.task() {
            _ if protocol && !done.saved.is_empty() => "Protokol je uložený",
            Mode::Area if protocol => "Protokol obce je pripravený",
            Mode::Points if protocol => "Protokol stanovíšť je pripravený",
            Mode::Area => "Pokrytie územia",
            Mode::Points => "Pokrytie stanovíšť",
            Mode::Coverage if done.segmented() => "Pokrytie trasy",
            Mode::Coverage => "Pokrytie štvorcov",
            Mode::Zones => "Pôvodné zóny",
            Mode::Frequencies => "Frekvencie LTE + 5G",
        };
        let name = title;
        let mut v = col().gap_4().child(
            row()
                .gap_3()
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(intro(name, done.settings.clone(), p)),
                )
                .child(self.pdf_button("results-pdf", cx).large()),
        );
        if let Some(path) = done.pdf.as_ref().and_then(|f| f.saved.as_deref()) {
            v = v.child(self.saved_pdf(path, p, cx));
        }
        if !same {
            v = v.child(notice("Zobrazujete posledný dokončený výpočet. Pre aktuálne vstupy a nastavenia zopakujte kontrolu dát a výpočet.", true, p));
        }
        if protocol {
            v = v
                .child(self.protocol_card(done, cx))
                .child(self.comparison(done, cx));
        } else if done.task().is_coverage() {
            v = v.child(self.comparison(done, cx));
        } else {
            v = v.child(breakdown(done, p));
        }
        if done.warnings {
            v = v.child(
                row()
                    .gap_2()
                    .rounded(px(11.))
                    .p_3()
                    .bg(p.amber)
                    .child(icon(Glyph::TriangleAlert, 18., p.warn))
                    .child(
                        label("Pri výpočte ste pokračovali s upozorneniami.")
                            .text_color(p.warn)
                            .flex_1(),
                    )
                    .when(same, |v| {
                        v.child(
                            self.jump(
                                "review-again",
                                Glyph::ListFilter,
                                "Skontrolovať dáta",
                                Page::Review,
                                cx,
                            )
                            .outline()
                            .small(),
                        )
                    }),
            );
        }
        if let Some(d) = &r.diagnostics {
            if let Some([a, b]) = d.longest_empty_range {
                let gap = if a == b {
                    format!("Prvý taký úsek má číslo {a}.")
                } else {
                    format!("Najdlhšia medzera je od úseku {a} po {b}.")
                };
                v = v.child(notice(format!("Úseky bez meraní pre všetky siete · {}. {gap} Započítali sa ako nepokryté.", d.empty_segments), false, p));
            }
            for w in &d.warnings {
                v = v.child(notice(w.clone(), true, p));
            }
        }
        if !protocol && !done.saved.is_empty() {
            let mut list = panel(p).px_4().child(
                row()
                    .py_2()
                    .gap_2()
                    .child(icon(Glyph::CircleCheck, 17., p.accent))
                    .child(label("Uložené súbory")),
            );
            for (i, path) in done.saved.iter().enumerate() {
                list = list.child(rule(p)).child(
                    row()
                        .py_2()
                        .gap_3()
                        .child(icon(Glyph::FileSpreadsheet, 18., p.accent))
                        .child(
                            col()
                                .flex_1()
                                .gap_1()
                                .child(label(filename(path)).truncate().text_ellipsis_middle())
                                .child(note(path.clone(), p).truncate().text_ellipsis_middle()),
                        )
                        .child(self.copy_button(("copy-result", i), path.clone(), cx))
                        .child(self.folder_button(("open-result", i), path.clone())),
                );
            }
            v = v.child(list);
        }
        if protocol {
            v = v.child(self.protocol_table(done, p));
        }
        v = v.child(
            row()
                .gap_2()
                .child(
                    action(
                        "result-details",
                        if self.result_details {
                            Glyph::ChevronDown
                        } else {
                            Glyph::ChevronRight
                        },
                        if self.result_details {
                            "Skryť podrobnosti"
                        } else {
                            "Podrobnosti výpočtu"
                        },
                    )
                    .ghost()
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.result_details = !a.result_details;
                        cx.notify();
                    })),
                )
                .child(spring())
                .child(note(
                    format!("Vypočítané za {:.2} s", done.seconds).replace('.', ","),
                    p,
                ))
                .child(tag(
                    if done.saved.is_empty() && done.pdf.as_ref().is_some_and(|f| f.saved.is_some())
                    {
                        if protocol {
                            "XLSX zatiaľ neuložené"
                        } else {
                            "CSV zatiaľ neuložené"
                        }
                    } else if done.saved.is_empty() {
                        "Zatiaľ neuložené"
                    } else {
                        "Uložené"
                    },
                    !done.saved.is_empty(),
                    p,
                )),
        );
        if !self.result_details {
            return v;
        }
        let mut metrics = row().gap_4().p_3().bg(p.panel).rounded(px(10.));
        let counts = if protocol {
            [
                ("Hlavné merania", cfg.input_file_paths.len()),
                (
                    "Doplnkové merania",
                    cfg.coverage.lte.input_file_paths.len()
                        + cfg.coverage.gsm.input_file_paths.len(),
                ),
                (
                    if done.task() == Mode::Points {
                        "Stanovištia"
                    } else {
                        "Zóny hlavného merania"
                    },
                    r.unique_zones,
                ),
            ]
        } else {
            [
                (
                    if done.task() == Mode::Points {
                        "Stanovištia"
                    } else if done.segmented() {
                        "Úseky v CSV"
                    } else {
                        "Zóny v CSV"
                    },
                    r.exported_zones,
                ),
                ("Operátori", r.unique_operators),
                ("Riadky v CSV", r.exported_rows),
            ]
        };
        for (key, n) in counts {
            metrics = metrics.child(
                col()
                    .flex_1()
                    .gap_1()
                    .id(key)
                    .role(Role::Group)
                    .aria_label(format!("{key} · {n}"))
                    .child(note(key, p))
                    .child(heading(count(n)).text_color(p.accent))
                    .test_support(),
            );
        }
        v = v.child(self.preset_control(cfg, cx)).child(metrics);
        let mut details = col().gap_2();
        if let Some(d) = &r.diagnostics {
            for (k, n) in [
                ("Načítané riadky", d.read),
                ("Neplatné riadky", d.invalid),
                ("Mimo mriežky", d.outside_grid),
                ("Mimo obce", d.outside_municipality),
                ("Mimo polomeru", d.outside_radius),
                ("5G NSA bez potvrdenia LTE vonku", d.missing_anchor),
            ] {
                if n > 0 {
                    details = details.child(
                        row()
                            .child(note(k, p))
                            .child(spring())
                            .child(label(n.to_string())),
                    );
                }
            }
            for (reason, count) in &d.invalid_by_reason {
                details = details.child(
                    row()
                        .pl_3()
                        .child(note(reason.clone(), p))
                        .child(spring())
                        .child(label(count.to_string())),
                );
            }
            for example in &d.examples {
                details = details.child(note(example.clone(), p));
            }
        }
        for (key, n) in [
            ("Doplnené riadky", r.generated_rows),
            ("Opravené MNC", r.corrected_mnc),
            ("Časové intervaly", done.config().time_windows.len()),
            ("Vyradené merania", r.excluded_measurements),
            ("Vyradené zóny alebo úseky", r.excluded_zones),
        ] {
            if !freq && key == "Opravené MNC"
                || (protocol || !r.include_empty_zones) && key == "Doplnené riadky"
            {
                continue;
            }
            details = details.child(
                row()
                    .child(note(key, p))
                    .child(spring())
                    .child(label(n.to_string())),
            );
        }
        if let Some(percent) = r.coverage_percent {
            details = details.child(
                row()
                    .child(note("Pokrytie mriežky", p))
                    .child(spring())
                    .child(label(format!("{percent:.2} %"))),
            );
        }
        v.child(details)
            .child(label("Čas jednotlivých krokov"))
            .child(self.phases(&done.steps, done.seconds, true, p))
            .child(
                row().child(
                    action(
                        "again",
                        Glyph::ArrowLeft,
                        if protocol {
                            "Späť k podkladom"
                        } else {
                            "Späť k meraniam"
                        },
                    )
                    .outline()
                    .on_click(cx.listener(|a, _, _, cx| a.navigate(Page::Files, cx))),
                ),
            )
    }
}

impl Desktop {
    fn comparison(&self, done: &Finished, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let choice = self.environment_switch(p, cx);
        let mut out = col().gap_3().child(
            row()
                .gap_2()
                .child(section(format!(
                    "Počet {} · {}",
                    if done.task() == Mode::Points {
                        "stanovíšť"
                    } else if done.segmented() {
                        "úsekov"
                    } else {
                        "zón"
                    },
                    count(done.summary.unique_zones)
                )))
                .child(spring())
                .child(choice),
        );
        let mut index = 0usize;
        for (group_index, group) in done
            .summary
            .coverage_stats
            .chunk_by(|a, b| a.technology == b.technology)
            .enumerate()
        {
            let first = &group[0];
            if let Some(total) = done.summary.overall_coverage.get(group_index) {
                out = out.child(self.overall_result(done, total, group_index, p, cx));
            }
            let has_people = done.task() == Mode::Area && group.iter().any(|s| s.residents > 0);
            let widths = if self.compact {
                [100., 73., 80., 90., 98.]
            } else {
                [105., 86., 94., 99., 108.]
            };
            let header = row()
                .px_3()
                .py_2()
                .gap_2()
                .bg(p.panel)
                .child(label(first.technology.clone()).w(px(widths[0])))
                .child(spring())
                .child(note("Pokrytie", p).w(px(widths[1])).text_right())
                .child(note("Pokryté", p).w(px(widths[2])).text_right())
                .child(note("Nevyhoveli", p).w(px(widths[3])).text_right())
                .child(note("Bez meraní", p).w(px(widths[4])).text_right())
                .child(div().w(px(16.)));
            let mut table = panel(p).overflow_hidden().child(header);
            let mut missing = vec![];
            for s in group {
                let key = (s.mcc, s.mnc);
                let name = network(key);
                let (good, percent, residents, share) = if self.indoor {
                    (
                        s.inside,
                        s.inside_percent,
                        s.residents_inside,
                        s.residents_inside_percent,
                    )
                } else {
                    (
                        s.outside,
                        s.outside_percent,
                        s.residents_outside,
                        s.residents_outside_percent,
                    )
                };
                let bad = s.zones.saturating_sub(good + s.missing);
                let absent = s.zones == s.missing;
                if absent {
                    missing.push(name.clone());
                }
                let code = format!("{}/{}", s.mcc, s.mnc);
                let detail = format!(
                    "{} · {name} · {code} · pokryté {good} · nevyhoveli {bad} · bez meraní {}",
                    s.technology, s.missing
                );
                let n = move |v: usize, width: f32| {
                    label(count(v)).w(px(width)).text_right().text_color(p.ink)
                };
                let layer = done.map.as_ref().and_then(|m| m.find_layer(s));
                let line = row()
                    .w_full()
                    .h_full()
                    .gap_2()
                    .px_3()
                    .child(
                        col()
                            .w(px(widths[0]))
                            .child(
                                label(name)
                                    .text_color(p.ink)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(note(code, p).text_size(px(12.))),
                    )
                    .child(if absent {
                        row()
                            .gap_1()
                            .flex_1()
                            .child(icon(Glyph::CircleDashed, 14., p.subtle))
                            .child(note("Bez meraní", p).truncate())
                    } else {
                        div().h(px(8.)).flex_1().rounded_full().bg(p.line).child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(p.accent)
                                .w(relative((percent / 100.).clamp(0., 1.) as f32)),
                        )
                    })
                    .child(
                        label(format!("{} %", decimal(percent)))
                            .w(px(widths[1]))
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink),
                    )
                    .child(n(good, widths[2]))
                    .child(n(bad, widths[3]))
                    .child(n(s.missing, widths[4]))
                    .child(div().w(px(16.)).when(layer.is_some(), |v| {
                        v.child(icon(Glyph::ChevronRight, 16., p.subtle))
                    }));
                table = table.child(rule(p)).child(
                    Button::new(("coverage-row", index))
                        .ghost()
                        .compact()
                        .p_0()
                        .accessibility_label(detail)
                        .h(px(53.))
                        .w_full()
                        .child(line)
                        .disabled(layer.is_none())
                        .when_some(layer, |b, layer| {
                            b.tooltip("Pozrieť túto sieť na mape")
                                .on_click(cx.listener(move |a, _, _, cx| a.open_layer(layer, cx)))
                        }),
                );
                if has_people && let Some(percent) = share {
                    table = table.child(
                        note(
                            format!(
                                "Pokrytí obyvatelia · {residents} z {} ({} %)",
                                s.residents,
                                decimal(percent)
                            ),
                            p,
                        )
                        .pl_3()
                        .pb_2(),
                    );
                }
                index += 1;
            }
            out = out.child(table);
            if !missing.is_empty() {
                out = out.child(notice(format!("Bez priradených meraní · {}. Počítajú sa ako nepokryté. Silu signálu nepoznáme.", missing.join(", ")), false, p));
            }
            if done.task() == Mode::Area && !has_people {
                out = out.child(note("Počet obyvateľov v hodnotených zónach je nulový. Podiel pokrytých obyvateľov sa nedá určiť.", p));
            }
        }
        out
    }
}

impl Desktop {
    fn protocol_card(&self, done: &Finished, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let cfg = done.config();
        let f = &cfg.coverage;
        let name = if done.task() == Mode::Points {
            format!("Počet stanovíšť · {}", done.summary.unique_zones)
        } else if f.municipality.is_empty() {
            String::from("Obec bez názvu")
        } else {
            f.municipality.clone()
        };
        let desc = format!("{name}  ·  Šablóna {}", filename(&f.template_path));
        let saved = done.saved.first();
        let path = saved
            .cloned()
            .unwrap_or_else(|| self.export_paths(cx)[0].clone());
        let details = if saved.is_none() {
            "Po kliknutí na Uložiť protokol si zvolíte názov a priečinok.".to_owned()
        } else {
            path.clone()
        };
        panel(p)
            .gap_2()
            .p_3()
            .child(
                row()
                    .gap_3()
                    .child(icon(Glyph::FileSpreadsheet, 28., p.accent))
                    .child(
                        col()
                            .flex_1()
                            .gap_1()
                            .child(label(filename(&path)).truncate().text_ellipsis_middle())
                            .child(note(details, p).truncate().text_ellipsis_middle()),
                    )
                    .when_some(saved, |v, path| {
                        v.child(self.copy_button(("copy-result", 0usize), path.clone(), cx))
                            .child(self.folder_button(("open-result", 0usize), path.clone()))
                    })
                    .child(tag(
                        if saved.is_some() {
                            "Uložené"
                        } else {
                            "1 súbor XLSX"
                        },
                        true,
                        p,
                    )),
            )
            .child(rule(p))
            .child(note(desc, p).truncate().text_ellipsis_middle())
    }

    fn protocol_table(&self, done: &Finished, p: Palette) -> Div {
        use engine::WorkbookRow;
        let cfg = done.config();
        let area = done.task() == Mode::Area;
        let db = cfg.coverage.db;
        let nsa = cfg.coverage.technology == Technology::Nsa;
        let caption = if db {
            "DB · Nepokryté zóny a obyvatelia vnútri budov"
        } else if area {
            "Podiel pokrytých zón a obyvateľov"
        } else if done.summary.unique_zones > 5 {
            "Prvých päť stanovíšť. V zošite sú všetky vyhodnotené miesta."
        } else {
            "Každý riadok v Exceli obsahuje výsledky všetkých sietí daného miesta."
        };
        let mut headings = if db {
            vec!["Riadok", "Tabuľka", "Sieť", "Zóny", "Obyvatelia"]
        } else if area {
            vec![
                "Riadok",
                "Tabuľka",
                "Sieť",
                "Zóny vonku",
                "Zóny vnútri",
                "Obyv. vonku",
                "Obyv. vnútri",
            ]
        } else {
            vec!["Riadok", "Miesto", "Sieť", "RSRP (dBm)", "SINR (dB)", "MHz"]
        };
        if !area && nsa {
            headings.push("NR");
        }
        let line = |cells: Vec<String>, header: bool| {
            let mut line = row().gap_2().px_3().py_2().when(header, |v| v.bg(p.panel));
            for (i, s) in cells.into_iter().enumerate() {
                let cell = if header {
                    note(s, p).text_size(px(12.5))
                } else {
                    label(s)
                };
                line = line.child(if i == 0 {
                    cell.w(px(54.)).text_color(p.subtle)
                } else if i < 3 {
                    cell.w(px(if self.compact { 78. } else { 90. })).truncate()
                } else {
                    cell.flex_1().text_right()
                });
            }
            line
        };
        let mut table = panel(p)
            .overflow_hidden()
            .child(line(headings.into_iter().map(String::from).collect(), true));
        let mut empty = false;
        let mut no_people = false;
        let percent = |v: f64| format!("{} %", decimal(v));
        let ratio = |miss: u64, total: u64| {
            let percent = if total > 0 {
                percent(100. * miss as f64 / total as f64)
            } else {
                "—".to_owned()
            };
            format!("{miss} / {total}  ·  {percent}")
        };
        for item in &done.summary.workbook_rows {
            let cells = match item {
                WorkbookRow::Area { row, stats: s } => {
                    let mut cells = vec![
                        row.to_string(),
                        s.technology.clone(),
                        network((s.mcc, s.mnc)),
                    ];
                    no_people |= s.residents == 0;
                    if db {
                        cells.extend([
                            ratio((s.zones - s.inside) as u64, s.zones as u64),
                            ratio(s.residents - s.residents_inside, s.residents),
                        ]);
                    } else {
                        cells.extend([
                            percent(s.outside_percent),
                            percent(s.inside_percent),
                            s.residents_outside_percent
                                .map(percent)
                                .unwrap_or_else(|| "—".into()),
                            s.residents_inside_percent
                                .map(percent)
                                .unwrap_or_else(|| "—".into()),
                        ]);
                    }
                    cells
                }
                WorkbookRow::Station {
                    row,
                    station,
                    network: op,
                    measured,
                    power,
                    quality,
                    mhz,
                    nr,
                } => {
                    empty |= !*measured;
                    let mut cells = vec![
                        row.to_string(),
                        station.to_string(),
                        network(*op),
                        decimal(*power),
                        quality.map(decimal).unwrap_or_else(|| "—".into()),
                        decimal(*mhz),
                    ];
                    if let Some(nr) = nr {
                        cells.push(if *nr { "yes".into() } else { "no".into() });
                    }
                    cells
                }
            };
            table = table.child(rule(p)).child(line(cells, false));
        }
        col().gap_2().child(section("Náhľad protokolu")).child(note(caption,p)).child(table)
            .when(empty,|v| v.child(note("Pri chýbajúcom meraní sa v šablóne zapisujú náhradné hodnoty a frekvencia 0 MHz.",p)))
            .when(no_people,|v|v.child(note("Pomlčka označuje zóny bez obyvateľov. Podiel sa nedá určiť, v Exceli sa zapíše 0.",p)))
    }
}
impl Desktop {
    fn overall_result(
        &self,
        done: &Finished,
        t: &engine::CoverageTotals,
        i: usize,
        p: Palette,
        cx: &Cx,
    ) -> Div {
        use gpui_kit::component::scroll::ScrollableElement;
        let (good, percent, residents, percent_people) = if self.indoor {
            (
                t.inside,
                t.inside_percent,
                t.residents_inside,
                t.residents_inside_percent,
            )
        } else {
            (
                t.outside,
                t.outside_percent,
                t.residents_outside,
                t.residents_outside_percent,
            )
        };
        let unit = if done.task() == Mode::Points {
            "stanovíšť"
        } else if done.segmented() {
            "úsekov"
        } else if done.task() == Mode::Area {
            "navštívených zón"
        } else {
            "zón"
        };
        let label_text = format!("Aspoň jedna sieť · {}", t.technology);
        let metric = format!("{} %", decimal(percent));
        let detail = format!("{} z {} {unit}", count(good), count(t.zones));
        let layer = done
            .map
            .as_ref()
            .and_then(|m| m.find_combined(&t.technology));
        let mut v = col().rounded(px(11.)).p_3().bg(p.tinted).gap_2().child(
            row()
                .gap_3()
                .child(
                    col()
                        .gap_1()
                        .flex_1()
                        .child(
                            label(label_text.clone())
                                .text_color(p.accent)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(
                            row()
                                .gap_2()
                                .flex_wrap()
                                .child(heading(metric.clone()))
                                .child(note(detail.clone(), p)),
                        ),
                )
                .when_some(layer, |v, layer| {
                    v.child(
                        action(("overall-map", i), Glyph::Map, "Na mape")
                            .small()
                            .outline()
                            .accessibility_label(format!("{label_text} · {metric} · {detail}"))
                            .on_click(cx.listener(move |a, _, _, cx| a.open_layer(layer, cx))),
                    )
                }),
        );
        if let Some(share) = percent_people {
            v = v.child(label(format!(
                "Pokrytí obyvatelia · {residents} z {} ({} %)",
                t.residents,
                decimal(share)
            )));
        }
        let towns = done
            .summary
            .municipal_coverage
            .iter()
            .filter(|town| town.totals.technology == t.technology)
            .collect::<Vec<_>>();
        if towns.len() == 1 {
            v = v.child(note(format!("Kód obce · {}", towns[0].code), p));
        } else if towns.len() > 1 {
            let mut list = col().gap_1().flex_shrink_0();
            for town in &towns {
                let t = &town.totals;
                let (zones, share, people, pct) = if self.indoor {
                    (
                        t.inside,
                        t.inside_percent,
                        t.residents_inside,
                        t.residents_inside_percent,
                    )
                } else {
                    (
                        t.outside,
                        t.outside_percent,
                        t.residents_outside,
                        t.residents_outside_percent,
                    )
                };
                let residents = pct.map_or_else(
                    || "Bez obyvateľov".into(),
                    |pct| format!("{people}/{} obyv. ({} %)", t.residents, decimal(pct)),
                );
                list = list.child(
                    row()
                        .gap_2()
                        .py_1()
                        .child(
                            label(if town.code.is_empty() {
                                "Bez kódu".into()
                            } else {
                                town.code.clone()
                            })
                            .w(px(100.)),
                        )
                        .child(
                            note(format!("{zones}/{} zón ({} %)", t.zones, decimal(share)), p)
                                .flex_1(),
                        )
                        .child(note(residents, p)),
                );
            }
            v = v
                .child(rule(p))
                .child(label("Pokrytie podľa kódu obce"))
                .child(
                    div()
                        .id(("towns", i))
                        .max_h(px(138.))
                        .child(list)
                        .overflow_y_scrollbar(),
                );
        }
        if i == 0 {
            v=v.child(note(if done.task()==Mode::Area {
                "Stačí, aby v zóne vyhovela jedna sieť. Zónu a jej obyvateľov počítame iba raz. Nenavštívené zóny nie sú zahrnuté."
            } else {
                "Miesto je pokryté, ak na ňom vyhovela aspoň jedna sieť. Prekrytie sietí sa počíta iba raz."
            },p));
        }
        v
    }
}

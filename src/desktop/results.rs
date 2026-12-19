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
    if done.task.is_coverage() {
        return coverage_breakdown(done, p);
    }
    if summary.exported_rows == 0 {
        return row().p_4().gap_3().rounded(px(11.)).bg(p.panel)
            .child(icon(Glyph::Info, 19., p.subtle))
            .child(col().flex_1().gap_1()
                .child(label("Bez výsledných meraní"))
                .child(note("Skontroluj GPS, RSRP, mapovanie a nastavené časové výrezy. Výstupy neobsahujú dátové riadky.", p)));
    }
    let freq = !summary.frequency_stats.is_empty();
    let title = if freq {
        "Kontrola operátora"
    } else {
        "Pokrytie podľa operátora"
    };
    let section = col().gap_2().child(label(title));
    if freq && !done.used_filters {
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
        if let Some(job) = &self.job {
            return col()
                .gap_4()
                .child(
                    row()
                        .child(heading("Priebeh spracovania"))
                        .child(spring())
                        .child(tag(format!("{} %", job.percent), true, p)),
                )
                .child(self.phases(&job.steps, job.start.elapsed().as_secs_f64(), false, p))
                .child(note(
                    "Po dokončení sa tu zobrazia výsledky a výstupné súbory.",
                    p,
                ));
        }
        let Some(done) = &self.result else {
            return col().child(note("Zatiaľ bez výsledkov.", p));
        };
        let r = &done.summary;
        let freq = !r.frequency_5g_file.is_empty();
        let mut paths = if freq {
            vec![("5G", &r.frequency_5g_file), ("LTE", &r.frequency_lte_file)]
        } else {
            vec![
                (
                    if done.task == Mode::Points {
                        "Stanovištia"
                    } else {
                        "Zóny"
                    },
                    &r.zones_file,
                ),
                ("Štatistiky", &r.stats_file),
            ]
        };
        if !r.workbook_file.is_empty() {
            paths.push(("Excel", &r.workbook_file));
        }
        let title = if freq {
            "Frekvencie LTE + 5G"
        } else if done.task.is_coverage() {
            match done.task {
                Mode::Area => "Pokrytie územia",
                Mode::Points => "Stanovištia",
                _ => "Pokrytie",
            }
        } else {
            "Pôvodné zóny"
        };
        let mut v = col().gap_5().child(
            col()
                .gap_1()
                .child(
                    row()
                        .gap_3()
                        .child(icon(Glyph::CircleCheck, 27., p.accent))
                        .child(heading(title))
                        .child(spring())
                        .when(done.map.is_some(), |v| {
                            v.child(
                                action("view-map", Glyph::Map, "Mapa")
                                    .small()
                                    .outline()
                                    .tooltip("Skontrolovať polohu meraní")
                                    .on_click(
                                        cx.listener(|app, _, _, cx| app.navigate(Page::Map, cx)),
                                    ),
                            )
                        })
                        .child(tag(format!("Hotovo za {:.2} s", done.seconds), true, p)),
                )
                .child(note(done.settings.clone(), p)),
        );
        let mut metrics = row().gap_4().bg(p.tinted).p_4().rounded(px(11.));
        for (key, n) in [
            (
                if done.task == Mode::Points {
                    "Stanovištia"
                } else if done.segmented {
                    "Úseky v CSV"
                } else {
                    "Zóny v CSV"
                },
                r.exported_zones,
            ),
            ("Operátori", r.unique_operators),
            ("Riadky v CSV", r.exported_rows),
        ] {
            metrics = metrics.child(
                col()
                    .flex_1()
                    .gap_1()
                    .id(key)
                    .role(Role::Group)
                    .aria_label(format!("{key} · {n}"))
                    .child(note(key, p))
                    .child(heading(n.to_string()).text_color(p.accent))
                    .test_support(),
            );
        }
        v = v.child(metrics);
        let mut list = panel(p).px_4();
        for (i, (name, path)) in paths.into_iter().enumerate() {
            if i > 0 {
                list = list.child(rule(p))
            }
            list = list.child(
                row()
                    .py_3()
                    .gap_3()
                    .child(icon(Glyph::FileSpreadsheet, 20., p.accent))
                    .child(
                        col()
                            .flex_1()
                            .gap_1()
                            .child(
                                label(format!("{name}  ·  {}", filename(path)))
                                    .truncate()
                                    .text_ellipsis_middle(),
                            )
                            .child(note(path.clone(), p).truncate().text_ellipsis_middle()),
                    )
                    .child(self.copy_button(("copy-result", i), path.clone(), cx))
                    .child(self.folder_button(("open-result", i), path.clone())),
            );
        }
        v = v.child(list);
        if let Some(d) = &r.diagnostics {
            if let Some([a, b]) = d.longest_empty_range {
                let gap = if a == b {
                    format!("Prvý taký úsek má číslo {a}.")
                } else {
                    format!("Najdlhšia medzera je od úseku {a} po {b}.")
                };
                v = v.child(note(
                    format!(
                        "Úseky bez merania pre všetky siete · {}. {gap} Započítali sa ako nepokryté. Priebeh trasy skontroluj na mape.",
                        d.empty_segments
                    ),
                    p,
                ));
            }
            for warning in &d.warnings {
                v = v.child(note(warning.clone(), p).text_color(p.error));
            }
        }
        v = v.child(breakdown(done, p));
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
            ("Časové intervaly", done.intervals),
            ("Vyradené merania", r.excluded_measurements),
            ("Vyradené zóny alebo úseky", r.excluded_zones),
        ] {
            if !freq && key == "Opravené MNC" || !r.include_empty_zones && key == "Doplnené riadky"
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
                    action("again", Glyph::ArrowLeft, "Späť k meraniam")
                        .outline()
                        .on_click(cx.listener(|a, _, _, cx| a.navigate(Page::Files, cx))),
                ),
            )
    }
}

fn coverage_breakdown(done: &Finished, p: Palette) -> Div {
    let area = done.task == Mode::Area;
    let unit = if done.task == Mode::Points {
        "Stanovištia"
    } else if done.segmented {
        "Úseky"
    } else {
        "Zóny"
    };
    let portion = |a: u64, b: u64| {
        if b == 0 {
            "—".to_owned()
        } else {
            format!("{a} / {b}  ({:.1} %)", 100. * a as f64 / b as f64).replace('.', ",")
        }
    };
    let mut section = col().gap_3();
    let mut index = 0usize;
    for group in done
        .summary
        .coverage_stats
        .chunk_by(|a, b| a.technology == b.technology)
    {
        let first = &group[0];
        let mut table = panel(p).px_3().child(
            row()
                .py_2()
                .gap_2()
                .child(label(first.technology.clone()).w(px(90.)))
                .child(note("Ukazovateľ", p).w(px(84.)))
                .child(note("Pokryté vonku", p).flex_1().text_right())
                .child(note("Pokryté vnútri", p).flex_1().text_right()),
        );
        for s in group {
            let code = format!("{} / {}", s.mcc, s.mnc);
            let mut measures = col().flex_1().gap_1();
            let mut description = format!("{} · {code} · chýba {}", s.technology, s.missing);
            for (key, n, a, b) in [
                (unit, s.zones as u64, s.outside as u64, s.inside as u64),
                (
                    "Obyvatelia",
                    s.residents,
                    s.residents_outside,
                    s.residents_inside,
                ),
            ] {
                if key == "Obyvatelia" && !area {
                    continue;
                }
                let outside = portion(a, n);
                let inside = portion(b, n);
                description.push_str(&format!(" · {key} vonku {outside}, vnútri {inside}"));
                measures = measures.child(
                    row()
                        .gap_2()
                        .child(note(key, p).w(px(84.)))
                        .child(label(outside).flex_1().text_right())
                        .child(label(inside).flex_1().text_right()),
                );
            }
            table = table.child(rule(p)).child(
                row()
                    .py_2()
                    .gap_2()
                    .id(("coverage-row", index))
                    .role(Role::Group)
                    .aria_label(description)
                    .child(
                        col()
                            .w(px(90.))
                            .child(label(code))
                            .child(note(format!("Chýba {}", s.missing), p)),
                    )
                    .child(measures)
                    .test_support(),
            );
            index += 1;
        }
        section = section.child(table);
    }
    section
}

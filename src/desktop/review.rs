use super::*;

fn codes(example: &engine::Unassigned) -> String {
    let val = |s: &str| {
        if s.is_empty() {
            "chýba".to_string()
        } else {
            s.to_owned()
        }
    };
    let frequency = example.hz.map_or("bez frekvencie v Hz".to_string(), |hz| {
        let mhz = format!("{:.6}", hz / 1_000_000.);
        format!(
            "{} MHz",
            mhz.trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ",")
        )
    });
    format!(
        "{}  ·  MCC {}  ·  MNC {}",
        frequency,
        val(&example.mcc),
        val(&example.mnc)
    )
}
fn evidence(rows: &[engine::Unassigned], total: usize, key: usize, p: Palette, cx: &Cx) -> Div {
    let mut list = col().gap_1();
    for (i, row_data) in rows.iter().enumerate() {
        let file = row_data.file.clone();
        let line = row_data.row;
        list = list.child(
            row()
                .gap_2()
                .child(
                    label(filename(&row_data.file))
                        .flex_1()
                        .truncate()
                        .text_ellipsis_middle(),
                )
                .child(label(format!("riadok {}", row_data.row)).w(px(108.)))
                .child(note(codes(row_data), p).w(px(297.)))
                .child(
                    tool(
                        ("row-map", key * 3 + i),
                        Glyph::MapPin,
                        "Nájsť tento riadok na mape",
                    )
                    .small()
                    .on_click(
                        cx.listener(move |a, _, _, cx| a.open_raw_row(file.clone(), line, cx)),
                    ),
                ),
        );
    }
    if total > rows.len() {
        list = list.child(note(
            format!("A ďalších {} riadkov.", count(total - rows.len())),
            p,
        ));
    }
    list
}

impl Desktop {
    fn issue_actions(&self, cx: &Cx) -> Div {
        row()
            .flex_wrap()
            .gap_2()
            .child(
                self.jump(
                    "fix-columns",
                    Glyph::TableProperties,
                    "Skontrolovať stĺpce",
                    Page::Mapping,
                    cx,
                )
                .outline(),
            )
            .child(
                self.jump(
                    "fix-selection",
                    Glyph::Files,
                    if self.reporting() {
                        "Zmeniť podklady"
                    } else {
                        "Zmeniť súbory"
                    },
                    Page::Files,
                    cx,
                )
                .outline(),
            )
            .child(
                self.jump(
                    "fix-rules",
                    Glyph::Funnel,
                    "Pravidlá sietí",
                    Page::Filters,
                    cx,
                )
                .outline(),
            )
    }
    fn checked_repair(&self) -> Option<&Repair> {
        let checked = self.checked.as_ref()?;
        self.repair.as_ref().filter(|repair| {
            repair.task == self.task
                && repair.after.same_review(&checked.config)
                && repair
                    .original_files
                    .with_added_rule(&checked.version, &repair.path)
        })
    }

    fn check_networks(&self, r: &engine::Review, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut v = col().gap_4();
        if let Some(repair) = self.checked_repair() {
            let text = if repair.unassigned >= r.unassigned {
                format!(
                    "Po novej kontrole je o {} riadkov menej bez siete.",
                    count(repair.unassigned - r.unassigned)
                )
            } else {
                format!(
                    "Po novej kontrole je o {} riadkov viac bez siete.",
                    count(r.unassigned - repair.unassigned)
                )
            };
            v = v.child(
                row()
                    .gap_3()
                    .bg(p.tinted)
                    .p_4()
                    .rounded(px(11.))
                    .child(icon(Glyph::CircleCheck, 19., p.accent))
                    .child(col().flex_1().child(label(text)).child(note(
                        format!("Zapnutý filter · {}", filename(&repair.path)),
                        p,
                    )))
                    .child(
                        action("undo-rule", Glyph::RotateCcw, "Vrátiť zmenu")
                            .outline()
                            .on_click(cx.listener(|a, _, w, cx| {
                                if let Some(repair) = a.repair.take() {
                                    a.filters[repair.task as usize] = repair.before;
                                    a.change(cx);
                                    a.check(w, cx);
                                }
                            })),
                    ),
            );
        }
        let mut covered = 0;
        for (i, s) in r.suggestions.iter().enumerate() {
            let (mcc, mnc) = s.network;
            let name = network(s.network);
            let path = s.path.clone();
            let title = if mcc == 231
                && [1, 2, 3, 6].contains(&mnc)
                && !r.networks.contains_key(&s.network)
                && r.sites > 0
                && r.blocked.is_none()
            {
                format!("Pre sieť {name} by vyšlo 0 %")
            } else {
                format!("Vypnuté pravidlo vie doplniť sieť {name}")
            };
            let explanation = format!(
                "Súbor {} je vypnutý. Po jeho zapnutí by sa pri určovaní siete priradilo {} riadkov k {mcc}/{mnc}.",
                filename(&path),
                count(s.recovered)
            );
            let file = path.clone();
            let detail = self.rule_preview.as_ref().filter(|v| v.path == path);
            let btn = Button::new(("apply-rule", i))
                .large()
                .primary()
                .label(format!("Zapnúť filter pre {name}"))
                .disabled(self.locked())
                .on_click(cx.listener(move |a, _, w, cx| {
                    let Some(checked) = a.checked_now(cx) else {
                        return;
                    };
                    let mut after = checked.config.clone();
                    after
                        .filter_paths
                        .get_or_insert_default()
                        .push(path.clone());
                    let repair = Repair {
                        after,
                        original_files: checked.version.clone(),
                        networks: checked.report.networks.clone(),
                        before: a.current_filters().clone(),
                        path: path.clone(),
                        unassigned: checked.report.unassigned,
                        task: a.task,
                    };
                    a.override_rule(path.clone(), true, cx);
                    a.repair = Some(repair);
                    a.check(w, cx);
                }));
            v = v.child(
                panel(p)
                    .border_color(p.warn.opacity(0.42))
                    .p_4()
                    .gap_3()
                    .child(
                        row()
                            .gap_2()
                            .child(icon(Glyph::TriangleAlert, 20., p.warn))
                            .child(section(title).text_color(p.warn)),
                    )
                    .child(label(explanation))
                    .child(evidence(&s.examples, s.recovered, i, p, cx))
                    .child(note("Filter môže zmeniť aj už priradené siete. Zopakujeme kontrolu všetkých riadkov. Pôvodný súbor ostane rovnaký.", p))
                    .child(
                        row().gap_2().flex_wrap().child(btn).child(
                            action(("rule-info", i), Glyph::FileText, if detail.is_some() {"Skryť podmienky"} else { "Podmienky filtra" })
                                .outline()
                                .on_click(cx.listener(move |a, _, _, cx| a.show_rule(file.clone(), cx))),
                        ).child(action(("all-rules",i),Glyph::Funnel,"Všetky filtre").ghost().on_click(cx.listener(|a,_,_,cx|a.navigate(Page::Filters,cx)))),
                    )
                    .when_some(detail,|v,d|v.child(self.rule_details(d,p))),
            );
            covered += s.recovered;
        }
        if r.unassigned > covered {
            let info = if r.active_filters == 0 {
                "Nie je zapnutý žiadny súbor pravidiel. Skontrolujte stĺpce MCC a MNC alebo pridajte príslušný filter TXT."
            } else {
                "Po uplatnení pravidiel chýba platná dvojica MCC a MNC. Skontrolujte kódy, frekvenciu v Hz a podmienky v súboroch TXT."
            };
            v = v.child(
                panel(p)
                    .p_4()
                    .gap_2()
                    .child(
                        section(format!(
                            "Sieť sa nepodarilo určiť · {} riadkov",
                            count(r.unassigned - covered)
                        ))
                        .text_color(p.warn),
                    )
                    .child(note(info, p))
                    .child(evidence(
                        &r.examples,
                        r.unassigned - covered,
                        r.suggestions.len(),
                        p,
                        cx,
                    ))
                    .child(
                        row()
                            .gap_2()
                            .child(
                                self.jump(
                                    "assign",
                                    Glyph::Funnel,
                                    "Skontrolovať priradenie",
                                    Page::Filters,
                                    cx,
                                )
                                .outline(),
                            )
                            .child(self.jump(
                                "assign-columns",
                                Glyph::TableProperties,
                                "Vybrať stĺpce",
                                Page::Mapping,
                                cx,
                            )),
                    ),
            );
        }
        if r.unassigned > 0 {
            v = v.child(notice(format!("Ak budete pokračovať, do výpočtu sa nedostanú riadky bez siete. Spolu ich je {}.", count(r.unassigned)), true, p));
        }
        v
    }

    fn issue_rows(&self, checked: &Checked, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let r = &checked.report;
        let d = &r.diagnostics;
        let mut list = col().gap_2();
        for (i, (&(source, _, _), issue)) in r.issues.iter().enumerate() {
            let name = measurement_name(&issue.file, Some(checked.config.main_technology(source)));
            let rows = issue
                .examples
                .iter()
                .map(|example| {
                    let raw = if example.value.is_empty() {
                        "prázdna bunka".into()
                    } else {
                        format!("„{}“", example.value)
                    };
                    format!("{} · {raw}", example.row)
                })
                .collect::<Vec<_>>()
                .join("     ");
            let extra = issue.count - issue.examples.len();
            list = list.child(
                panel(p)
                    .p_3()
                    .gap_1()
                    .child(
                        row()
                            .gap_2()
                            .child(icon(Glyph::TriangleAlert, 16., p.warn))
                            .child(label(format!("{name} · {}", issue.reason)).flex_1())
                            .child(tag(format!("Vyradené · {}", count(issue.count)), false, p)),
                    )
                    .child(label(format!(
                        "Stĺpec {}   ·   {}",
                        issue.column, issue.expected
                    )))
                    .child(note(format!("Riadky a hodnoty    {rows}"), p))
                    .child(
                        row()
                            .gap_2()
                            .when(extra > 0, |v| {
                                v.child(note(format!("A ďalších {} riadkov.", count(extra)), p))
                            })
                            .child(spring())
                            .child(
                                action(
                                    ("issue-columns", i),
                                    Glyph::TableProperties,
                                    "Skontrolovať stĺpce",
                                )
                                .outline()
                                .on_click(cx.listener(|a, _, _, cx| a.navigate(Page::Mapping, cx))),
                            ),
                    ),
            );
        }
        let reported = r.unassigned + r.issues.values().map(|i| i.count).sum::<usize>();
        if d.invalid > reported {
            let title = if self.embedded_lte() && !self.reporting() {
                "LTE zo SQC"
            } else {
                "Doplnkové merania"
            };
            let mut aux =
                panel(p)
                    .p_3()
                    .gap_1()
                    .child(row().child(label(title)).child(spring()).child(tag(
                        format!("Vyradené · {}", count(d.invalid - reported)),
                        false,
                        p,
                    )));
            let main = format!("{} · ", checked.config.coverage.technology.label());
            for (reason, &n) in &d.invalid_by_reason {
                if !reason.starts_with(&main) {
                    aux = aux.child(
                        row()
                            .gap_2()
                            .child(note(reason.clone(), p))
                            .child(spring())
                            .child(label(count(n))),
                    );
                }
            }
            if checked.config.task() == Mode::Coverage
                && checked.config.coverage.technology == Technology::Nsa
            {
                aux = aux.child(note("Pri párovaní sa preskočia riadky LTE bez siete, času alebo platného príznaku 5G NR. Prázdne pole ani „---“ nepotvrdzuje 5G NSA.", p));
            }
            list = list.child(aux);
        }
        for (n, title, desc, warn) in [
            (
                d.outside_grid,
                "Mimo mriežky",
                "Skontrolujte rozsah mriežky, polohy a súradnice stredov UTM 34N.",
                true,
            ),
            (
                d.outside_municipality,
                "Mimo vybranej obce",
                "Používajú sa iba zóny so zadaným KOD_OBEC.",
                false,
            ),
            (
                d.outside_radius,
                "Mimo polomeru",
                "Do výpočtu stanovišťa vstupujú iba body v zadanom polomere.",
                false,
            ),
            (
                r.excluded,
                "Mimo výberu",
                "Skontrolujte časy a rozsah merania.",
                false,
            ),
        ] {
            if n > 0 {
                list = list.child(notice(format!("{title} · {}. {desc}", count(n)), warn, p));
            }
        }
        for warning in &d.warnings {
            list = list.child(notice(warning.clone(), true, p));
        }
        list
    }

    pub(super) fn review_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let Some(v) = self.checked_now(cx) else {
            return col()
                .gap_4()
                .child(intro(
                    if self.error.is_some() {
                        "Kontrolu sa nepodarilo dokončiť"
                    } else {
                        "Zopakujte kontrolu dát"
                    },
                    "Overíme aktuálne súbory, stĺpce a pravidlá priradenia. Údaje na disku sa nezmenia.",
                    p,
                ))
                .child(self.issue_actions(cx))
                .child(self.jump(
                    "check-time",
                    Glyph::Clock,
                    "Skontrolovať intervaly",
                    Page::Time,
                    cx,
                ));
        };
        let r = &v.report;
        let subtitle = format!(
            "Riadky hlavného merania {}  ·  Priradenia {}  ·  Počet {} {}  ·  Zapnuté filtre {}",
            count(r.read),
            count(r.assignments),
            self.site_name(),
            count(r.sites),
            r.active_filters
        );
        let title = if r.blocked.is_some() {
            "Výpočet zatiaľ nemôže pokračovať"
        } else if r.needs_confirmation() {
            "Skontrolujte vyradené merania a upozornenia"
        } else if self.reporting() {
            "Podklady na protokol sú pripravené"
        } else {
            "Údaje sú pripravené"
        };
        let mut page = col().gap_4().child(intro(title, subtitle, p));
        if self.reporting() {
            page = page.child(self.protocol_summary(cx));
        }
        if let Some(block) = &r.blocked {
            page = page.child(notice(block.clone(), true, p));
        }
        if self.task.is_coverage() {
            let repair = self.checked_repair();
            if r.unassigned > 0 || repair.is_some() {
                page = page.child(self.check_networks(r, cx));
            }
            page = page.child(self.issue_rows(v, cx));
            let mut table = panel(p).px_4().py_2().child(
                row()
                    .py_2()
                    .child(section(if self.reporting() {
                        "Siete v hlavnom meraní"
                    } else {
                        "Priradenie sietí"
                    }))
                    .child(spring())
                    .child(note(
                        if repair.is_some() {
                            "Pred opravou     →     Po oprave"
                        } else {
                            "Počet po výbere polôh"
                        },
                        p,
                    )),
            );
            let mut all = r.networks.clone();
            if let Some(prev) = repair {
                for &key in prev.networks.keys() {
                    all.entry(key).or_default();
                }
            }
            for n in [1, 2, 3, 6] {
                all.entry((231, n)).or_default();
            }
            for (key, n) in all {
                table = table.child(rule(p)).child(
                    row()
                        .gap_2()
                        .py_2()
                        .child(icon(
                            if n == 0 {
                                Glyph::CircleDashed
                            } else {
                                Glyph::Check
                            },
                            16.,
                            if n == 0 { p.subtle } else { p.accent },
                        ))
                        .child(label(network(key)).w(px(112.)))
                        .child(note(format!("{}/{}", key.0, key.1), p))
                        .child(spring())
                        .when_some(repair, |v, previous| {
                            let old = previous.networks.get(&key).copied().unwrap_or_default();
                            v.child(note(count(old), p).w(px(90.)).text_right())
                                .child(icon(Glyph::ArrowRight, 14., p.subtle))
                        })
                        .child(if repair.is_some() {
                            label(count(n)).w(px(85.)).text_right()
                        } else if n == 0 {
                            note("Bez meraní", p)
                        } else {
                            label(count(n))
                        }),
                );
            }
            page = page
                .child(table)
                .child(self.signal_pair(cx))
                .child(note("Chýbajúce merania sa v štatistike počítajú ako nepokryté. Pri zdieľaní siete môže jedno meranie patriť viacerým operátorom.", p));
        } else {
            page = page.child(self.issue_rows(v, cx));
            if r.corrected_mnc > 0 {
                page = page.child(notice(
                    format!("Doplnené alebo upravené MNC · {}", count(r.corrected_mnc)),
                    false,
                    p,
                ));
            }
            if self.frequency() && r.active_filters == 0 {
                page = page.child(notice(
                    "Bez filtrov sa zhoda siete neoveruje. Hodnota „yes“ v CSV znamená, že riadok prešiel bez kontroly.",
                    false,
                    p,
                ));
            }
        }
        page.child(rule(p)).child(self.shortcuts(cx)).child(
            row()
                .gap_3()
                .when(!self.reporting(), |v| {
                    v.child(
                        self.jump(
                            "review-map",
                            Glyph::Map,
                            "Pozrieť pôvodné merania",
                            Page::Map,
                            cx,
                        )
                        .outline(),
                    )
                })
                .child(
                    action("recheck", Glyph::RefreshCw, "Zopakovať kontrolu")
                        .ghost()
                        .on_click(cx.listener(|a, _, w, cx| a.check(w, cx))),
                ),
        )
    }
}

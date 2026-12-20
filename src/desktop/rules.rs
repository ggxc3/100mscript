use super::*;

fn condition_text(test: &engine::FilterCondition, physical: bool) -> String {
    let mhz = physical && test.physical_frequency();
    let number = |n: f64| {
        if mhz {
            format!("{} MHz", (n / 1e6).to_string().replace('.', ","))
        } else {
            n.to_string().replace('.', ",")
        }
    };
    if test.lo == test.hi {
        format!("{} = {}", test.field, number(test.lo))
    } else {
        format!("{} ≤ {} < {}", number(test.lo), test.field, number(test.hi))
    }
}

impl Desktop {
    pub(super) fn show_rule(&mut self, path: String, cx: &mut Cx) {
        if self.rule_preview.as_ref().is_some_and(|v| v.path == path) {
            self.rule_preview = None;
            cx.notify();
            return;
        }
        let started = Instant::now();
        self.rule_preview = Some(RulePreview {
            path: path.clone(),
            started,
            data: None,
        });
        let read = cx.background_spawn(async move {
            engine::inspect_filter(&path).map_err(|e| format!("{e:#}"))
        });
        cx.spawn(async move |this, cx| {
            let data = read.await;
            let _ = this.update(cx, |app, cx| {
                if let Some(item) = &mut app.rule_preview
                    && item.started == started
                {
                    item.data = Some(data);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn rule_details(&self, preview: &RulePreview, p: Palette) -> Div {
        let rule = match &preview.data {
            None => return note("Čítam podmienky…", p),
            Some(Ok(rule)) => rule,
            Some(Err(error)) => {
                return notice(
                    format!(
                        "Pravidlo sa nedá načítať. {error} Skontrolujte súbor {}.",
                        preview.path
                    ),
                    true,
                    p,
                );
            }
        };
        let values = rule
            .set
            .iter()
            .map(|(field, values)| {
                let options = values
                    .iter()
                    .map(|n| n.to_string().replace('.', ","))
                    .collect::<Vec<_>>()
                    .join(" alebo ");
                format!("{field} = {options}")
            })
            .collect::<Vec<_>>()
            .join("    ·    ");
        let mut v = col()
            .rounded(px(9.))
            .bg(p.panel)
            .p_3()
            .gap_1()
            .child(label(values))
            .child(note(
                "Stačí zhoda v jednom riadku. Pri rozsahu sa dolná hranica počíta, horná nie.",
                p,
            ));
        for group in rule.groups.iter().take(24) {
            let txt = group
                .iter()
                .map(|test| condition_text(test, self.task != Mode::Zones))
                .collect::<Vec<_>>()
                .join("  a  ");
            v = v.child(label(txt));
        }
        if rule.groups.len() > 24 {
            v = v.child(note(
                format!("Ďalšie možnosti v TXT · {}", rule.groups.len() - 24),
                p,
            ));
        }
        v.child(
            note(preview.path.clone(), p)
                .truncate()
                .text_ellipsis_middle(),
        )
    }

    pub(super) fn filter_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let filters = self.current_filters();
        let description = if self.frequency() {
            "Pravidlá pre LTE a 5G kontrolujú zhodu operátora v strede a na oboch okrajoch pásma."
        } else {
            "Vyhrá zhoda s najväčším počtom podmienok. Pri rovnosti rozhoduje poradie podľa názvu súboru. Filter môže prepísať aj už zadanú sieť."
        };
        let active = self.filter_paths();
        let mut v = col()
            .gap_3()
            .child(intro("Ako priraďujeme siete?", description, p))
            .child(self.toggle(
                "Použiť automatické filtre",
                "Zahrnúť všetky nájdené pravidlá z priečinkov filters a filtre_5G.",
                !filters.disable_auto,
                cx,
                |a, b| {
                    let f = &mut a.active.filters[a.active.task as usize];
                    f.disable_auto = !b;
                    f.overrides
                        .retain(|(path, _)| !a.auto_filters.contains(path));
                    a.repair = None;
                },
            ));
        let mut paths = active.clone();
        paths.sort_by_cached_key(|path| filename(path));
        paths.extend(
            self.available_filters()
                .into_iter()
                .filter(|s| !active.contains(s)),
        );
        let mut list = panel(p).px_3().py_2().gap_2().child(
            row()
                .child(section(format!(
                    "Zapnuté súbory · {} z {}",
                    active.len(),
                    paths.len()
                )))
                .child(spring())
                .child(
                    action("reload-rules", Glyph::RefreshCw, "Vyhľadať znova")
                        .ghost()
                        .small()
                        .disabled(self.locked())
                        .on_click(cx.listener(|a, _, _, cx| {
                            a.repair = None;
                            a.error = None;
                            a.rule_preview = None;
                            a.refresh_filters();
                            cx.notify();
                        })),
                ),
        );
        if paths.is_empty() {
            list = list.child(notice(
                "V priečinkoch sa nenašli pravidlá. Ak ich máte v súbore TXT, pridajte ho nižšie.",
                true,
                p,
            ));
        }
        for (i, path) in paths.into_iter().enumerate() {
            let enabled = active.contains(&path);
            let name = filename(&path);
            let detail = self.rule_preview.as_ref().filter(|v| v.path == path);
            let file = path.clone();
            list = list.child(rule(p)).child(
                row()
                    .gap_2()
                    .child(tag(
                        if enabled {
                            (i + 1).to_string()
                        } else {
                            "Vypnuté".into()
                        },
                        enabled,
                        p,
                    ))
                    .child(
                        label(name.clone())
                            .truncate()
                            .text_ellipsis_middle()
                            .flex_1(),
                    )
                    .child(
                        action(
                            ("rule-preview", i),
                            Glyph::FileText,
                            if detail.is_some() {
                                "Zavrieť"
                            } else {
                                "Podmienky"
                            },
                        )
                        .outline()
                        .on_click(cx.listener(move |a, _, _, cx| a.show_rule(file.clone(), cx))),
                    )
                    .child(self.folder_button(("filter", i), path.clone()).small())
                    .child(
                        Switch::new(("active-rule", i))
                            .checked(enabled)
                            .color(p.accent)
                            .disabled(self.locked())
                            .accessibility_label(name)
                            .on_change(cx.listener(move |a, b: &bool, _, cx| {
                                a.override_rule(path.clone(), *b, cx)
                            })),
                    ),
            );
            if let Some(detail) = detail {
                list = list.child(self.rule_details(detail, p));
            }
        }
        v = v.child(list);
        if !self.frequency() {
            v = v.child(self.toggle(
                if self.task.is_coverage() {
                    "Započítať zdieľanie siete"
                } else {
                    "Ponechať aj pôvodné riadky"
                },
                if self.task.is_coverage() {
                    "Ak filter zmení sieť, zachováme aj pôvodného operátora."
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
                |a, b| {
                    let f = &mut a.active.filters[a.active.task as usize];
                    f.manual_off = !b;
                    f.overrides.retain(|(path, _)| !f.manual.contains(path));
                    a.repair = None;
                },
            ))
            .when(!filters.manual_off, |v| {
                v.child(self.file_list(List::Rules, cx))
            })
    }
}

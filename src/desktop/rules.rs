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
        let explanation = if self.frequency() {
            "Pridajte súbory TXT na kontrolu operátora v strede a na oboch okrajoch pásma."
        } else {
            "Pridajte pravidlá priradenia siete vo formáte TXT. Filter môže zmeniť aj sieť uvedenú v meraní."
        };
        let mut page = col()
            .gap_3()
            .child(intro("Filtre sietí", explanation, p))
            .child(self.file_list(List::Rules, cx));
        if filters.enabled.is_empty() {
            return page.child(note(if self.frequency() {
                "Bez zapnutých filtrov sa zhoda nekontroluje. Hodnota „yes“ v CSV vtedy označuje riadok prijatý bez kontroly."
            } else {
                "Filtre sú voliteľné. Bez nich sa použijú údaje MCC a MNC z merania."
            }, p));
        }
        page = page.child(note(
            "Prednosť má pravidlo s najväčším počtom splnených podmienok. Pri rovnosti rozhoduje názov súboru.", p,
        ));
        if !self.frequency() {
            page = page.child(self.toggle(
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
        page
    }

    pub(super) fn rule_controls(&self, i: usize, path: &str, cx: &Cx) -> Div {
        let file = path.to_owned();
        let enabled = self.current_filters().enabled.contains(&file);
        let expanded = self.rule_preview.as_ref().is_some_and(|v| v.path == path);
        let preview = file.clone();
        row()
            .gap_2()
            .child(
                action(
                    ("rule-preview", i),
                    Glyph::FileText,
                    if expanded { "Zavrieť" } else { "Podmienky" },
                )
                .small()
                .outline()
                .on_click(cx.listener(move |a, _, _, cx| a.show_rule(preview.clone(), cx))),
            )
            .child(
                Switch::new(("active-rule", i))
                    .checked(enabled)
                    .color(Palette::new(cx).accent)
                    .disabled(self.locked())
                    .accessibility_label(format!("Použiť filter {}", filename(path)))
                    .on_change(
                        cx.listener(move |a, b: &bool, _, cx| {
                            a.override_rule(file.clone(), *b, cx)
                        }),
                    ),
            )
    }

    pub(super) fn switch_all_rules(&mut self, cx: &mut Cx) {
        let f = &mut self.active.filters[self.active.task as usize];
        if f.enabled.len() == f.files.len() {
            f.enabled.clear();
        } else {
            f.enabled.clone_from(&f.files);
        }
        self.repair = None;
        self.change(cx);
    }
}

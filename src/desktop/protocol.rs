use super::*;
use coverage::File;
use gpui_kit::TestSupportExt;

pub(super) use engine::CoverageInput as Part;

trait InputDetails {
    fn list(self) -> Option<List>;
    fn title(self, tech: Technology) -> &'static str;
    fn missing(self, tech: Technology) -> &'static str;
}

impl InputDetails for Part {
    fn list(self) -> Option<List> {
        match self {
            Self::Main => Some(List::Main),
            Self::Lte => Some(List::Lte),
            Self::Gsm => Some(List::Gsm),
            Self::Grid | Self::Template => None,
        }
    }

    fn title(self, tech: Technology) -> &'static str {
        match self {
            Self::Main if tech == Technology::Lte => "Meranie LTE",
            Self::Main => "Meranie 5G",
            Self::Lte => "Doplnkové meranie LTE",
            Self::Gsm => "Meranie GSM",
            Self::Grid => "Mriežka územia",
            Self::Template => "Šablóna protokolu",
        }
    }

    fn missing(self, tech: Technology) -> &'static str {
        match self {
            Self::Main if tech == Technology::Lte => {
                "Pridajte pôvodné meranie LTE v CSV alebo SQC."
            }
            Self::Main => "Pridajte pôvodné meranie 5G v CSV alebo SQC.",
            Self::Lte => "Pridajte doplnkové meranie LTE v CSV alebo SQC.",
            Self::Gsm => "Pridajte meranie GSM v CSV.",
            Self::Grid => "Pridajte mriežku územia v CSV.",
            Self::Template => "Pridajte šablónu protokolu v XLSX.",
        }
    }
}

impl Desktop {
    // Drop the input and its review, keeping the CSVs and any prepared export.
    pub(super) fn reset_template_after_switch(&mut self, w: &mut Window, cx: &mut Cx) {
        let template = self.coverage_field(File::Template);
        if !self.reporting() || template.read(cx).value().is_empty() {
            return;
        }
        template.update(cx, |v, cx| v.set_value("", w, cx));
        self.checked = None;
        self.error_part = None;
        self.template_reset = true;
    }

    // The form, missing-input hints and review all use the same list, in
    // display order. CSVs for a previously selected technology stay parked.
    pub(super) fn report_parts(&self) -> Vec<Part> {
        let mut parts = vec![Part::Main];
        if self.needs_lte() {
            parts.push(Part::Lte);
        }
        if self.task == Mode::Area {
            parts.extend([Part::Gsm, Part::Grid]);
        }
        parts.push(Part::Template);
        parts
    }

    fn part_description(&self, part: Part) -> &'static str {
        if part == Part::Lte && self.embedded_lte() {
            return "Použije sa LTE z každého hlavného SQC. Ďalší súbor netreba.";
        }
        let tech = self.coverage.technology;
        let points = self.task == Mode::Points;
        match part {
            Part::Main if points && tech == Technology::Lte => {
                "Jeden súbor na miesto. Poloha, PCI, Frequency v Hz, RSRP a SINR."
            }
            Part::Main if points => "Jeden súbor na miesto. Poloha, PCI, SSRef v Hz, RSRP a SINR.",
            Part::Main if tech == Technology::Lte => {
                "Poloha, Frequency, RSRP a SINR. Pre časť 5G je potrebný aj príznak NR."
            }
            Part::Main => "Záznam 5G s polohou, SSRef a dvojicou RSRP a SINR z rovnakého signálu.",
            Part::Lte if points => {
                "Ku každému 5G súboru jedno LTE s príznakom NR v rovnakom poradí."
            }
            Part::Lte if tech == Technology::Nsa => {
                "LTE s príznakom NR potvrdzuje 5G v tej istej zóne a sieti."
            }
            Part::Lte => "Záznam z rovnakého územia pre samostatnú tabuľku LTE.",
            Part::Gsm if self.coverage.both_gsm => {
                "Záznam z rovnakého územia so stĺpcami TotalPower a SCHPower."
            }
            Part::Gsm if self.coverage.gsm_sch => "Záznam z rovnakého územia so stĺpcom SCHPower.",
            Part::Gsm => "Záznam z rovnakého územia so stĺpcom TotalPower alebo SCHPower.",
            Part::Grid => "Zóny 100 × 100 m v UTM 34N so stĺpcami ID, POCET_OBYV, X_UTM a Y_UTM.",
            Part::Template if points && tech == Technology::Nsa => {
                "Vzor s MCC a MNC nad hlavičkou Dátum. Štyri stĺpce na sieť vrátane NR."
            }
            Part::Template if points => "Vzor s MCC a MNC nad hlavičkou Dátum. Tri stĺpce na sieť.",
            Part::Template if self.coverage.db && tech != Technology::Lte => {
                "Vzor obce DB s tabuľkami GSM, LTE a 5G NR pre nepokrytie vnútri."
            }
            Part::Template => "Vzor obce s tabuľkami GSM, LTE a 5G NR. Vyplníme jeho kópiu.",
        }
    }

    fn part_files(&self, part: Part, cx: &App) -> (usize, String) {
        let single = |file| {
            let path = value(self.coverage_field(file), cx);
            (usize::from(!path.is_empty()), path)
        };
        match part {
            Part::Main => (
                self.sources.len(),
                self.sources
                    .first()
                    .map(|s| s.path.clone())
                    .unwrap_or_default(),
            ),
            Part::Lte if self.embedded_lte() => self.part_files(Part::Main, cx),
            Part::Lte => (
                self.coverage.lte.len(),
                self.coverage.lte.first().cloned().unwrap_or_default(),
            ),
            Part::Gsm => (
                self.coverage.gsm.len(),
                self.coverage.gsm.first().cloned().unwrap_or_default(),
            ),
            Part::Grid => single(File::Grid),
            Part::Template => single(File::Template),
        }
    }

    fn part_issue(&self, part: Part, cx: &App) -> Option<String> {
        let f = &self.coverage;
        let in_main = |s: &String| self.sources.iter().any(|m| &m.path == s);
        match part {
            Part::Main => {
                for src in &self.sources {
                    if let Some(e) = &src.error {
                        return Some(format!("{} · {e}", filename(&src.path)));
                    }
                    if pages::grid_like(src) {
                        return Some(format!(
                            "{} je mriežka. Sem patrí meranie signálu z prístroja.",
                            filename(&src.path)
                        ));
                    }
                    let Some(schema) = &src.schema else { continue };
                    let lte = f.technology == Technology::Lte;
                    let message = match schema.technology.as_str() {
                        "gsm" if self.task == Mode::Area => {
                            "je GSM. Vložte ho do riadka Meranie GSM."
                        }
                        "gsm" => "je GSM. Pre stanovište pridajte LTE alebo 5G.",
                        "lte" if !lte => "je LTE. Pridajte meranie 5G alebo zvoľte hore LTE.",
                        "5g" if lte => {
                            "je 5G. Pridajte meranie LTE alebo zvoľte hore 5G SA či 5G NSA."
                        }
                        _ => continue,
                    };
                    // A combined export may contain both LTE and 5G columns.
                    // The single technology inferred for the file is then
                    // only a hint. Let the usual column check decide.
                    let has_signal = if lte {
                        schema.columns.iter().any(|name| {
                            matches!(engine::token(name).as_str(), "earfcn" | "ltersrp")
                        })
                    } else {
                        engine::suggest_coverage(&schema.columns, f.technology)
                            .get("rsrp")
                            .is_some_and(|name| engine::token(name) != "rsrp")
                    };
                    if has_signal {
                        continue;
                    }
                    return Some(format!("{} {message}", filename(&src.path)));
                }
            }
            Part::Grid => {
                let grid = value(&f.grid, cx);
                if in_main(&grid)
                    || f.gsm.contains(&grid)
                    || self.needs_lte() && f.lte.contains(&grid)
                {
                    return Some(
                        "Tento súbor už je medzi meraniami. Vyberte samostatnú mriežku.".into(),
                    );
                }
                return self.grid_error.clone();
            }
            Part::Gsm => {
                if let Some(path) = f
                    .gsm
                    .iter()
                    .find(|p| in_main(p) || self.needs_lte() && f.lte.contains(*p))
                {
                    return Some(format!(
                        "{} už je medzi inými meraniami. Pridajte samostatný súbor GSM.",
                        filename(path)
                    ));
                }
            }
            Part::Lte => {
                if self.embedded_lte() {
                    return None;
                }
                if let Some(path) = f.lte.iter().find(|p| in_main(p) && !engine::is_sqc(p)) {
                    return Some(format!(
                        "{} už je medzi meraniami 5G. Pridajte samostatný súbor LTE.",
                        filename(path)
                    ));
                }
                if self.task == Mode::Points
                    && !self.sources.is_empty()
                    && f.lte.len() != self.sources.len()
                {
                    return Some(if let Some(main) = self.sources.get(f.lte.len()) {
                        format!(
                            "K súboru {} chýba LTE. Skontrolujte poradie dvojíc.",
                            filename(&main.path)
                        )
                    } else {
                        format!(
                            "K súboru {} chýba 5G. Skontrolujte poradie dvojíc.",
                            filename(&f.lte[self.sources.len()])
                        )
                    });
                }
            }
            Part::Template => {
                let path = value(self.coverage_field(File::Template), cx);
                if !path.is_empty()
                    && !Path::new(&path)
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("xlsx"))
                {
                    return Some("Vyberte jeden súbor Excelu s príponou .xlsx.".into());
                }
            }
        }
        None
    }

    pub(super) fn protocol_hint(&self, cx: &App) -> Option<&'static str> {
        if self.loading || self.grid_loading {
            return Some("Kontrolujem stĺpce…");
        }
        for part in self.report_parts() {
            if self.part_files(part, cx).0 == 0 {
                return Some(part.missing(self.coverage.technology));
            }
            if self.part_issue(part, cx).is_some() {
                return Some(match part {
                    Part::Main => "Opravte označené hlavné meranie.",
                    Part::Gsm => "Opravte výber merania GSM.",
                    Part::Lte if self.task == Mode::Points => {
                        "Spárujte každé 5G meranie s jedným LTE súborom."
                    }
                    Part::Lte => "Opravte výber doplnkového LTE.",
                    Part::Grid => "Opravte výber mriežky územia.",
                    Part::Template => "Vyberte šablónu XLSX.",
                });
            }
        }
        None
    }

    pub(super) fn add_part(&mut self, part: Part, paths: &[PathBuf], w: &mut Window, cx: &mut Cx) {
        if self.locked() || !self.reporting() || !self.report_parts().contains(&part) {
            return;
        }
        if let Some(list) = part.list() {
            self.add(list, paths.to_vec(), w, cx);
            return;
        }
        let ext = if part == Part::Grid { "csv" } else { "xlsx" };
        match paths {
            [path]
                if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext)) =>
            {
                let path = path.to_string_lossy().into_owned();
                if part == Part::Grid {
                    self.set_grid(path, w, cx);
                } else {
                    self.coverage_field(File::Template)
                        .update(cx, |v, cx| v.set_value(path, w, cx));
                    self.change(cx);
                }
            }
            _ => {
                self.fail(if part == Part::Grid {
                    "Do riadka Mriežka územia vložte jeden súbor CSV."
                } else {
                    "Do riadka Šablóna protokolu vložte jeden súbor XLSX."
                });
                cx.notify();
            }
        }
    }

    fn input_row(
        &self,
        part: Part,
        (n, path): (usize, String),
        issue: Option<String>,
        cx: &Cx,
    ) -> Div {
        let p = Palette::new(cx);
        let id = part as usize;
        let populated = n > 0;
        let open = self.expanded_input == Some(part) && !(part == Part::Lte && self.embedded_lte());
        let title = part.title(self.coverage.technology);
        let pending = part == Part::Main && self.loading || part == Part::Grid && self.grid_loading;
        let failed = self.error.is_some() && self.error_part == Some(part);
        let (glyph, color) = if issue.is_some() || failed {
            (Glyph::TriangleAlert, p.error)
        } else if pending {
            (Glyph::Loader, p.subtle)
        } else if populated {
            (Glyph::Check, p.accent)
        } else {
            (Glyph::CircleDashed, p.subtle)
        };
        let details = col()
            .flex_1()
            .gap(px(2.))
            .child(
                row()
                    .gap_2()
                    .child(
                        label(title)
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(failed, |v| v.text_color(p.error)),
                    )
                    .child(tag(
                        match part {
                            Part::Template => "XLSX",
                            Part::Lte if self.embedded_lte() => "Zo SQC",
                            Part::Main | Part::Lte => "CSV / SQC",
                            _ => "CSV",
                        },
                        false,
                        p,
                    ))
                    .when(
                        part == Part::Template && !populated && self.template_reset,
                        |v| {
                            v.child(
                                tag("Po zmene režimu vyberte znova", true, p)
                                    .id("template-reselect")
                                    .test_support(),
                            )
                        },
                    )
                    .when(populated, |v| {
                        v.child(
                            note(
                                if n == 1 {
                                    filename(&path)
                                } else {
                                    format!("{} · spolu {n}", filename(&path))
                                },
                                p,
                            )
                            .truncate()
                            .text_ellipsis_middle()
                            .flex_1(),
                        )
                    }),
            )
            .child(
                note(self.part_description(part), p).when(self.compact, |v| v.text_size(px(13.))),
            )
            .when_some(issue, |v, issue| {
                v.child(note(issue, p).text_color(p.error))
            });

        let mut line = row().gap_3().child(icon(glyph, 19., color)).child(details);
        let embedded = part == Part::Lte && self.embedded_lte();
        if populated && part.list().is_some() && !embedded || part == Part::Template {
            line = line.child(
                tool(
                    ("part-detail", id),
                    if open {
                        Glyph::ChevronLeft
                    } else if part == Part::Template {
                        Glyph::SquarePen
                    } else {
                        Glyph::TableProperties
                    },
                    if open {
                        "Skryť podrobnosti"
                    } else if part == Part::Template {
                        "Zadať cestu k šablóne"
                    } else {
                        "Upraviť zoznam súborov"
                    },
                )
                .when(populated && part.list().is_some(), |b| {
                    b.label(if open { "Zavrieť" } else { "Upraviť" })
                })
                .small()
                .disabled(self.locked())
                .on_click(cx.listener(move |a, _, _, cx| {
                    a.expanded_input = (!open).then_some(part);
                    cx.notify();
                })),
            );
        }
        if populated && part.list().is_none() {
            line = line.child(
                tool(("remove-part", id), Glyph::X, format!("Odobrať · {title}"))
                    .small()
                    .disabled(self.locked())
                    .on_click(cx.listener(move |a, _, w, cx| {
                        if part == Part::Grid {
                            a.set_grid(String::new(), w, cx);
                        } else {
                            a.coverage_field(File::Template)
                                .update(cx, |v, cx| v.set_value("", w, cx));
                            a.change(cx);
                        }
                    })),
            );
        }
        let pick_label = if embedded {
            "Vybrať iné LTE"
        } else if populated && part.list().is_none() {
            "Vymeniť"
        } else if populated {
            "Pridať"
        } else {
            "Vybrať"
        };
        let pick = action(
            ("part-pick", id),
            if populated && part.list().is_none() {
                Glyph::FolderOpen
            } else {
                Glyph::Plus
            },
            pick_label,
        )
        .outline()
        .w(px(if embedded { 154. } else { 100. }))
        .when(self.compact, |b| b.small())
        .accessibility_label(format!("{pick_label} · {title}"))
        .disabled(self.locked())
        .on_click(cx.listener(move |a, _, w, cx| {
            if let Some(list) = part.list() {
                a.pick(list, w, cx);
            } else {
                a.coverage_dialog(
                    if part == Part::Grid {
                        File::Grid
                    } else {
                        File::Template
                    },
                    w,
                    cx,
                );
            }
        }));
        let line = line.child(pick);
        let mut item = col()
            .gap_2()
            .px_3()
            .py(px(if self.compact { 7. } else { 11. }))
            .child(
                col()
                    .id(("report-drop", id))
                    .drag_over::<ExternalPaths>(move |v, _, _, _| v.bg(p.tinted))
                    .on_drop(cx.listener(move |a, paths: &ExternalPaths, w, cx| {
                        a.add_part(part, paths.paths(), w, cx)
                    }))
                    .child(line),
            );
        if open && part == Part::Template {
            item =
                item.child(self.editor(self.coverage_field(File::Template), "Šablóna XLSX", "", p));
        } else if open
            && populated
            && let Some(list) = part.list()
        {
            item = item.child(self.file_list(list, cx));
            if part == Part::Gsm {
                item = item.child(self.gsm_validation(cx));
            } else if part == Part::Lte {
                item = item.child(self.lte_validation(cx));
            }
        }
        if part == Part::Grid
            && populated
            && let Some(i) = self.sources.iter().position(pages::grid_like)
            && !self.sources.iter().any(|s| s.path == path)
        {
            item = item.child(
                row()
                    .gap_2()
                    .child(note("Vyzerá to, že meranie a mriežka sú zamenené.", p))
                    .child(
                        action("swap-grid", Glyph::RefreshCw, "Zameniť súbory")
                            .outline()
                            .small()
                            .on_click(cx.listener(move |a, _, w, cx| a.swap_grid(i, w, cx))),
                    ),
            );
        }
        item
    }

    pub(super) fn protocol_inputs(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let f = &self.coverage;
        let area = self.task == Mode::Area;
        let parts = self.report_parts();
        let mut added = 0;
        let mut problem = self.error.is_some() && self.error_part.is_some();
        let mut files = panel(p).overflow_hidden();
        for (i, &part) in parts.iter().enumerate() {
            if i > 0 {
                files = files.child(rule(p));
            }
            let input = self.part_files(part, cx);
            let issue = self.part_issue(part, cx);
            added += usize::from(input.0 > 0);
            problem |= issue.is_some();
            files = files.child(self.input_row(part, input, issue, cx));
        }
        let status = if problem {
            tag("Treba opraviť", false, p)
                .bg(p.error.opacity(0.09))
                .text_color(p.error)
        } else if self.loading || self.grid_loading {
            tag("Čítam súbory…", false, p)
        } else {
            tag(
                format!("Pridané {added} z {}", parts.len()),
                added == parts.len(),
                p,
            )
        };
        let sub = if area {
            "Pridajte pôvodné merania tej istej obce a vzor Excelu. Zóny vopred vytvárať nemusíte."
        } else {
            "Pridajte pôvodné meranie za každé miesto a vzor Excelu. Každé miesto dostane vlastný riadok."
        };
        let mut top = self.coverage_header(cx);
        if area && f.technology != Technology::Lte {
            top = top
                .child(spring())
                .child(label("DB · nepokrytie vnútri"))
                .child(
                    Switch::new("Protokol DB")
                        .checked(f.db)
                        .color(p.accent)
                        .disabled(self.locked())
                        .accessibility_label(
                            "Protokol DB · nepokryté zóny a obyvatelia vnútri budov",
                        )
                        .on_change(cx.listener(|a, b: &bool, w, cx| {
                            if a.coverage.db != *b {
                                a.coverage.db = *b;
                                a.reset_template_after_switch(w, cx);
                                a.change(cx);
                            }
                        })),
                );
        }
        let mut v = col()
            .gap(px(if self.compact { 10. } else { 15. }))
            .child(intro(self.task_name(), sub, p))
            .child(top)
            .child(
                row()
                    .gap_2()
                    .child(section("Povinné podklady"))
                    .child(status)
                    .child(spring())
                    .child(self.guide_link(cx)),
            )
            .child(files)
            .when(added == 0, |v| {
                v.child(note(
                    "Súbory môžete presunúť z priečinka na príslušný riadok.",
                    p,
                ))
            });
        if self.sources.is_empty()
            && let Some(measurement) = self.parked.get(&Flow::Measurements)
            && !measurement.sources.is_empty()
            && measurement.task.is_coverage()
            && matches!(
                (f.technology, measurement.coverage.technology),
                (Technology::Lte, Technology::Lte)
                    | (
                        Technology::Sa | Technology::Nsa,
                        Technology::Sa | Technology::Nsa
                    )
            )
        {
            v = v.child(
                row()
                    .gap_2()
                    .child(
                        action(
                            "reuse-sources",
                            Glyph::Files,
                            "Prevziať hlavné merania zo zón",
                        )
                        .outline()
                        .small()
                        .disabled(self.locked())
                        .on_click(cx.listener(|a, _, w, cx| {
                            if let Some(other) = a.parked.get(&Flow::Measurements) {
                                let paths = other
                                    .sources
                                    .iter()
                                    .map(|s| PathBuf::from(&s.path))
                                    .collect();
                                a.add(List::Main, paths, w, cx);
                            }
                        })),
                    )
                    .child(
                        note(
                            format!(
                                "{} · počet súborov {}",
                                filename(&measurement.sources[0].path),
                                measurement.sources.len()
                            ),
                            p,
                        )
                        .flex_1()
                        .truncate()
                        .text_ellipsis_middle(),
                    ),
            );
        }
        if area {
            v=v.child(section("Údaje o obci · voliteľné"))
                .child(pair(
                    col().gap_1().child(self.editor(&f.place,"Meraná obec","",p))
                        .child(note("Názov zapíšeme do Excelu. Výber zón sa tým nezmení.",p)),
                    col().gap_1().child(self.editor(&f.code,"Kód obce","",p))
                        .child(note("KOD_OBEC aj s úvodnými nulami obmedzí výpočet. Prázdne pole zahrnie všetky navštívené zóny.",p))
                ));
        } else {
            if self.needs_lte() {
                v = v.child(self.lte_pairs(cx));
            }
            v = v.child(self.point_radius(cx));
        }
        if !self.sources.is_empty() {
            v = v.child(self.signal_options(cx)).child(self.shortcuts(cx));
        }
        v
    }
}

impl Desktop {
    pub(super) fn protocol_summary(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let tech = self.coverage.technology;
        let mut info = panel(p).p_3().gap_2().child(
            row()
                .gap_2()
                .child(icon(Glyph::FileSpreadsheet, 18., p.accent))
                .child(section(self.task_name()))
                .child(tag(tech.label(), true, p))
                .when(
                    self.task == Mode::Area && self.coverage.db && tech != Technology::Lte,
                    |v| v.child(tag("DB", false, p)),
                )
                .child(spring())
                .child(
                    self.jump(
                        "protocol-change",
                        Glyph::Files,
                        "Zmeniť podklady",
                        Page::Files,
                        cx,
                    )
                    .outline()
                    .small(),
                ),
        );
        for part in self.report_parts() {
            let (n, path) = self.part_files(part, cx);
            info = info.child(
                row()
                    .gap_2()
                    .child(icon(Glyph::Check, 15., p.accent))
                    .child(label(part.title(tech)).w(px(196.)))
                    .child(
                        note(filename(&path), p)
                            .flex_1()
                            .truncate()
                            .text_ellipsis_middle(),
                    )
                    .when(n > 1, |v| v.child(tag(format!("Spolu {n}"), false, p))),
            );
        }
        if self.task == Mode::Area {
            let code = value(&self.coverage.code, cx);
            let name = value(&self.coverage.place, cx);
            let name = if name.is_empty() {
                "bez názvu".to_owned()
            } else {
                name
            };
            let scope = if code.is_empty() {
                "všetky navštívené zóny".into()
            } else {
                format!("KOD_OBEC {code}")
            };
            info = info.child(rule(p)).child(note(
                format!("V protokole · {name}     Výpočet · {scope}"),
                p,
            ));
        }
        info
    }
}

impl Desktop {
    // The full path and error chain stay available via Copy and in the log.
    pub(super) fn concise_input_error(&self, message: &str, cx: &App) -> String {
        let Some(part) = self.error_part else {
            return message.to_owned();
        };
        let Some(detail) = message.strip_prefix(&format!("{part}: ")) else {
            return message.to_owned();
        };
        let (n, path) = self.part_files(part, cx);
        let short = if n == 1 && !path.is_empty() {
            detail.replacen(&path, &filename(&path), 1)
        } else {
            detail.to_owned()
        };
        format!("{} · {short}", part.title(self.coverage.technology))
    }
}

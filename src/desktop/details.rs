use super::*;

impl Desktop {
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
        let mut v = col()
            .gap_4()
            .child(intro("Kam uložiť výsledky?", "Prázdna cesta znamená priečinok prvého merania. Výsledný zošit sa predvolene uloží vedľa prvého CSV.", p));
        if !self.collisions.is_empty() {
            v = v.child(notice(
                format!("Tieto súbory už existujú. Pred prepísaním overte ich názvy alebo zmeňte priečinok.\n{}", self.collisions.join("\n")),
                true,
                p,
            ));
        }
        let paths = self.export_paths(cx);
        let Some(done) = &self.result else { return v };
        if !self.current_result(cx) {
            v = v.child(notice(
                format!("Ukladáte posledný dokončený výpočet pre {}. Neskoršie zmeny v ňom nie sú zahrnuté.", filename(&done.config().file_path)),
                true,
                p,
            ));
        }
        v = v.child(
            row()
                .gap_2()
                .child(icon(Glyph::FolderOpen, 17., p.accent))
                .child(
                    note(
                        Path::new(&paths[0])
                            .parent()
                            .unwrap_or(Path::new("."))
                            .to_string_lossy()
                            .into_owned(),
                        p,
                    )
                    .flex_1()
                    .truncate()
                    .text_ellipsis_middle(),
                )
                .child(
                    action(
                        "output-folder",
                        Glyph::FolderOpen,
                        "Vybrať priečinok pre všetky",
                    )
                    .outline()
                    .disabled(self.locked())
                    .on_click(cx.listener(|a, _, w, cx| a.choose_folder(w, cx))),
                )
                .child(
                    action("reset-paths", Glyph::RotateCcw, "Obnoviť cesty")
                        .outline()
                        .disabled(self.locked())
                        .on_click(cx.listener(|a, _, w, cx| {
                            for field in a.current_outputs() {
                                field.update(cx, |v, cx| v.set_value("", w, cx));
                            }
                            if a.export_paths(cx).len() > 2 {
                                a.coverage_field(coverage::File::Workbook)
                                    .update(cx, |v, cx| v.set_value("", w, cx));
                            }
                            a.change(cx);
                        })),
                ),
        );
        for (i, title) in self.output_labels().into_iter().enumerate() {
            v = v.child(
                col()
                    .gap_2()
                    .child(label(format!(
                        "{title} · {}",
                        if self.output_task() == Mode::Frequencies {
                            "Frekvencie a zhoda operátora"
                        } else if i == 0 {
                            "Podrobné výsledky CSV"
                        } else {
                            "Súhrn podľa sietí CSV"
                        }
                    )))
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
        if let Some(path) = paths.get(2) {
            v = v
                .child(self.coverage_file(coverage::File::Workbook, cx))
                .child(note(path.clone(), p).truncate().text_ellipsis_middle());
        }
        v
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
            "{cmd} O   Pridať CSV        {cmd} Enter   Pokračovať        {cmd} L   Denník        Esc   Späť"
        );
        col()
            .gap_5()
            .child(heading(format!(
                "100mscript  ·  {}",
                env!("CARGO_PKG_VERSION")
            )))
            .child(note("Merania mobilných sietí sa vyhodnocujú priamo na tomto počítači.", p))
            .child(rule(p))
            .child(page_title("Mapa", "Merania zobrazia body z CSV pred výpočtom. V režime Spolu sú modré body pôvodné merania nad výsledkom vybranej siete. Koliesko približuje, ťahanie posúva, kláves 0 zobrazí všetky body. Podklad Slovenska funguje offline.", p))
            .child(
                Button::new("about-basemap")
                    .ghost()
                    .small()
                    .label("© OpenStreetMap contributors · ODbL 1.0 · Geofabrik")
                    .on_click(|_, _, cx| cx.open_url("https://www.openstreetmap.org/copyright")),
            )
            .child(page_title("Pokrytie", "Vyberte GSM, LTE, 5G NSA alebo 5G SA. Každá sieť má vlastný výsledok vonku aj vnútri. Chýbajúce merania sa počítajú ako nepokryté. V QGIS použite X_SJTSK a Y_SJTSK s EPSG 5514.", p))
            .child(page_title("Trasa a štvorce", "Samostatné prejazdy sa zarovnajú podľa GPS. Rozdelený záznam môžete spojiť v poradí súborov. Na mape vyberte rozsah úsekov alebo časový výrez pre ďalší výpočet.", p))
            .child(page_title("Územie a stanovištia", "Pre obec pridajte mriežku UTM 34N s počtom obyvateľov. Každá navštívená zóna sa započíta raz. Na stanovištiach patrí každému miestu samostatný súbor. Výsledky môžete zapísať aj do kópie šablóny XLSX.", p))
            .child(page_title("Pôvodné zóny", "Zachovávajú pôvodný formát CSV, výber podľa kanála a PCI, voliteľné dopĺňanie prázdnych úsekov aj časovú synchronizáciu NSA.", p))
            .child(page_title("Frekvencie LTE + 5G", "Vyberie najsilnejšie meranie pre každú fyzickú frekvenciu v Hz. BW určuje odchýlku na každú stranu v MHz. Výsledky uloží osobitne pre LTE a 5G.", p))
            .child(rule(p))
            .child(note(shortcuts, p))
            .child(note("Jakub Vysocan  ·  Rust a GPUI", p))
    }
}

impl Desktop {
    pub(super) fn help_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut v = col().gap_4().child(intro(
            "Pomoc pri vyhodnotení",
            "Po návrate budú súbory aj rozpracované nastavenia na svojom mieste.",
            p,
        ));
        let guides = [
            (
                "Čo vybrať na začiatku?",
                "Pre obec použite meranie aj definičnú mriežku. Na jazdu stačí záznam s polohou. Pre stanovištia pripravte jeden súbor za každé miesto. Pôvodné zóny zachovávajú starý výpočet aj formát CSV.",
            ),
            (
                "Ako vyzerá mriežka územia?",
                "Každý riadok opisuje jednu zónu 100 × 100 m. ID je celé jedinečné číslo, POCET_OBYV je počet obyvateľov. X_UTM a Y_UTM sú súradnice stredu v UTM 34N v násobkoch 100 m. So zadaným kódom obce treba aj KOD_OBEC. Nuly na začiatku sú významné.",
            ),
            (
                "Kedy sa použijú filtre?",
                "Pri pokrytí najprv skontrolujeme polohu, výkon a ďalšie požadované polia. Pri určovaní siete použijeme filtre. Aj riadok s prázdnymi kódmi sa môže zachovať, ak ho pravidlo priradí. Bez platnej siete ho vyradíme. Pri kontrole frekvencií filtre overujú zhodu.",
            ),
            (
                "Ako čítať záporné hodnoty a útlm?",
                "−100 dBm je silnejší signál ako −110 dBm. Vonku porovnávame výkon s prahom zvýšeným o korekciu antény. Vnútri pripočítame aj útlm budovy. Napríklad pri −110 dBm, korekcii 0 dB a útlme 8 dB vychádza minimum vnútri −102 dBm. Ak hodnotíte kvalitu, musí vyhovieť aj SINR.",
            ),
            (
                "Prečo vidím 0 %?",
                "Skontrolujte stĺpce Nevyhoveli a Bez meraní. V prvom prípade máme meranie a podmienka nebola splnená. Pri chýbajúcich meraniach silu signálu nepoznáme. Vyberte sieť, na mape kliknite na miesto a prečítajte si dôvod. Pred uložením sa môžete vrátiť ku kontrole dát.",
            ),
        ];
        let first = self.current_step() - 1;
        for i in std::iter::once(first).chain((0..guides.len()).filter(|&i| i != first)) {
            let (title, details) = guides[i];
            v = v.child(col().gap_1().child(section(title)).child(note(details, p)));
        }
        v.child(rule(p))
            .child(section("Pojmy v meraniach"))
            .child(note("MCC je kód krajiny a MNC je kód mobilnej siete. Napríklad 231/1 je Orange. PCI označuje rádiovú bunku na danej frekvencii. RSRP je sila signálu a SINR jeho kvalita oproti šumu a rušeniu.", p))
            .child(note("5G SA hodnotí samotné 5G. Pri 5G NSA musí dostupnosť 5G potvrdiť aj LTE s príznakom NR. Konkrétny spôsob závisí od zvolenej úlohy.", p))
            .child(note("Pri kontrole frekvencií zadajte frekvenciu v Hz. Číslo kanála EARFCN alebo NR-ARFCN sa za frekvenciu v Hz nepovažuje.", p))
            .child(section("Ďalšie meranie s rovnakými parametrami"))
            .child(note("V otvorenej aplikácii vyberte Nové meranie a Použiť nastavenia. Ak ich chcete mať aj po zatvorení, vo výsledkoch otvorte Podrobnosti výpočtu a vyberte Zapamätať parametre. Na úvode potom nájdete skratku. Filtre a výber stĺpcov skontrolujte pri každom meraní.", p))
            .child(
                row()
                    .gap_2()
                    .child(self.jump("about", Glyph::Info, "O aplikácii", Page::About, cx))
                    .child(self.jump("help-log", Glyph::Logs, "Technický denník", Page::Log, cx)),
            )
    }
}

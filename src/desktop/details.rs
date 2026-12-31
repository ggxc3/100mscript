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
        let report = self.reporting();
        let mut v = col()
            .gap(px(if self.compact { 8. } else { 16. }))
            .child(if report {
                intro("Kam uložiť protokol?", "Vyplnenú kópiu XLSX uložíme vedľa prvého merania. Môžete zmeniť názov aj priečinok. Pôvodná šablóna zostane zachovaná.", p)
            } else if self.output_task().is_coverage() {
                intro("Export výsledkov do CSV", "Export zahŕňa celý výpočet vrátane miest mimo výrezu mapy. Exteriér a interiér majú samostatné stĺpce.", p)
            } else {
                intro("Kam uložiť výsledky?", "Oba súbory CSV uložíme vedľa prvého merania. Môžete zmeniť priečinok aj názvy súborov.", p)
            });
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
        if !report && done.task().is_coverage() {
            v = v.child(self.csv_scope(done, p, cx));
        }
        v = v.child(
            row()
                .gap_2()
                .child(icon(Glyph::FolderOpen, 17., p.accent))
                .child(
                    note(
                        Path::new(&paths[0])
                            .parent()
                            .filter(|dir| !dir.as_os_str().is_empty() && *dir != Path::new("."))
                            .map_or_else(
                                || "Aktuálny priečinok".to_owned(),
                                |d| d.to_string_lossy().into_owned(),
                            ),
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
                        if report {
                            "Vybrať priečinok"
                        } else {
                            "Vybrať priečinok pre všetky"
                        },
                    )
                    .outline()
                    .disabled(self.locked())
                    .on_click(cx.listener(|a, _, w, cx| a.choose_folder(w, cx))),
                )
                .child(
                    action(
                        "reset-paths",
                        Glyph::RotateCcw,
                        if report {
                            "Obnoviť cestu"
                        } else {
                            "Obnoviť cesty"
                        },
                    )
                    .outline()
                    .disabled(self.locked())
                    .on_click(cx.listener(|a, _, w, cx| {
                        if a.reporting() {
                            a.coverage_field(coverage::File::Workbook)
                                .update(cx, |v, cx| v.set_value("", w, cx));
                        } else {
                            for field in a.current_outputs() {
                                field.update(cx, |v, cx| v.set_value("", w, cx));
                            }
                        }
                        a.change(cx);
                    })),
                ),
        );
        if report {
            return v.child(
                panel(p)
                    .p_4()
                    .gap_3()
                    .child(self.workbook_destination(cx))
                    .child(
                        row()
                            .gap_2()
                            .child(icon(Glyph::FileSpreadsheet, 20., p.accent))
                            .child(
                                label(filename(&paths[0]))
                                    .truncate()
                                    .text_ellipsis_middle()
                                    .flex_1(),
                            )
                            .child(
                                self.copy_button(("copy-output", 0usize), paths[0].clone(), cx)
                                    .small(),
                            ),
                    )
                    .child(note(paths[0].clone(), p).truncate().text_ellipsis_middle()),
            );
        }
        for (i, title) in self.output_labels().into_iter().enumerate() {
            v = v.child(
                col()
                    .gap(px(if self.compact { 5. } else { 8. }))
                    .child(label(format!(
                        "{title} · {}",
                        if self.output_task() == Mode::Frequencies {
                            "Frekvencie a zhoda operátora"
                        } else if i == 0 {
                            "Podrobné výsledky CSV"
                        } else {
                            "Súhrn pokrytia CSV"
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
                    )
                    .child(self.csv_selection(done, i, p, cx)),
            );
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
            "{cmd} O   Pridať meranie        {cmd} Enter   Pokračovať        {cmd} L   Denník        Esc   Späť"
        );
        col()
            .gap_5()
            .child(heading(format!(
                "100mscript  ·  {}",
                env!("CARGO_PKG_VERSION")
            )))
            .child(note("Merania mobilných sietí sa vyhodnocujú priamo na tomto počítači.", p))
            .child(rule(p))
            .child(page_title("Mapa", "V režime Obe vrstvy vidíte pôvodné merania nad výsledkom vybranej siete. Koliesko približuje, ťahanie posúva, kláves 0 zobrazí všetky body. Freemap Slovensko je v aplikácii a funguje bez internetu. Pri priblížení uvidíte aj budovy a vrstevnice. Nad mapou môžete skryť názvy alebo zvýraznenie tunelov.", p))
            .child(page_title("Časový výrez na mape", "V časti Čas zvoľte Vybrať na mape. Kliknite na dva body alebo na označený tunel. Ak pri portáloch nájdeme vhodné GPS body, navrhneme oba časy. Skontrolujte prejazd a potvrďte výber. Pri ďalšom výpočte sa čas vynechá vo všetkých sieťach, na trase celé dotknuté úseky.", p))
            .child(
                Button::new("about-basemap")
                    .ghost()
                    .small()
                    .label("© OpenStreetMap contributors · ODbL 1.0 · Geofabrik")
                    .on_click(|_, _, cx| cx.open_url("https://www.openstreetmap.org/copyright")),
            )
            .child(page_title("Pokrytie", "Vyberte GSM, LTE, 5G NSA alebo 5G SA. Každá sieť má vlastný výsledok vonku aj vnútri. Chýbajúce merania sa počítajú ako nepokryté. V QGIS použite X_SJTSK a Y_SJTSK s EPSG 5514.", p))
            .child(page_title("Trasa a štvorce", "Samostatné prejazdy sa zarovnajú podľa GPS. Rozdelený záznam môžete spojiť v poradí súborov. Na mape vyberte rozsah úsekov alebo časový výrez pre ďalší výpočet.", p))
            .child(page_title("Územie a stanovištia", "Pre obec pridajte mriežku UTM 34N s počtom obyvateľov. Každá navštívená zóna sa započíta raz. Na stanovištiach patrí každému miestu samostatný súbor. Na vyplnenie Excelu vyberte na úvodnej obrazovke Protokoly.", p))
            .child(page_title("Pôvodné zóny", "Zachovávajú pôvodný formát CSV, výber podľa kanála a PCI, voliteľné dopĺňanie prázdnych úsekov aj časovú synchronizáciu NSA.", p))
            .child(page_title("Frekvencie LTE + 5G", "Vyberie najsilnejšie meranie pre každú fyzickú frekvenciu v Hz. BW určuje odchýlku na každú stranu v MHz. Výsledky uloží osobitne pre LTE a 5G.", p))
            .child(rule(p))
            .child(page_title("Aspoň jedna sieť", "Pri každej technológii sa miesto započíta raz, ak v ňom vyhovie jedna alebo viac sietí. Exteriér a interiér sa hodnotia zvlášť. Pri obciach sa počítajú len navštívené zóny a ich obyvatelia.", p))
            .child(page_title("Stĺpce CSV", "Pri ukladaní zvoľte Operátori samostatne alebo Najlepší operátor. Druhá možnosť uloží za každé miesto a technológiu celý riadok najlepšej siete. Cez Vybrať stĺpce ponechajte aj zvolenú dvojicu RSRP a SINR.", p))
            .child(page_title("Protokol PDF", "Pri voľbe Podľa tabuliek má každá sieť vlastnú mapu. Výrez, prostredie a vzhľad značiek nastavíte raz pre všetky mapy. Ak chcete uložiť len otvorený pohľad, zvoľte Iba aktuálna mapa.", p))
            .child(note(shortcuts, p))
            .child(note("Jakub Vysocan  ·  Blood, Rust a GPUI", p))
            .child(rule(p))
            .child(section("Písmo Inter v protokoloch PDF"))
            .child(note(include_str!("../../assets/fonts/Inter-LICENSE"), p))
            .child(rule(p))
            .child(section("Blood"))
            .child(note(include_str!("../../assets/Blood-LICENSE.txt"), p))
    }
}

impl Desktop {
    pub(super) fn guide_link(&self, cx: &Cx) -> Button {
        self.jump(
            "input-guide",
            Glyph::CircleQuestionMark,
            "Čo má byť v súboroch?",
            Page::Help,
            cx,
        )
        .small()
    }

    fn input_guide(&self, p: Palette) -> Div {
        let mut v = panel(p)
            .gap_2()
            .p_4()
            .child(section(format!("Podklady · {}", self.task_name())));
        if self.frequency() {
            return v.child(note("Pri SQC z ROMES môžete z jedného súboru vybrať LTE, 5G NR alebo obe technológie. Pri CSV nastavte technológiu a fyzickú frekvenciu v Hz. Pre LTE je to zvyčajne Frequency, pre 5G SSRef. Číslo kanála nestačí.",p));
        }
        if self.task == Mode::Zones {
            return v.child(note("Pridajte SQC z ROMES a vyberte LTE alebo 5G NR. Pri synchronizácii sa použijú oba záznamy. Pri CSV treba polohu, MCC, MNC, PCI, frekvenciu alebo kanál, RSRP a SINR. Na synchronizáciu pridajte aj LTE CSV s časom a príznakom NR.",p));
        }
        v=v.child(note("SQC z ROMES vložte raz. Podľa výberu technológie načítame LTE alebo 5G NR. Pri NSA sa z rovnakého súboru použije aj LTE. Ak pridáte vlastné doplnkové LTE, nahradí automatický výber pre celú úlohu.",p))
            .child(note("Pri CSV skontrolujte polohu (Latitude, Longitude), sieť (MCC, MNC), frekvenciu alebo kanál a výkon signálu. Pri 5G a LTE treba aj PCI. Ak hodnotíte kvalitu, pridajte SINR.",p));
        let f = &self.coverage;
        if !self.reporting() || f.technology != Technology::Lte {
            v=v.child(note("5G · Napríklad SSRef, SSS-RSRP a SSS-SINR. Výkon a kvalita musia byť z rovnakého signálu. SA hodnotí 5G samostatne. Pri NSA ho potvrdzuje LTE s príznakom 5G NR alebo NR.",p));
        }
        if !self.reporting() || self.needs_lte() || f.technology == Technology::Lte {
            v=v.child(note("LTE · Napríklad Frequency, RSRP a SINR. Na priradenie sietí pomocou filtrov v Hz je potrebná fyzická frekvencia.",p));
        }
        if !self.reporting() || self.task == Mode::Area {
            v=v.child(note("GSM · Frekvencia alebo ARFCN a výkony TotalPower aj SCHPower. Pri kontrole jedného výkonu stačí vybraný stĺpec.",p));
        }
        let role = match self.task {
            Mode::Area => {
                "Mriežka · Samostatné CSV so zónami 100 × 100 m. Obsahuje ID, POCET_OBYV, X_UTM a Y_UTM v UTM 34N. Ak vyberáte len jednu obec, treba aj stĺpec KOD_OBEC."
            }
            Mode::Points => {
                "Stanovištia · Jedno SQC alebo CSV za každé miesto. Keď zadáte LTE osobitne, prvé LTE patrí k prvému 5G, druhé k druhému a tak ďalej."
            }
            _ => {
                "Trasa · Pri častiach jednej jazdy zachovajte ich poradie. Pre NSA musia byť v oboch technológiách porovnateľné časy."
            }
        };
        v = v.child(note(role, p));
        if self.reporting() {
            let template = if self.task == Mode::Area {
                "Vzor obce XLSX · Na prvom hárku majú byť Meraná obec, Dátum merania, obe korekcie a tabuľky GSM, LTE a 5G NR s kódmi sietí a súčtami. Pri LTE sa tabuľka 5G vyplní z príznaku NR. Režim DB vyžaduje vzor nepokrytia vnútri a priame meranie 5G."
            } else {
                "Vzor stanovíšť XLSX · Na prvom hárku hľadajte hlavičku Dátum a nad ňou kódy MCC a MNC. Na každú sieť treba tri stĺpce, pri NSA aj štvrtý pre NR. Merania musia mať frekvenciu v Hz. Date a Time vyplnia dátum a čas."
            };
            v = v.child(rule(p)).child(note(template, p));
        }
        v
    }

    pub(super) fn help_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut v = col().gap_4().child(intro(
            "Pomoc pri vyhodnotení",
            "Po návrate budú súbory aj rozpracované nastavenia na svojom mieste.",
            p,
        ));
        if self.current_step() > 1 {
            v = v.child(self.input_guide(p));
        }
        let guides = [
            (
                "Čo vybrať na začiatku?",
                "Pre dve CSV zvoľte Zóny a merania. Na vyplnenie Excelu zvoľte Protokoly. V oboch postupoch môžete z výsledkov otvoriť mapu a uložiť Protokol PDF. Začnite pôvodnými meraniami z prístroja.",
            ),
            (
                "Ako vyzerá mriežka územia?",
                "Každý riadok opisuje jednu zónu 100 × 100 m. ID je celé jedinečné číslo, POCET_OBYV je počet obyvateľov. X_UTM a Y_UTM sú súradnice stredu v UTM 34N v násobkoch 100 m. So zadaným kódom obce treba aj KOD_OBEC. Nuly na začiatku sú významné.",
            ),
            (
                "Kedy sa použijú filtre?",
                "Použijeme len vlastné TXT zapnuté v časti Filtre. Pri pokrytí najprv skontrolujeme polohu, výkon a ďalšie požadované polia. Pri určovaní siete použijeme filtre. Aj riadok s prázdnymi kódmi sa môže zachovať, ak ho pravidlo priradí. Bez platnej siete ho vyradíme. Pri kontrole frekvencií filtre overujú zhodu.",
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
            if i == 1 && first != 0 {
                continue;
            }
            if i == 4 && self.reporting() {
                v=v.child(section("Ako uložiť Excel?")).child(note("V nastaveniach vyberte Pripraviť protokol. V náhľade skontrolujte riadky šablóny a upozornenia. Vyberte Uložiť protokol, nastavte cieľ a potvrďte Uložiť XLSX.",p));
                continue;
            }
            v = v.child(col().gap_1().child(section(title)).child(note(details, p)));
        }
        v.child(section("Ako odovzdať výsledky s mapou?"))
            .child(note("Na mape nastavte výrez a cez Vzhľad upravte značky. V Protokole PDF ponechajte Oboje a Podľa tabuliek pre mapy všetkých operátorov aj spoločného pokrytia. Skontrolujte počet máp a zvoľte Uložiť PDF. Tabuľky zahŕňajú celý výpočet, legenda len zobrazený výrez.",p))
            .child(rule(p))
            .child(section("Pojmy v meraniach"))
            .child(note("MCC je kód krajiny a MNC je kód mobilnej siete. Napríklad 231/1 je Orange. PCI označuje rádiovú bunku na danej frekvencii. RSRP je sila signálu a SINR jeho kvalita oproti šumu a rušeniu.", p))
            .child(note("5G SA hodnotí samotné 5G. Pri 5G NSA musí dostupnosť 5G potvrdiť aj LTE s príznakom NR. Konkrétny spôsob závisí od zvolenej úlohy.", p))
            .child(note("Pri kontrole frekvencií zadajte frekvenciu v Hz. Číslo kanála EARFCN alebo NR-ARFCN sa za frekvenciu v Hz nepovažuje.", p))
            .child(section("Ďalšie meranie s rovnakými parametrami"))
            .child(note("V otvorenej aplikácii vyberte Nové meranie alebo Nový protokol a potom Použiť nastavenia. Ak ich chcete mať aj po zatvorení, vo výsledkoch otvorte Podrobnosti výpočtu a vyberte Zapamätať parametre. Na úvode potom nájdete skratku. Filtre a výber stĺpcov skontrolujte pri každom meraní.", p))
            .child(
                row()
                    .gap_2()
                    .child(self.jump("about", Glyph::Info, "O aplikácii", Page::About, cx))
                    .child(self.jump("help-log", Glyph::Logs, "Technický denník", Page::Log, cx)),
            )
    }
}

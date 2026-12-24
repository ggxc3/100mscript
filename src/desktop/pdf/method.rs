use super::*;

impl Book<'_> {
    fn detail(&mut self, label: &str, value: impl AsRef<str>) {
        let lines = wrap(&self.fonts, value.as_ref(), BODY, SPACE - 143.);
        if lines.is_empty() {
            return;
        }
        self.reserve(14. * (lines.len().min(6) as f32) + 13., "PODKLADY A POSTUP");
        let s = self.current();
        s.line(M, s.y, SPACE, RULE);
        s.text(M, s.y + 17., label, Type(9.5, true, GRAY));
        s.y += 7.;
        for line in lines {
            self.reserve(15., "PODKLADY A POSTUP");
            let s = self.current();
            s.text(M + 143., s.y + 10., line, BODY);
            s.y += 14.;
        }
        self.current().y += 7.;
    }

    fn detail_section(&mut self, title: &str) {
        self.reserve(84., "PODKLADY A POSTUP");
        self.current().y += 10.;
        self.current().heading(title);
    }
}

impl Report {
    fn source_list(&self) -> Vec<(String, String)> {
        let mut files = vec![];
        let c = &self.config;
        let mut add = |path: &str, label: &str| {
            if path.is_empty() {
                return;
            }
            let name = path.rsplit(['/', '\\']).next().unwrap_or("");
            files.push((label.to_owned(), name.to_owned()));
        };
        if c.task() == Mode::Frequencies {
            for input in &c.frequency_inputs {
                add(
                    &input.file_path,
                    if input.technology == "5g" {
                        "5G NR"
                    } else {
                        "LTE"
                    },
                );
            }
        } else {
            let paths = if c.input_file_paths.is_empty() {
                std::slice::from_ref(&c.file_path)
            } else {
                &c.input_file_paths
            };
            for path in paths {
                let tag = if c.task().is_coverage() {
                    c.coverage.technology.label()
                } else if c.mobile_mode_enabled {
                    "5G NSA"
                } else if engine::is_sqc(path) {
                    match c.sqc_technology {
                        SqcStream::Lte => "LTE",
                        SqcStream::Nr => "5G NR",
                    }
                } else {
                    "Meranie"
                };
                add(path, tag)
            }
        }
        for path in c
            .coverage
            .lte
            .input_file_paths
            .iter()
            .chain(&c.mobile_nsa_lte_file_paths)
        {
            add(path, "Doplnkové LTE")
        }
        if c.mobile_nsa_lte_file_paths.is_empty() {
            add(&c.mobile_nsa_lte_file_path, "Doplnkové LTE")
        }
        for path in &c.coverage.gsm.input_file_paths {
            add(path, "Doplnkové GSM")
        }
        files
    }
    fn radio(&self, book: &mut Book) {
        let c = &self.config;
        let opt = &c.coverage;
        let tech = opt.technology;
        book.detail(
            "Úprava prahov",
            format!(
                "Anténa {} dB  ·  Útlm budovy {} dB",
                decimal(opt.antenna_db),
                decimal(opt.building_db)
            ),
        );
        for kind in [tech, Technology::Lte, Technology::Gsm]
            .into_iter()
            .enumerate()
            .filter_map(|(i, k)| {
                (i == 0
                    || k != tech
                        && (self
                            .summary
                            .overall_coverage
                            .iter()
                            .any(|t| t.technology == k.label())
                            || k == Technology::Lte
                                && tech == Technology::Nsa
                                && c.task() == Mode::Area))
                    .then_some(k)
            })
        {
            let outside = engine::SignalLimits::from_config(c, kind, false);
            let inside = engine::SignalLimits::from_config(c, kind, true);
            let mut line = format!(
                "Výkon v exteriéri od {} dBm, v interiéri od {} dBm.",
                decimal(outside.power),
                decimal(inside.power)
            );
            if let Some(q) = outside.quality {
                line.push_str(&format!(" SINR od {} dB.", decimal(q)));
            } else if kind != Technology::Gsm {
                line.push_str(" Bez kontroly SINR.");
            }
            if let Some(limit) = outside.max_speed_kmh {
                line.push_str(&format!(" Limit rýchlosti {} km/h.", decimal(limit)));
            }
            book.detail(kind.label(), line);
        }
        if tech == Technology::Nsa {
            let text = match c.task() {
                Mode::Area => {
                    "V tej istej zóne a sieti musí vyhovovať aj LTE s indikáciou NR. Podmienka sa preveruje osobitne pre exteriér a interiér."
                }
                Mode::Points => {
                    "Na tom istom stanovišti sa vyžaduje indikácia NR v meraní LTE rovnakej siete."
                }
                _ => &format!(
                    "Časové párovanie s LTE rovnakej siete. Tolerancia {} ms.",
                    c.mobile_time_tolerance_ms
                ),
            };
            book.detail("Potvrdenie 5G NSA", text);
        }
        if self
            .summary
            .overall_coverage
            .iter()
            .any(|t| t.technology == "NR z LTE")
        {
            book.detail("NR z LTE","Tento údaj vyjadruje indikáciu NR pri vyhovujúcom LTE. Samostatné meranie výkonu NR sa z neho nedá určiť.");
        }
    }

    pub(super) fn method(&self, book: &mut Book) {
        book.start("PODKLADY A POSTUP", false);
        let s = book.current();
        s.text(M, 101., "Podmienky vyhodnotenia", Type(21., true, INK));
        s.y = 121.;
        let c = &self.config;
        let opt = &c.coverage;
        let r = &self.summary;
        let geometry = match c.task() {
            Mode::Area => "Štvorce 100 × 100 m podľa referenčnej mriežky UTM 34N.".into(),
            Mode::Points => format!("Stanovištia s polomerom {} m.", decimal(opt.radius_m)),
            _ if self.segmented() => {
                format!("Úseky po trase s dĺžkou {} m.", decimal(c.zone_size_m))
            }
            _ => format!("Štvorce so stranou {} m.", decimal(c.zone_size_m)),
        };
        book.detail("Hodnotené miesta", geometry);
        if c.task() == Mode::Area {
            if !opt.municipality_code.is_empty() {
                book.detail("Kód obce", &opt.municipality_code);
            } else if r.municipal_coverage.first().is_some_and(|first| {
                !first.code.is_empty() && r.municipal_coverage.iter().all(|t| t.code == first.code)
            }) {
                book.detail("Kód obce", &r.municipal_coverage[0].code);
            }
            book.detail("Rozsah hodnotenia","Výsledky platia pre navštívené zóny. Nepreskúmané časti územia sa do podielu nezarátavajú. Zóny bez merania jednej siete zostávajú v jej základe. Pomlčka označuje chýbajúci údaj alebo nulový základ.");
        }
        if self.segmented() && (opt.start_segment.is_some() || opt.end_segment.is_some()) {
            let from = opt
                .start_segment
                .map_or_else(|| "začiatku".to_owned(), |n| n.to_string());
            let to = opt
                .end_segment
                .map_or_else(|| "konca".to_owned(), |n| n.to_string());
            book.detail("Rozsah úsekov", format!("Od {from} do {to}"));
        }
        match c.task() {
            Mode::Frequencies => {
                book.detail(
                    "Kontrola pásma",
                    format!(
                        "LTE ±{} MHz  ·  5G ±{} MHz",
                        decimal(c.frequency_lte_bv_mhz),
                        decimal(c.frequency_5g_bv_mhz)
                    ),
                );
                book.detail("Jednotka hodnotenia","Riadok zastupuje frekvenciu v konkrétnej sieti a hodnotenom mieste. Zhoda frekvencie sama osebe neurčuje pokrytie signálom.");
            }
            Mode::Zones => {
                book.detail(
                    "Prahy signálu",
                    format!(
                        "RSRP od {} dBm. Ak je dostupný SINR, vyžaduje sa aspoň {} dB.",
                        decimal(c.rsrp_threshold),
                        decimal(c.sinr_threshold)
                    ),
                );
                if c.mobile_mode_enabled {
                    book.detail(
                        "Mobilné 5G NSA",
                        format!(
                            "Vyžaduje sa potvrdenie NR. Tolerancia párovania s LTE je {} ms.",
                            c.mobile_time_tolerance_ms
                        ),
                    );
                }
            }
            _ => self.radio(book),
        }
        let files = self.source_list();
        let filters = c.filter_paths.as_deref().unwrap_or_default();
        book.detail(
            "Podklady",
            format!(
                "Vstupy meraní {}  ·  Aktívne filtre {}  ·  Časové výrezy {}",
                files.len(),
                filters.len(),
                c.time_windows.len()
            ),
        );
        if self.warnings {
            book.detail(
                "Kontrola vstupov",
                "Pri výpočte boli potvrdené upozornenia zo vstupnej kontroly.",
            );
        }
        if let Some(d) = &r.diagnostics {
            book.detail(
                "Kontrola meraní",
                format!(
                    "Načítané riadky {}  ·  Neplatné riadky {}",
                    count(d.read),
                    count(d.invalid)
                ),
            );
            let issues = [
                ("mimo mriežky", d.outside_grid),
                ("mimo obce", d.outside_municipality),
                ("mimo polomeru", d.outside_radius),
                ("bez LTE v exteriéri", d.missing_anchor),
                ("prázdne úseky", d.empty_segments),
            ];
            let summary = issues
                .into_iter()
                .filter(|(_, n)| *n > 0)
                .map(|(label, n)| format!("{label} {}", count(n)))
                .collect::<Vec<_>>()
                .join("  ·  ");
            book.detail("Ďalšie zistenia", summary);
            if !d.warnings.is_empty() {
                book.detail("Upozornenia",format!("Pri výpočte vznikli upozornenia ({}). Podrobnosti sú vo výsledkoch aplikácie.",d.warnings.len()));
            }
        }
        if r.excluded_measurements > 0 || r.excluded_zones > 0 {
            book.detail(
                "Vynechané",
                format!(
                    "Merania {}  ·  Zóny alebo úseky {}",
                    count(r.excluded_measurements),
                    count(r.excluded_zones)
                ),
            );
        }
        if c.task() == Mode::Zones && r.generated_rows > 0 {
            book.detail(
                "Doplnené riadky",
                format!("{} riadkov bez vlastného merania.", count(r.generated_rows)),
            );
        }
        if self.map.is_some() {
            book.detail("Mapová príloha","Mapa zobrazuje vybraný výrez a vrstvy. Tabuľky vychádzajú z celého výpočtu. Veľkosť značky na mape nemení hodnotené územie.");
        }
        if !c.time_windows.is_empty() {
            book.detail_section("Vynechané časové intervaly");
            for (i, t) in c.time_windows.iter().enumerate() {
                book.detail(
                    &format!("Výrez {}", i + 1),
                    format!("{}   až   {}", t.start, t.end),
                );
            }
        }
        if self.info.sources {
            book.detail_section("Použité súbory");
            for (i, (tag, name)) in files.into_iter().enumerate() {
                book.detail(&format!("{}  ·  {tag}", i + 1), name);
            }
            for (label, path) in [
                ("Mriežka", &opt.grid_file_path),
                ("Šablóna", &opt.template_path),
            ]
            .into_iter()
            .chain(filters.iter().map(|f| ("Filter", f)))
            {
                book.detail(label, path.rsplit(['/', '\\']).next().unwrap_or(""));
            }
        }
        book.reserve(105., "VYHOTOVENIE");
        let s = book.pages.last_mut().unwrap();
        let y = (s.y + 45.).max(BOTTOM - 44.);
        if !self.info.author.is_empty() {
            s.fit(&book.fonts, (M, y - 8.), &self.info.author, LABEL, 221.)
        }
        s.line(M, y, 226., GRAY);
        s.line(WIDTH - M - 226., y, 226., GRAY);
        s.text(M, y + 16., "Vyhotovil / vyhotovila", NOTE);
        s.text(WIDTH - M - 226., y + 16., "Podpis", NOTE);
    }
}

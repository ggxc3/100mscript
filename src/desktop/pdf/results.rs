use super::*;

fn pct(n: f64) -> String {
    format!("{n:.2} %").replace('.', ",")
}
fn covered(n: u64, all: u64) -> String {
    if all == 0 {
        "–".into()
    } else {
        format!(
            "{}\n{} z {}",
            pct(100. * n as f64 / all as f64),
            count(n as usize),
            count(all as usize)
        )
    }
}

fn operator(mcc: &str, mnc: &str) -> String {
    let code = format!("{mcc}/{mnc}");
    if let (Ok(a), Ok(b)) = (mcc.parse(), mnc.parse()) {
        let name = network((a, b));
        if name != format!("{a}/{b}") {
            return format!("{name}\n{code}");
        }
    }
    code
}

impl Report {
    fn cover(&self, book: &mut Book) {
        book.start("PROTOKOL", false);
        book.signature();
        let s = book.pages.last_mut().unwrap();
        let info = &self.info;
        let f = &book.fonts;
        s.text(
            M,
            101.,
            "Protokol o vyhodnotení meraní",
            Type(25., true, INK),
        );
        s.text(M, 125., self.title(), Type(13., true, GREEN));
        s.y = 143.;
        let mut place = info.location.clone();
        if self.config.task() == Mode::Area {
            let code = self.config.coverage.municipality_code.trim();
            let towns = &self.summary.municipal_coverage;
            let code = if code.is_empty()
                && let Some(town) = towns.first()
                && towns.iter().all(|t| t.code == town.code)
            {
                town.code.as_str()
            } else {
                code
            };
            if !code.is_empty() && !place.contains(code) {
                if !place.is_empty() {
                    place.push_str("  ·  ");
                }
                place.push_str(&format!("Kód obce {code}"));
            }
        }
        let row = |s: &mut Sheet, left: &str, a: &str, right: &str, b: &str| {
            let field = |s: &mut Sheet, x: f32, title: &str, text: &str| {
                if text.is_empty() {
                    return;
                }
                s.text(x, s.y + 8., title, SMALL);
                s.fit(f, (x, s.y + 24.), text, LABEL, SPACE * 0.5 - 12.);
            };
            if a.is_empty() && b.is_empty() {
                return;
            }
            field(s, M, left, a);
            field(s, M + SPACE * 0.5 + 5., right, b);
            s.y += 36.;
        };
        row(
            s,
            if self.config.task() == Mode::Area {
                "OBEC / ÚZEMIE"
            } else {
                "MIESTO MERANIA"
            },
            &place,
            "ČÍSLO PROTOKOLU",
            &info.reference,
        );
        row(
            s,
            "TERMÍN MERANIA",
            &info.measured,
            "DÁTUM VYHOTOVENIA",
            &info.issued,
        );
        s.y += 5.;
    }

    fn highlight(&self, book: &mut Book, t: &CoverageTotals) {
        let s = book.pages.last_mut().unwrap();
        let y = s.y;
        let f = &book.fonts;
        let unit = self.unit().to_lowercase();
        let population = self.config.task() == Mode::Area && t.residents > 0;
        let height = if population { 134. } else { 112. };
        s.area([M, y, SPACE, height], TINT, 7.);
        s.text(
            M + 15.,
            y + 21.,
            format!("Aspoň jedna sieť   /   {}", t.technology),
            Type(11.5, true, GREEN),
        );
        s.right(f, WIDTH - M - 15., y + 21., "SPOLOČNÉ POKRYTIE", SMALL);
        s.line(M + 15., y + 31., SPACE - 30., RULE);
        s.area([M + SPACE / 2., y + 44., 0.8, height - 59.], RULE, 0.);
        for (indoor, n, people, pct_z, pct_p) in [
            (
                false,
                t.outside,
                t.residents_outside,
                t.outside_percent,
                t.residents_outside_percent,
            ),
            (
                true,
                t.inside,
                t.residents_inside,
                t.inside_percent,
                t.residents_inside_percent,
            ),
        ] {
            let x = M + 15. + if indoor { SPACE * 0.5 } else { 0. };
            s.text(
                x,
                y + 51.,
                if indoor { "Interiér" } else { "Exteriér" },
                LABEL,
            );
            s.text(
                x,
                y + 81.,
                if t.zones == 0 {
                    "–".into()
                } else {
                    pct(pct_z)
                },
                Type(24., true, GREEN),
            );
            let detail = format!("{} z {}  ·  {unit}", count(n), count(t.zones));
            s.fit(f, (x, y + 99.), &detail, BODY, 215.);
            if let Some(v) = pct_p.filter(|_| population) {
                let detail = format!(
                    "Obyvatelia   {}   ({} z {})",
                    pct(v),
                    count(people as usize),
                    count(t.residents as usize)
                );
                s.fit(f, (x, y + 118.), &detail, Type(9.2, true, INK), 216.);
            }
        }
        s.y += height + 11.;
        let text = match self.config.task() {
            Mode::Area => {
                "Každá navštívená zóna sa započítava raz. Stačí, aby v nej vyhovela jedna sieť danej technológie. Podiel obyvateľov sa počíta z obyvateľov navštívených zón."
            }
            Mode::Points => {
                "Stanovište je pokryté, ak na ňom vyhovuje aspoň jedna sieť danej technológie. Každé stanovište sa započítava raz."
            }
            _ => {
                "Každé hodnotené miesto sa započítava raz. Stačí, aby na ňom vyhovela aspoň jedna sieť danej technológie."
            }
        };
        s.paragraph(f, text, NOTE);
        s.y += 10.;
    }
    fn totals_table(&self, title: String, first: &'static str) -> Table {
        let mut head = vec![first, self.unit(), "Bez\nmerania", "Exteriér", "Interiér"];
        if self.config.task() == Mode::Area {
            head.extend(["Obyvatelia\nexteriér", "Obyvatelia\ninteriér"])
        }
        Table::new(title, 108., &head)
    }
    fn totals_row(&self, table: &mut Table, label: String, t: &CoverageTotals, combined: bool) {
        let mut cells = vec![
            label,
            count(t.zones),
            count(t.missing),
            covered(t.outside as u64, t.zones as u64),
            covered(t.inside as u64, t.zones as u64),
        ];
        if self.config.task() == Mode::Area {
            cells.extend([
                covered(t.residents_outside, t.residents),
                covered(t.residents_inside, t.residents),
            ]);
        }
        table.add(cells, combined);
    }
    fn coverage_tables(&self, book: &mut Book) {
        let summary = &self.summary;
        let combined = self.info.scope != CoverageExport::Operators;
        let individual = self.info.scope != CoverageExport::AnyNetwork;
        if let Some(t) = summary.overall_coverage.first().filter(|_| combined) {
            self.highlight(book, t);
        } else {
            let s = book.pages.last_mut().unwrap();
            let text = if self.config.task() == Mode::Area {
                "Hodnotenie zahŕňa len navštívené zóny. Zóny bez merania konkrétnej siete zostávajú v základe pre túto sieť."
            } else {
                "Podiely sú vypočítané za hodnotené miesta každej technológie."
            };
            s.paragraph(&book.fonts, text, NOTE);
        }
        if individual {
            for group in summary
                .coverage_stats
                .chunk_by(|a, b| a.technology == b.technology)
            {
                let name = &group[0].technology;
                let mut table = self.totals_table(
                    format!("{name}  ·  pokrytie podľa siete"),
                    "Sieť\nMCC / MNC",
                );
                for op in group {
                    self.totals_row(
                        &mut table,
                        operator(&op.mcc.to_string(), &op.mnc.to_string()),
                        op,
                        false,
                    );
                }
                if let Some(t) = summary
                    .overall_coverage
                    .iter()
                    .find(|t| t.technology == *name && combined)
                {
                    self.totals_row(&mut table, "Aspoň jedna sieť".into(), t, true);
                }
                table.draw(book);
            }
        } else {
            let mut table =
                self.totals_table("Pokrytie bez ohľadu na operátora".into(), "Technológia");
            for t in &summary.overall_coverage {
                self.totals_row(&mut table, t.technology.clone(), t, true);
            }
            table.draw(book);
        }
        if combined {
            for group in summary
                .municipal_coverage
                .chunk_by(|a, b| a.totals.technology == b.totals.technology)
            {
                if group.len() < 2 {
                    continue;
                }
                let name = &group[0].totals.technology;
                let mut table = self.totals_table(
                    format!("{name}  ·  aspoň jedna sieť podľa obce"),
                    "Kód obce",
                );
                for town in group {
                    let label = if town.code.is_empty() {
                        "Bez kódu"
                    } else {
                        town.code.as_str()
                    };
                    self.totals_row(&mut table, label.into(), &town.totals, false);
                }
                table.draw(book);
            }
        }
        if individual && self.config.task() == Mode::Points {
            let mut table = Table::new(
                "Hodnoty v protokole stanovíšť",
                113.,
                &[
                    "Sieť",
                    "Stanovište",
                    "Výkon\ndBm",
                    "SINR\ndB",
                    "Frekvencia\nMHz",
                    "NR",
                ],
            );
            for row in &summary.workbook_rows {
                if let engine::WorkbookRow::Station {
                    station,
                    network: (a, b),
                    measured,
                    power,
                    quality,
                    mhz,
                    nr,
                    ..
                } = row
                {
                    let field = |s: Option<f64>| {
                        s.filter(|_| *measured)
                            .map(decimal)
                            .unwrap_or_else(|| "–".into())
                    };
                    table.add(
                        vec![
                            operator(&a.to_string(), &b.to_string()),
                            count(*station),
                            field(Some(*power)),
                            field(*quality),
                            field(Some(*mhz)),
                            match nr.filter(|_| *measured) {
                                Some(true) => "Áno",
                                Some(false) => "Nie",
                                _ => "–",
                            }
                            .into(),
                        ],
                        false,
                    )
                }
            }
            table.draw(book);
        }
    }
    fn legacy_tables(&self, book: &mut Book) {
        let r = &self.summary;
        let freq = self.config.task() == Mode::Frequencies;
        let s = book.pages.last_mut().unwrap();
        let y = s.y;
        s.area([M, y, SPACE, 78.], TINT, 6.);
        for (i, (name, n)) in [
            (self.unit(), r.exported_zones),
            ("Operátori", r.unique_operators),
            ("Výsledné riadky", r.exported_rows),
        ]
        .into_iter()
        .enumerate()
        {
            let x = M + 15. + i as f32 * SPACE / 3.;
            s.text(x, y + 23., name, LABEL);
            s.text(x, y + 57., count(n), Type(22., true, GREEN));
        }
        s.y += 102.;
        if freq {
            let mut t = Table::new(
                "Frekvencie podľa technológie",
                109.,
                &[
                    "Technológia",
                    "Riadky",
                    "Zhoda stredu",
                    "Aj okraje",
                    "Zhoda s BW",
                ],
            );
            for row in &r.frequency_stats {
                let matching = |n: usize| {
                    if self.filters() {
                        count(n)
                    } else {
                        "–".into()
                    }
                };
                t.add(
                    vec![
                        row.technology.to_uppercase(),
                        count(row.rows),
                        matching(row.matching),
                        matching(row.matching_bw),
                        if self.filters() {
                            covered(row.matching_bw as u64, row.rows as u64)
                        } else {
                            "–".into()
                        },
                    ],
                    false,
                )
            }
            t.draw(book);
            let text = if self.filters() {
                "Zhoda s BW vyžaduje, aby aj okraje kontrolovaného pásma spĺňali podmienky filtra."
            } else {
                "Kontrola filtrov bola vypnutá. Pre tieto frekvencie sa zhoda nevyhodnocovala."
            };
            book.pages
                .last_mut()
                .unwrap()
                .paragraph(&book.fonts, text, NOTE);
        } else {
            let mut t = Table::new(
                "Výsledky podľa operátora",
                116.,
                &[
                    "Sieť\nMCC / MNC",
                    "Spolu",
                    "Vyhovuje",
                    "Nevyhovuje",
                    "Podiel",
                ],
            );
            for row in &r.operator_stats {
                let all = row.good + row.bad;
                t.add(
                    vec![
                        operator(&row.mcc, &row.mnc),
                        count(all),
                        count(row.good),
                        count(row.bad),
                        covered(row.good as u64, all as u64),
                    ],
                    false,
                );
            }
            t.draw(book);
        }
    }
    pub(super) fn results(&self, book: &mut Book) {
        self.cover(book);
        if self.config.task().is_coverage() {
            self.coverage_tables(book)
        } else {
            self.legacy_tables(book)
        }
        let s = &self.summary;
        if s.overall_coverage.iter().all(|t| t.zones == 0) && s.exported_rows == 0 {
            book.reserve(62., "VÝSLEDKY MERANÍ");
            book.pages.last_mut().unwrap().paragraph(&book.fonts,"Po nastavených výrezoch a filtroch nezostali údaje na vyhodnotenie. Z tohto merania sa nedá určiť pokrytie.",Type(10.5,true,AMBER));
        }
    }
}

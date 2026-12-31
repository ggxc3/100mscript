use super::*;
use gpui_kit::Focusable;
use job::parse_number;

#[derive(Clone, Copy)]
enum Range {
    Number,
    Positive,
    OptionalLimit,
    Milliseconds,
}
impl Range {
    fn issue(self, field: &Field, cx: &App) -> Option<&'static str> {
        let text = value(field, cx);
        if matches!(self, Self::Milliseconds) {
            return (!text.parse::<i64>().is_ok_and(|v| v >= 0))
                .then_some("Zadajte celé číslo v milisekundách od nuly vyššie.");
        }
        if text.is_empty() && matches!(self, Self::OptionalLimit) {
            return None;
        }
        let Ok(n) = parse_number(field, "", cx) else {
            return Some("Zadajte číslo. Môžete použiť čiarku alebo bodku.");
        };
        match self {
            Self::Positive if n <= 0. => Some("Hodnota musí byť väčšia ako nula."),
            Self::OptionalLimit if n < 0. => Some("Zadajte nulu alebo kladné číslo."),
            _ => None,
        }
    }
}

impl Desktop {
    pub(super) fn focus_invalid(&mut self, w: &mut Window, cx: &mut Cx) -> bool {
        let f = &self.coverage;
        let mut fields = Vec::new();
        if self.task == Mode::Points {
            fields.push((&f.radius, Range::Positive));
        }
        if !matches!(self.task, Mode::Area | Mode::Points) {
            fields.push((&self.form.size, Range::Positive));
        }
        if self.task.is_coverage() {
            let t = f.technology as usize;
            fields.push((&f.power[t], Range::Number));
            if f.use_sinr && f.technology != Technology::Gsm {
                fields.push((&f.quality[t], Range::Number));
            }
            fields.extend([(&f.antenna, Range::Number), (&f.building, Range::Number)]);
            if self.needs_lte() && self.task == Mode::Area {
                fields.push((&f.power[Technology::Lte as usize], Range::Number));
                if f.lte_quality {
                    fields.push((&f.quality[Technology::Lte as usize], Range::Number));
                }
            }
            if self.reporting() && self.task == Mode::Area {
                fields.push((&f.power[Technology::Gsm as usize], Range::Number));
            }
            fields.push((&f.speed, Range::OptionalLimit));
        } else if self.frequency() {
            fields.extend(
                self.form
                    .bandwidth
                    .iter()
                    .map(|f| (f, Range::OptionalLimit)),
            );
        } else {
            fields.extend([
                (&self.form.rsrp, Range::Number),
                (&self.form.sinr, Range::Number),
            ]);
        }
        if self.task == Mode::Coverage && self.needs_lte()
            || self.task == Mode::Zones && self.mobile
        {
            fields.push((&self.form.tolerance, Range::Milliseconds));
        }
        let mut invalid = fields
            .into_iter()
            .find(|(f, range)| range.issue(f, cx).is_some())
            .map(|(f, _)| f.clone());
        if invalid.is_none()
            && self.task == Mode::Zones
            && self.empty
            && self.custom
            && job::operators(&value(&self.form.operators, cx)).is_err()
        {
            invalid = Some(self.form.operators.clone());
        }
        if let Some(field) = invalid {
            if field == self.coverage.speed {
                self.advanced = true;
            }
            let on_files = self.page == Page::Files
                && (field == self.form.size || field == self.coverage.radius);
            if !on_files {
                self.navigate(Page::Settings, cx);
            }
            self.focus_page = false;
            field.read(cx).focus_handle(cx).focus(w, cx);
            return true;
        }
        false
    }

    fn amount(
        &self,
        f: &Field,
        title: &'static str,
        unit: &'static str,
        description: &'static str,
        range: Range,
        cx: &Cx,
    ) -> Div {
        let p = Palette::new(cx);
        let issue = range.issue(f, cx);
        let mut v = col()
            .gap(px(5.))
            .child(label(title).font_weight(FontWeight::SEMIBOLD))
            .child(
                Input::new(f)
                    .id(title)
                    .aria_label(title)
                    .disabled(self.locked())
                    .suffix(note(unit, p))
                    .large()
                    .when(issue.is_some(), |b| b.border_color(p.error).border_1()),
            );
        if let Some(msg) = issue {
            v = v.child(
                row()
                    .gap_1()
                    .child(icon(Glyph::CircleAlert, 14., p.error))
                    .child(note(msg, p).text_color(p.error).flex_1()),
            );
        } else if !description.is_empty() {
            v = v.child(note(description, p));
        }
        v
    }

    pub(super) fn geometry(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut options = row().gap_2();
        for (i, (glyph, name)) in [
            (Glyph::Route, "Úseky po trase"),
            (Glyph::Grid2x2, "Štvorce · stred"),
            (Glyph::MapPin, "Štvorce · prvý bod"),
        ]
        .into_iter()
        .enumerate()
        {
            options = options.child(
                action(("geometry", i), glyph, name)
                    .when(self.compact, |b| b.small())
                    .when(self.zone == i, |b| b.primary())
                    .when(self.zone != i, |b| b.outline())
                    .disabled(self.locked())
                    .on_click(cx.listener(move |a, _, _, cx| {
                        if a.zone != i {
                            a.zone = i;
                            a.coverage.clear_span();
                            a.change(cx);
                        }
                    })),
            );
        }
        let title = if self.zone == 0 {
            "Dĺžka úseku"
        } else {
            "Strana štvorca"
        };
        let details = [
            "Vzdialenosť meriame pozdĺž trasy. Poloha vo výstupe označuje začiatok úseku.",
            "Vytvoríme mriežku S-JTSK. Poloha vo výstupe označuje stred štvorca.",
            "Vytvoríme mriežku S-JTSK. Poloha vo výstupe označuje prvé meranie v štvorci.",
        ][self.zone];
        let size = self.amount(&self.form.size, title, "m", "", Range::Positive, cx);
        let mut v = col()
            .gap_3()
            .child(section("Ako rozdeliť merania?"))
            .child(options)
            .child(
                row()
                    .gap_4()
                    .child(div().w(px(196.)).flex_shrink_0().child(size))
                    .child(note(details, p).flex_1()),
            );
        if self.task == Mode::Coverage && self.zone == 0 {
            if self.sources.len() > 1 {
                v = v.child(self.drive_mode(cx));
            }
            if self.selected_range(cx) != [None; 2] {
                let [a, b] = self
                    .coverage
                    .span
                    .map(|v| v.map(|n| n.to_string()).unwrap_or("…".into()));
                v = v.child(
                    row()
                        .gap_2()
                        .child(tag(format!("Vybrané úseky {a} – {b}"), true, p))
                        .child(
                            Button::new("clear-span")
                                .outline()
                                .small()
                                .label("Celá trasa")
                                .disabled(self.locked())
                                .on_click(cx.listener(|a, _, _, cx| {
                                    a.coverage.clear_span();
                                    a.change(cx);
                                })),
                        ),
                );
            }
        }
        v
    }

    pub(super) fn quality_toggle(&self, cx: &Cx) -> Div {
        self.toggle(
            "Zohľadniť SINR",
            "Pri vypnutí rozhoduje iba výkon. Pri zapnutí sa riadky bez platnej kvality vyradia.",
            self.coverage.use_sinr,
            cx,
            |a, b| a.coverage.use_sinr = b,
        )
    }

    pub(super) fn signal_pair(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let names = self.columns[3].names(cx);
        let power = names.get("rsrp").map_or("Chýba výkon", String::as_str);
        let quality = if self.coverage.use_sinr && self.coverage.technology != Technology::Gsm {
            names.get("sinr").map_or("Chýba SINR", String::as_str)
        } else {
            "Bez kontroly SINR"
        };
        let mut v = row().gap_3().flex_wrap().child(
            col()
                .flex_1()
                .child(section("Stĺpce signálu"))
                .child(note(format!("{power}  ·  {quality}"), p)),
        );
        if matches!(self.coverage.technology, Technology::Sa | Technology::Nsa) {
            let mut options = row().gap_1().flex_wrap();
            for (i, prefix) in engine::PAIRS
                .into_iter()
                .chain(["SS", "NRSS", ""])
                .enumerate()
            {
                let find = |suffix: &str| {
                    let key = engine::token(&format!("{prefix}{suffix}"));
                    self.columns[3]
                        .items
                        .iter()
                        .find(|c| {
                            engine::token(c) == key
                                && self.sources.iter().all(|s| {
                                    s.schema.as_ref().is_some_and(|s| {
                                        s.columns.iter().any(|c| engine::token(c) == key)
                                    })
                                })
                        })
                        .cloned()
                };
                let (Some(a), Some(b)) = (find("rsrp"), find("sinr")) else {
                    continue;
                };
                let active = power == a && (quality == b || !self.coverage.use_sinr);
                options = options.child(
                    Button::new(("pair", i))
                        .when(self.compact, |b| b.small())
                        .label(if prefix.is_empty() { "RSRP" } else { prefix })
                        .tooltip(format!("{a} a {b}"))
                        .disabled(self.locked())
                        .when(active, |b| b.primary())
                        .when(!active, |b| b.outline())
                        .on_click(cx.listener(move |app, _, w, cx| {
                            let columns = &mut app.columns[3];
                            for (key, col) in [("rsrp", &a), ("sinr", &b)] {
                                columns.fields.insert(
                                    key,
                                    choice(columns.items.clone(), Some(col.clone()), w, cx),
                                );
                            }
                            app.change(cx);
                        })),
                );
            }
            v = v.child(options);
        }
        v.child(
            tool("edit-columns", Glyph::SquarePen, "Vybrať stĺpce ručne")
                .disabled(self.locked())
                .on_click(cx.listener(|a, _, _, cx| a.navigate(Page::Mapping, cx))),
        )
    }

    fn limits(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let f = &self.coverage;
        let t = f.technology as usize;
        let power = self.amount(
            &f.power[t],
            "Minimálna sila signálu",
            "dBm",
            if f.technology == Technology::Gsm {
                "Výkon vybraného stĺpca GSM."
            } else {
                "Výkon prijatého signálu (RSRP)."
            },
            Range::Number,
            cx,
        );
        let quality = if f.technology == Technology::Gsm {
            self.gsm_validation(cx)
        } else if f.use_sinr {
            self.amount(
                &f.quality[t],
                "Minimálna kvalita",
                "dB",
                "Kvalita signálu oproti rušeniu a šumu (SINR).",
                Range::Number,
                cx,
            )
        } else {
            notice(
                "Kontrola SINR je vypnutá. Hodnotí sa iba výkon. Zapnete ju v ďalších nastaveniach.",
                false,
                p,
            )
        };
        let mut v = col().gap_4().child(pair(power, quality)).child(pair(
            self.amount(
                &f.antenna,
                "Korekcia antény",
                "dB",
                "Pripočíta sa aj so znamienkom vonku aj vnútri.",
                Range::Number,
                cx,
            ),
            self.amount(
                &f.building,
                "Útlm budovy",
                "dB",
                "Pripočíta sa k požiadavke na signál vnútri.",
                Range::Number,
                cx,
            ),
        ));
        if let [Ok(base), Ok(antenna), Ok(building)] =
            [&f.power[t], &f.antenna, &f.building].map(|f| parse_number(f, "", cx))
        {
            let outside = base + antenna;
            let inside = outside + building;
            let level = |glyph, title: &'static str, n| {
                row()
                    .gap_3()
                    .flex_1()
                    .justify_center()
                    .child(icon(glyph, 19., p.accent))
                    .child(label(title))
                    .child(section(format!("{} dBm", decimal(n))))
            };
            if outside.is_finite() && inside.is_finite() {
                v = v.child(
                    row()
                        .h(px(if self.compact { 50. } else { 62. }))
                        .rounded(px(12.))
                        .bg(p.tinted)
                        .text_color(p.accent)
                        .child(level(Glyph::Sun, "Vonku", outside))
                        .child(div().h(px(24.)).w(px(1.)).bg(p.muted_line))
                        .child(level(Glyph::House, "Vnútri", inside)),
                );
            } else {
                v = v.child(notice(
                    "Súčet je mimo rozsahu. Skontrolujte výkon a korekcie.",
                    true,
                    p,
                ));
            }
        }
        v.child(
            row().child(
                self.jump(
                    "limits-help",
                    Glyph::CircleQuestionMark,
                    "Ako čítať záporné hodnoty a útlm?",
                    Page::Help,
                    cx,
                )
                .small()
                .text_color(p.accent),
            ),
        )
        .child(self.signal_pair(cx))
    }

    pub(super) fn lte_validation(&self, cx: &Cx) -> Div {
        self.toggle(
            "Vyžadovať SINR v LTE",
            "Pri zapnutí vyradíme neúplné riadky LTE.",
            self.coverage.lte_quality,
            cx,
            |a, b| a.coverage.lte_quality = b,
        )
    }

    fn more_limits(&self, mut v: Div, cx: &Cx) -> Div {
        let f = &self.coverage;
        if self.task == Mode::Coverage && self.needs_lte()
            || self.task == Mode::Zones && self.mobile
        {
            v = v.child(self.amount(
                &self.form.tolerance,
                "Tolerancia času",
                "ms",
                "Ako ďaleko pred alebo po meraní hľadáme potvrdenie cez LTE.",
                Range::Milliseconds,
                cx,
            ));
        }
        if self.task == Mode::Area && self.needs_lte() {
            let i = Technology::Lte as usize;
            v = v
                .child(section("Podmienky pre doplnkové LTE"))
                .child(pair(
                    self.amount(
                        &f.power[i],
                        "Prah LTE",
                        "dBm",
                        "Minimálny výkon v LTE pred korekciami.",
                        Range::Number,
                        cx,
                    ),
                    if f.lte_quality {
                        self.amount(
                            &f.quality[i],
                            "SINR LTE",
                            "dB",
                            "Kvalita signálu v LTE.",
                            Range::Number,
                            cx,
                        )
                    } else {
                        div()
                    },
                ))
                .child(self.lte_validation(cx));
        }
        if self.task == Mode::Area && self.reporting() {
            v = v
                .child(section("Doplnkové GSM v protokole"))
                .child(self.amount(
                    &f.power[Technology::Gsm as usize],
                    "Prah GSM",
                    "dBm",
                    "Minimálny výkon pre GSM pred korekciami.",
                    Range::Number,
                    cx,
                ))
                .child(self.toggle(
                    "Použiť SCHPower pre GSM",
                    "Predvolene sa uprednostní TotalPower.",
                    f.gsm_sch,
                    cx,
                    |a, b| a.coverage.gsm_sch = b,
                ))
                .child(self.gsm_validation(cx));
        }
        v
    }

    fn advanced_options(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let f = &self.coverage;
        let mut v = col().gap_2().child(self.shortcuts(cx));
        if self.task.is_coverage() {
            if f.technology != Technology::Gsm {
                v = v.child(self.quality_toggle(cx));
            }
            if self.task == Mode::Points {
                v = v.child(self.toggle(
                    "Uprednostniť vyhovujúcu bunku",
                    "Štandardne sa vyberie najsilnejší priemer. Pri zapnutí má prednosť bunka, ktorá splnila prahy.",
                    f.point_prefer,
                    cx,
                    |a, b| a.coverage.point_prefer = b,
                ));
            }
            if matches!(f.technology, Technology::Lte | Technology::Nsa)
                || self.task == Mode::Area && self.reporting()
            {
                v = v.child(self.editor(
                    &f.nr_column,
                    "Stĺpec príznaku NR v LTE · voliteľné",
                    "",
                    p,
                ));
            }
            let speed = if self.task == Mode::Coverage {
                "Prázdne pole ponechá merania bez obmedzenia rýchlosti."
            } else {
                "Prázdne pole znamená pre LTE a GSM limit 150 km/h, pre 5G bez obmedzenia."
            };
            v = v.child(self.amount(
                &f.speed,
                "Najvyššia rýchlosť",
                "km/h",
                speed,
                Range::OptionalLimit,
                cx,
            ));
        }
        v
    }

    pub(super) fn point_radius(&self, cx: &Cx) -> Div {
        self.amount(
            &self.coverage.radius,
            "Polomer stanovišťa",
            "m",
            "Stred je priemer polôh v súbore. Započítajú sa aj body presne na hranici.",
            Range::Positive,
            cx,
        )
    }
    pub(super) fn settings_page(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let (title, details) = match self.task {
            Mode::Frequencies if self.current_filters().enabled.is_empty() => (
                "Ako rozdeliť merania?",
                "Bez zapnutých filtrov sa zhoda siete nekontroluje. Šírky pásma BW môžete nechať na nule.",
            ),
            Mode::Frequencies => (
                "Ktoré pásma skontrolovať?",
                "Okrem stredu frekvencie skontrolujeme aj oba okraje podľa nastavenej odchýlky.",
            ),
            Mode::Zones => (
                "Ako vyhodnotiť pôvodné zóny?",
                "Nastavte spôsob rozdelenia meraní a prahy pre pôvodný výpočet.",
            ),
            Mode::Points => (
                "Kedy je stanovište pokryté?",
                "Vyberte polomer a prahy podľa metodiky. Rovnosť s prahom stačí.",
            ),
            _ => (
                "Kedy je zóna pokrytá?",
                "Upravte minimá podľa metodiky. Rovnosť s prahom stačí.",
            ),
        };
        let mut v = col().gap_4().child(intro(title, details, p));
        if !matches!(self.task, Mode::Area | Mode::Points) {
            v = v.child(self.geometry(cx)).child(rule(p));
        }
        if self.task == Mode::Points {
            v = v.child(self.point_radius(cx));
        }
        if self.task.is_coverage() {
            if self.reporting() {
                v = v.child(section(format!(
                    "Hlavné meranie · {}",
                    self.coverage.technology.label()
                )));
            }
            v = v.child(self.limits(cx));
        } else if self.frequency() {
            v = v
                .child(pair(
                    self.amount(
                        &self.form.bandwidth[0],
                        "BW pre LTE",
                        "MHz",
                        "Odchýlka ± od stredu LTE. Nula overí len stred.",
                        Range::OptionalLimit,
                        cx,
                    ),
                    self.amount(
                        &self.form.bandwidth[1],
                        "BW pre 5G",
                        "MHz",
                        "Odchýlka ± od stredu 5G. Nula overí len stred.",
                        Range::OptionalLimit,
                        cx,
                    ),
                ))
                .child(notice("V každej zóne sa pre operátora, frekvenciu a technológiu vyberie najsilnejšie RSRP. Ostatné PCI sa uložia do samostatného stĺpca.", false, p));
        } else {
            v = v
                .child(pair(
                    self.amount(
                        &self.form.rsrp,
                        "RSRP",
                        "dBm",
                        "Minimálny výkon signálu.",
                        Range::Number,
                        cx,
                    ),
                    self.amount(
                        &self.form.sinr,
                        "SINR",
                        "dB",
                        "Minimálna kvalita signálu.",
                        Range::Number,
                        cx,
                    ),
                ))
                .child(self.toggle(
                    "Doplniť prázdne zóny a úseky",
                    "Vygeneruje chýbajúce merania operátorov s RSRP −174 dBm.",
                    self.empty,
                    cx,
                    |a, b| a.empty = b,
                ));
            if self.empty {
                v = v.child(self.toggle(
                    "Pridať vlastných operátorov",
                    "Zadajte MCC:MNC alebo MCC:MNC:PCI. Viac operátorov oddeľte medzerou.",
                    self.custom,
                    cx,
                    |a, b| a.custom = b,
                ));
                if self.custom {
                    let issue = job::operators(&value(&self.form.operators, cx)).err();
                    v = v
                        .child(
                            Input::new(&self.form.operators)
                                .id("operators")
                                .aria_label("Vlastní operátori")
                                .disabled(self.locked()),
                        )
                        .when_some(issue, |v, e| {
                            v.child(note(e.to_string(), p).text_color(p.error))
                        });
                }
            }
        }
        v = self.more_limits(v, cx).child(rule(p)).child(
            row()
                .child(
                    action(
                        "advanced",
                        Glyph::SlidersHorizontal,
                        if self.advanced {
                            "Skryť ďalšie nastavenia"
                        } else {
                            "Ďalšie nastavenia"
                        },
                    )
                    .ghost()
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.advanced = !a.advanced;
                        cx.notify();
                    })),
                )
                .child(spring())
                .child(note(
                    format!(
                        "Zapnuté filtre · {}     Intervaly · {}",
                        self.filter_paths().len(),
                        if self.pause_intervals {
                            0
                        } else {
                            self.timings.len()
                        }
                    ),
                    p,
                )),
        );
        if self.advanced {
            v = v.child(self.advanced_options(cx));
        } else {
            let f = &self.coverage;
            let mut active = Vec::new();
            if self.task.is_coverage() {
                if f.share {
                    active.push("Zdieľanie siete".to_string());
                }
                if self.task == Mode::Points && f.point_prefer {
                    active.push("Prednosť vyhovujúcej bunky".into());
                }
                if !value(&f.speed, cx).is_empty() {
                    active.push(format!("Rýchlosť do {} km/h", value(&f.speed, cx)));
                }
                if matches!(f.technology, Technology::Nsa | Technology::Lte)
                    && !value(&f.nr_column, cx).is_empty()
                {
                    active.push(format!("NR · {}", value(&f.nr_column, cx)));
                }
            } else if self.task == Mode::Zones && self.originals {
                active.push("Ponechať pôvodné riadky".into());
            }
            if self.pause_intervals && !self.timings.is_empty() {
                active.push("Časové intervaly sú pozastavené".into());
            }
            if !active.is_empty() {
                v = v.child(note(active.join("    ·    "), p));
            }
        }
        if self.config(cx).is_ok() && self.checked_now(cx).is_none() {
            let message = "Pred výpočtom zopakujeme kontrolu dát. Pri upozorneniach sa zastavíme.";
            v = v.child(notice(message, false, p));
        }
        v
    }
}

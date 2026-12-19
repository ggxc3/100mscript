use super::*;
use job::parse_number;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum File {
    Grid,
    Template,
    Workbook,
}

/// Changes that can move a measurement to a different segment invalidate
/// ranges taken from the old map. Thresholds and time cuts do not move it.
#[derive(PartialEq)]
pub(super) struct RouteInputs {
    technology: Technology,
    columns: Names,
    size: Option<f64>,
    speed: String,
    use_sinr: bool,
    both_gsm: bool,
    contiguous: bool,
    filters: Vec<String>,
    encodings: Vec<Encoding>,
}

pub(super) struct CoverageForm {
    pub last: Mode,
    pub technology: Technology,
    pub manual_tech: bool,
    pub lte: Vec<String>,
    pub gsm: Vec<String>,
    pub use_sinr: bool,
    pub share: bool,
    pub contiguous: bool,
    pub span: [Option<u64>; 2],
    pub cut_start: Option<(usize, i64, i64)>,
    pub grid: Field,
    pub(super) code: Field,
    place: Field,
    radius: Field,
    speed: Field,
    power: [Field; 4],
    quality: [Field; 4],
    antenna: Field,
    building: Field,
    point_prefer: bool,
    both_gsm: bool,
    pub(super) gsm_sch: bool,
    nr_column: Field,
    lte_quality: bool,
    report: [bool; 2],
    template: [Field; 2],
    workbook: [Field; 2],
    db: bool,
}

impl CoverageForm {
    pub fn new(w: &mut Window, cx: &mut Cx) -> Self {
        Self {
            last: Mode::Coverage,
            technology: Technology::Lte,
            manual_tech: false,
            lte: vec![],
            gsm: vec![],
            use_sinr: true,
            share: false,
            contiguous: false,
            span: [None; 2],
            cut_start: None,
            grid: field("", "Definičný súbor CSV", w, cx),
            code: field("", "Všetky obce", w, cx),
            place: field("", "Názov do protokolu", w, cx),
            radius: field("1,5", "1,5", w, cx),
            speed: field("", "Predvolené", w, cx),
            power: std::array::from_fn(|_| field("-110", "dBm", w, cx)),
            quality: std::array::from_fn(|_| field("-5", "dB", w, cx)),
            antenna: field("0", "0", w, cx),
            building: field("0", "0", w, cx),
            point_prefer: false,
            both_gsm: true,
            gsm_sch: false,
            nr_column: field("", "5G NR alebo NR", w, cx),
            lte_quality: true,
            report: [false; 2],
            template: std::array::from_fn(|_| field("", "Vyber vzor XLSX", w, cx)),
            workbook: std::array::from_fn(|_| field("", "Vedľa výsledku CSV", w, cx)),
            db: false,
        }
    }
    pub fn clear_span(&mut self) {
        self.span = [None; 2];
        self.cut_start = None;
    }
    pub fn protected(&self, cx: &App) -> Vec<String> {
        self.lte
            .iter()
            .chain(&self.gsm)
            .cloned()
            .chain(
                self.template
                    .iter()
                    .chain(&self.workbook)
                    .chain([&self.grid])
                    .map(|f| value(f, cx))
                    .filter(|s| !s.is_empty()),
            )
            .collect()
    }
}
impl Desktop {
    // Text input notifications can arrive after a keyboard shortcut to run.
    // Check geometry once more when building the actual job configuration.
    fn selected_range(&self, cx: &App) -> [Option<u64>; 2] {
        if self.coverage.span != [None; 2]
            && self
                .result
                .as_ref()
                .is_some_and(|done| done.route == self.route_inputs(cx))
        {
            self.coverage.span
        } else {
            [None; 2]
        }
    }

    pub(super) fn route_inputs(&self, cx: &App) -> Option<RouteInputs> {
        (self.task == Mode::Coverage && self.zone == 0).then(|| RouteInputs {
            technology: self.coverage.technology,
            columns: self.columns[3].names(cx),
            size: parse_number(&self.form.size, "Dĺžka", cx).ok(),
            speed: value(&self.coverage.speed, cx),
            use_sinr: self.coverage.use_sinr,
            both_gsm: self.coverage.both_gsm,
            contiguous: self.coverage.contiguous,
            filters: self.filter_paths(),
            encodings: self.sources.iter().map(|s| s.charset(cx)).collect(),
        })
    }

    fn point_index(&self) -> usize {
        usize::from(self.task == Mode::Points)
    }
    pub(super) fn reporting(&self) -> bool {
        matches!(self.task, Mode::Area | Mode::Points)
            && self.coverage.technology != Technology::Gsm
            && self.coverage.report[self.point_index()]
    }
    pub(super) fn coverage_field(&self, which: File) -> &Field {
        match which {
            File::Grid => &self.coverage.grid,
            File::Template => &self.coverage.template[self.point_index()],
            File::Workbook => &self.coverage.workbook[self.point_index()],
        }
    }
    pub(super) fn workbook_path(&self, cx: &App) -> Option<String> {
        self.reporting().then(|| {
            let path = value(self.coverage_field(File::Workbook), cx);
            if path.is_empty() {
                Path::new(&self.paths(cx)[0])
                    .with_extension("xlsx")
                    .to_string_lossy()
                    .into_owned()
            } else {
                path
            }
        })
    }
    pub(super) fn coverage_dialog(&mut self, which: File, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        let (title, ext) = match which {
            File::Grid => ("Mriežka UTM 34N", "csv"),
            File::Template => ("Šablóna protokolu", "xlsx"),
            File::Workbook => ("Uložiť kópiu protokolu", "xlsx"),
        };
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title(title)
            .set_parent(w)
            .add_filter(ext.to_uppercase(), &[ext]);
        let dest = self.workbook_path(cx).unwrap_or_default();
        let base = if which == File::Workbook {
            dialog = dialog.set_file_name(filename(&dest));
            dest
        } else {
            self.paths(cx)[0].clone()
        };
        if let Some(dir) = Path::new(&base).parent().filter(|d| d.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        self.busy_dialog = true;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let selected = if which == File::Workbook {
                dialog.save_file().await
            } else {
                dialog.pick_file().await
            };
            let _ = this.update_in(cx, |app, w, cx| {
                app.busy_dialog = false;
                if let Some(file) = selected {
                    let mut path = file.path().to_path_buf();
                    if which == File::Workbook && path.extension().is_none() {
                        path.set_extension(ext);
                    }
                    app.coverage_field(which).update(cx, |v, cx| {
                        v.set_value(path.to_string_lossy().into_owned(), w, cx)
                    });
                    app.change(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn coverage_mapping(&self, cx: &App) -> Config {
        let mut c = Config {
            mode: Some(self.task),
            column_mapping_names: self.columns[3].names(cx),
            ..Default::default()
        };
        c.coverage.technology = self.coverage.technology;
        c.coverage.use_sinr = self.coverage.use_sinr && self.coverage.technology != Technology::Gsm;
        c.coverage.check_both_gsm_powers = self.coverage.both_gsm;
        if self.coverage.technology == Technology::Lte {
            let nr = value(&self.coverage.nr_column, cx);
            if !nr.is_empty() {
                c.column_mapping_names.insert("nr".into(), nr);
            }
        }
        if !self.columns[3]
            .fields
            .get("sinr")
            .is_some_and(|s| selected(s, cx).is_some())
        {
            c.column_mapping_names.insert("sinr".into(), String::new());
        }
        c
    }

    pub(super) fn configure_coverage(&self, c: &mut Config, cx: &App) -> Result<()> {
        let h = self.coverage_mapping(cx);
        c.coverage = h.coverage;
        c.column_mapping_names = h.column_mapping_names;
        let f = &self.coverage;
        let opt = &mut c.coverage;
        let tech = opt.technology;
        c.include_empty_zones = true;
        c.keep_original_rows = f.share;
        c.rsrp_threshold = parse_number(&f.power[tech as usize], "Prah výkonu", cx)?;
        if opt.use_sinr {
            c.sinr_threshold = parse_number(&f.quality[tech as usize], "SINR", cx)?;
        }
        opt.antenna_db = parse_number(&f.antenna, "Anténa", cx)?;
        opt.building_db = parse_number(&f.building, "Budova", cx)?;
        if !value(&f.speed, cx).is_empty() {
            let speed = parse_number(&f.speed, "Rýchlosť", cx)?;
            ensure!(speed >= 0., "Rýchlosť musí byť nezáporná.");
            opt.max_speed_kmh = Some(speed);
        }
        if self.task == Mode::Area {
            opt.grid_file_path = value(&f.grid, cx);
            ensure!(
                !opt.grid_file_path.is_empty(),
                "Vyber definičný súbor mriežky UTM."
            );
            opt.municipality_code = value(&f.code, cx);
        }
        if self.task == Mode::Points {
            opt.radius_m = parse_number(&f.radius, "Polomer", cx)?;
            ensure!(opt.radius_m > 0., "Polomer musí byť kladný.");
            opt.point_prefer_passing = f.point_prefer;
        }
        if self.task == Mode::Coverage && self.zone == 0 {
            opt.contiguous_files = f.contiguous && self.sources.len() > 1;
            [opt.start_segment, opt.end_segment] = self.selected_range(cx);
        }
        if self.reporting() {
            opt.template_path = value(self.coverage_field(File::Template), cx);
            ensure!(
                !opt.template_path.is_empty(),
                "Vyber šablónu protokolu XLSX."
            );
            opt.workbook_path = self.workbook_path(cx).unwrap_or_default();
            if self.task == Mode::Area {
                opt.municipality = value(&f.place, cx);
                opt.db = f.db && tech != Technology::Lte;
                opt.gsm.input_file_paths = f.gsm.clone();
                if f.gsm_sch {
                    opt.gsm
                        .column_mapping_names
                        .insert("rsrp".into(), "SCHPower".into());
                }
                ensure!(!f.gsm.is_empty(), "Pre protokol obce pridaj GSM CSV.");
                opt.gsm.power_threshold = Some(parse_number(
                    &f.power[Technology::Gsm as usize],
                    "Prah GSM",
                    cx,
                )?);
            }
        }
        if tech == Technology::Nsa
            || self.task == Mode::Area && self.reporting() && tech == Technology::Sa
        {
            opt.lte.input_file_paths = f.lte.clone();
            let nr = value(&f.nr_column, cx);
            if !nr.is_empty() {
                opt.lte.column_mapping_names.insert("nr".into(), nr);
            }
            if self.task == Mode::Points {
                ensure!(
                    f.lte.len() == self.sources.len() || f.lte.is_empty(),
                    "Ku každému 5G súboru pridaj jeden LTE súbor."
                );
            }
            if self.task == Mode::Area {
                ensure!(
                    !self.reporting() || !f.lte.is_empty(),
                    "Pre protokol 5G pridaj LTE CSV."
                );
                opt.lte.power_threshold = Some(parse_number(
                    &f.power[Technology::Lte as usize],
                    "Prah LTE",
                    cx,
                )?);
                if f.lte_quality {
                    opt.lte.sinr_threshold = Some(parse_number(
                        &f.quality[Technology::Lte as usize],
                        "SINR LTE",
                        cx,
                    )?);
                }
            }
            opt.lte.use_sinr = Some(f.lte_quality);
            if self.task == Mode::Coverage {
                c.mobile_time_tolerance_ms = value(&self.form.tolerance, cx)
                    .parse::<i64>()
                    .ok()
                    .filter(|v| *v >= 0)
                    .context("Tolerancia musí byť celé nezáporné číslo v ms.")?;
            }
        }
        Ok(())
    }

    pub(super) fn coverage_file(&self, which: File, cx: &Cx) -> Div {
        let title = match which {
            File::Template => "Šablóna XLSX",
            File::Workbook => "Výsledný zošit XLSX",
            File::Grid => "Mriežka UTM 34N · 100 m",
        };
        let field = self.coverage_field(which);
        col().gap_1().child(label(title)).child(
            row()
                .gap_2()
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(field)
                            .id(title)
                            .aria_label(title)
                            .disabled(self.locked()),
                    ),
                )
                .child(
                    action(
                        ("coverage-file", which as usize),
                        Glyph::FolderOpen,
                        "Vybrať…",
                    )
                    .outline()
                    .disabled(self.locked())
                    .on_click(cx.listener(move |a, _, w, cx| a.coverage_dialog(which, w, cx))),
                ),
        )
    }

    pub(super) fn coverage_header(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let mut modes = row().gap_2().flex_wrap();
        for (i, (mode, name, glyph)) in [
            (Mode::Coverage, "Trasa a štvorce", Glyph::Route),
            (Mode::Area, "Územie", Glyph::Grid2x2),
            (Mode::Points, "Stanovištia", Glyph::MapPin),
        ]
        .into_iter()
        .enumerate()
        {
            let b = action(("coverage-mode", i), glyph, name)
                .disabled(self.locked())
                .on_click(cx.listener(move |a, _, _, cx| {
                    a.task = mode;
                    a.coverage.last = mode;
                    a.selection.clear();
                    a.change(cx);
                }));
            modes = modes.child(if self.task == mode {
                b.primary()
            } else {
                b.outline()
            });
        }
        let mut tech = row().gap_2().flex_wrap().child(note("Technológia", p));
        for kind in [
            Technology::Gsm,
            Technology::Lte,
            Technology::Nsa,
            Technology::Sa,
        ] {
            let b = Button::new(("technology", kind as usize))
                .label(kind.label())
                .small()
                .disabled(self.locked())
                .on_click(cx.listener(move |a, _, w, cx| {
                    a.coverage.manual_tech = true;
                    if a.coverage.technology != kind {
                        a.coverage.clear_span();
                        a.coverage.technology = kind;
                        a.columns[3] = Columns::default();
                        a.rebuild(false, w, cx);
                        a.change(cx);
                    }
                }));
            tech = tech.child(if self.coverage.technology == kind {
                b.primary()
            } else {
                b.outline()
            });
        }
        col().gap_3().child(modes).child(tech)
    }

    pub(super) fn coverage_thresholds(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let f = &self.coverage;
        let tech = f.technology;
        let power = self.editor(
            &f.power[tech as usize],
            if tech == Technology::Gsm {
                "Prah GSM"
            } else {
                "Hranica RSRP"
            },
            "dBm",
            p,
        );
        if tech == Technology::Gsm || !f.use_sinr {
            power
        } else {
            pair(
                power,
                self.editor(&f.quality[tech as usize], "Hranica SINR", "dB", p),
            )
        }
    }

    fn corrections(&self, p: Palette) -> Div {
        pair(
            self.editor(&self.coverage.antenna, "Anténa", "dB", p),
            self.editor(&self.coverage.building, "Budova", "dB", p),
        )
    }

    pub(super) fn coverage_sidebar(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let f = &self.coverage;
        let mut v = col().gap_3().child(
            row()
                .gap_2()
                .child(icon(Glyph::SlidersHorizontal, 18., p.accent))
                .child(label(format!("Nastavenia · {}", f.technology.label())).text_size(px(16.))),
        );
        if self.task == Mode::Points {
            v = v
                .child(self.editor(&f.radius, "Polomer stanovišťa", "m", p))
                .child(note(
                    "Stred je priemer GPS v každom súbore. Hranica polomeru sa započítava.",
                    p,
                ));
        } else {
            v = v
                .child(self.editor(&f.code, "Kód obce · voliteľné", "", p))
                .child(note(
                    "Prázdne pole zahrnie všetky navštívené zóny. Výstup pre QGIS je v S-JTSK.",
                    p,
                ));
        }
        v.child(self.coverage_thresholds(cx))
            .child(self.corrections(p))
            .child(note(
                "Vonku sa k prahu výkonu pripočíta anténa. Vnútri navyše budova.",
                p,
            ))
    }
}
impl Desktop {
    fn gsm_validation(&self, cx: &Cx) -> Div {
        self.toggle(
            "Skontrolovať oba výkony GSM",
            "Pri zapnutí musí riadok obsahovať platný TotalPower aj SCHPower.",
            self.coverage.both_gsm,
            cx,
            |a, b| a.coverage.both_gsm = b,
        )
    }

    pub(super) fn coverage_options(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let f = &self.coverage;
        let tech = f.technology;
        let mut v = col().gap_2();
        if self.task == Mode::Area {
            v = v.child(self.coverage_file(File::Grid, cx));
        }
        if tech == Technology::Gsm {
            v = v.child(self.gsm_validation(cx));
        } else {
            v = v.child(self.toggle(
                "Zohľadniť SINR",
                "Pri vypnutí rozhoduje len RSRP. Pri zapnutí sa riadky bez SINR vyradia.",
                f.use_sinr,
                cx,
                |a, b| a.coverage.use_sinr = b,
            ));
        }
        if self.task == Mode::Points {
            v = v.child(self.toggle(
                "Uprednostniť vyhovujúcu bunku",
                "Štandardne sa na stanovišti vyberie najsilnejší priemer. Prahy rozhodnú, či vyhovel.",
                f.point_prefer,
                cx,
                |a, b| a.coverage.point_prefer = b,
            ));
        }
        if self.task == Mode::Coverage {
            v = v.child(self.corrections(p));
            if self.zone == 0 && self.sources.len() > 1 {
                v = v.child(self.toggle(
                    "Časti jednej jazdy",
                    "Zapni pre rozdelený záznam. Časti sa spoja v poradí zoznamu. Pri viacerých prístrojoch alebo opačných prejazdoch nechaj vypnuté pre zarovnanie podľa GPS.",
                    f.contiguous,
                    cx,
                    |a, b| a.coverage.contiguous = b,
                ));
            }
            if self.zone == 0 && self.selected_range(cx) != [None; 2] {
                let [a, b] = f
                    .span
                    .map(|v| v.map(|n| n.to_string()).unwrap_or("…".into()));
                v = v.child(
                    row()
                        .gap_2()
                        .child(tag(format!("Vybrané úseky {a} – {b}"), true, p))
                        .child(
                            Button::new("clear-span")
                                .small()
                                .outline()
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
        if tech == Technology::Nsa {
            let rule = match self.task {
                Mode::Area => {
                    "V tej istej zóne musí rovnakej sieti vyhovieť aj LTE s príznakom NR. Čas nerozhoduje."
                }
                Mode::Points => {
                    "Ku každému hlavnému 5G súboru pridaj jeden LTE súbor v tom istom poradí. Stačí jedno NR áno v polomere."
                }
                _ => {
                    "Hľadá sa rovnaký operátor s príznakom NR v časovej tolerancii pred meraním alebo po ňom."
                }
            };
            v = v.child(label("Overenie NSA cez LTE")).child(note(rule, p));
        }
        if tech == Technology::Nsa
            || self.task == Mode::Area && self.reporting() && tech == Technology::Sa
        {
            v = v.child(self.file_list(List::Lte, cx));
            if f.lte.is_empty() && tech == Technology::Nsa {
                v = v.child(
                    note("Bez LTE bude všetko NSA nepokryté. Nameraný signál 5G zostane vo výsledkoch.", p)
                        .text_color(p.error),
                );
            }
            if self.task == Mode::Coverage {
                v = v.child(self.editor(&self.form.tolerance, "Tolerancia času", "ms", p));
            } else {
                if self.task == Mode::Area {
                    let i = Technology::Lte as usize;
                    v = v.child(pair(
                        self.editor(&f.power[i], "Prah LTE", "dBm", p),
                        if f.lte_quality {
                            self.editor(&f.quality[i], "SINR LTE", "dB", p)
                        } else {
                            div()
                        },
                    ));
                } else if !f.lte.is_empty() {
                    let mut pairs = panel(p).gap_2().p_3().child(label("Dvojice 5G a LTE"));
                    for (i, s) in self.sources.iter().enumerate() {
                        let lte = f
                            .lte
                            .get(i)
                            .map(|p| filename(p))
                            .unwrap_or_else(|| "Chýba LTE".into());
                        pairs = pairs.child(
                            row()
                                .gap_2()
                                .child(tag((i + 1).to_string(), false, p))
                                .child(
                                    note(filename(&s.path), p)
                                        .flex_1()
                                        .truncate()
                                        .text_ellipsis_middle(),
                                )
                                .child(note(lte, p).flex_1().truncate().text_ellipsis_middle())
                                .child(
                                    tool(
                                        ("lte-up", i),
                                        Glyph::ChevronLeft,
                                        "Presunúť LTE o riadok vyššie",
                                    )
                                    .small()
                                    .disabled(self.locked() || i == 0 || i >= f.lte.len())
                                    .on_click(cx.listener(
                                        move |a, _, _, cx| {
                                            if i > 0 && i < a.coverage.lte.len() {
                                                a.coverage.lte.swap(i, i - 1);
                                                a.change(cx);
                                            }
                                        },
                                    )),
                                ),
                        );
                    }
                    v = v.child(pairs);
                }
                v = v.child(self.toggle(
                    "Vyžadovať SINR v LTE",
                    "Neúplné riadky LTE sa pri zapnutí vyradia.",
                    f.lte_quality,
                    cx,
                    |a, b| a.coverage.lte_quality = b,
                ));
            }
        }
        if self.task != Mode::Coverage && tech != Technology::Gsm {
            let idx = self.point_index();
            v = v.child(rule(p)).child(self.toggle(
                "Vyplniť šablónu Excelu",
                "Vytvorí sa samostatná kópia XLSX. Oba výstupy CSV zostanú k dispozícii.",
                f.report[idx],
                cx,
                move |a, b| a.coverage.report[idx] = b,
            ));
            if self.reporting() {
                if self.task == Mode::Area {
                    v = v.child(self.editor(&f.place, "Meraná obec", "", p));
                    if tech != Technology::Lte {
                        v = v.child(self.toggle(
                            "Protokol DB",
                            "Podiel nepokrytých zón a obyvateľov po oboch korekciách.",
                            f.db,
                            cx,
                            |a, b| a.coverage.db = b,
                        ));
                    } else {
                        v = v.child(note(
                            "Časť 5G NR v tomto protokole vychádza z príznaku NR pri vyhovujúcom LTE.",
                            p,
                        ));
                    }
                    v = v.child(self.file_list(List::Gsm, cx)).child(self.editor(
                        &f.power[Technology::Gsm as usize],
                        "Prah GSM",
                        "dBm",
                        p,
                    ));
                    v = v.child(self.toggle(
                        "Použiť SCHPower pre GSM",
                        "Štandardne sa uprednostní TotalPower. Zapni pre hodnotenie podľa SCHPower.",
                        f.gsm_sch,
                        cx,
                        |a, b| a.coverage.gsm_sch = b,
                    )).child(self.gsm_validation(cx));
                }
                v = v
                    .child(self.coverage_file(File::Template, cx))
                    .child(self.coverage_file(File::Workbook, cx));
            }
        }
        if matches!(tech, Technology::Lte | Technology::Nsa)
            || self.task == Mode::Area && self.reporting()
        {
            v = v.child(self.editor(&f.nr_column, "Stĺpec príznaku NR v LTE · voliteľné", "", p));
        }
        let speed_note = if self.task == Mode::Coverage {
            "Ak pole necháš prázdne, rýchlosť sa pri tomto meraní neobmedzí."
        } else {
            "Pri prázdnom poli platí pre LTE a GSM limit 150 km/h. Merania 5G sú bez obmedzenia."
        };
        v.child(rule(p))
            .child(
                row()
                    .w_full()
                    .gap_3()
                    .child(
                        col().w(px(190.)).flex_shrink_0().child(self.editor(
                            &f.speed,
                            "Najvyššia rýchlosť",
                            "km/h",
                            p,
                        )),
                    )
                    .child(col().flex_1().child(note(speed_note, p))),
            )
            .child(note(
                "Pre každé miesto sa vyhodnotia aspoň siete 231/1, 231/2, 231/3 a 231/6. Chýbajúce meranie sa ráta ako nepokryté.",
                p,
            ))
    }
}

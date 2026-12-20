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
    pub(super) both_gsm: bool,
    contiguous: bool,
    filters: Vec<String>,
    encodings: Vec<Encoding>,
}

pub(super) struct CoverageForm {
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
    pub(super) place: Field,
    pub(super) radius: Field,
    pub(super) speed: Field,
    pub(super) power: [Field; 4],
    pub(super) quality: [Field; 4],
    pub(super) antenna: Field,
    pub(super) building: Field,
    pub(super) point_prefer: bool,
    both_gsm: bool,
    pub(super) gsm_sch: bool,
    pub(super) nr_column: Field,
    pub(super) lte_quality: bool,
    report: [bool; 2],
    template: [Field; 2],
    workbook: [Field; 2],
    pub(super) db: bool,
}

impl CoverageForm {
    pub fn new(w: &mut Window, cx: &mut Cx) -> Self {
        Self {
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
            template: std::array::from_fn(|_| field("", "Vyberte vzor XLSX", w, cx)),
            workbook: std::array::from_fn(|_| field("", "Vedľa výsledku CSV", w, cx)),
            db: false,
        }
    }
    pub fn reuse(&mut self, old: &Self) {
        self.technology = old.technology;
        self.manual_tech = true;
        self.use_sinr = old.use_sinr;
        self.radius = old.radius.clone();
        self.speed = old.speed.clone();
        self.power = old.power.clone();
        self.quality = old.quality.clone();
        self.antenna = old.antenna.clone();
        self.building = old.building.clone();
        self.lte_quality = old.lte_quality;
        self.both_gsm = old.both_gsm;
        self.point_prefer = old.point_prefer;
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
    pub(super) fn selected_range(&self, cx: &App) -> [Option<u64>; 2] {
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
            File::Workbook => {
                &self.coverage.workbook[usize::from(self.output_task() == Mode::Points)]
            }
        }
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
        let base = if which == File::Workbook {
            let dest = self.export_paths(cx).get(2).cloned().unwrap_or_default();
            dialog = dialog.set_file_name(filename(&dest));
            dest
        } else {
            self.sources
                .first()
                .map_or_else(String::new, |s| s.path.clone())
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
                    if which == File::Grid {
                        app.set_grid(path.to_string_lossy().into_owned(), w, cx);
                        return;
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
        c.rsrp_threshold = parse_number(&f.power[tech as usize], "Minimálna sila signálu", cx)?;
        if opt.use_sinr {
            c.sinr_threshold = parse_number(&f.quality[tech as usize], "Minimálna kvalita", cx)?;
        }
        opt.antenna_db = parse_number(&f.antenna, "Korekcia antény", cx)?;
        opt.building_db = parse_number(&f.building, "Útlm budovy", cx)?;
        if !value(&f.speed, cx).is_empty() {
            let speed = parse_number(&f.speed, "Rýchlosť", cx)?;
            ensure!(speed >= 0., "Rýchlosť musí byť nezáporná.");
            opt.max_speed_kmh = Some(speed);
        }
        if self.task == Mode::Area {
            opt.grid_file_path = value(&f.grid, cx);
            ensure!(
                !opt.grid_file_path.is_empty(),
                "Vyberte definičný súbor mriežky UTM."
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
                "Vyberte šablónu protokolu XLSX."
            );
            if self.task == Mode::Area {
                opt.municipality = value(&f.place, cx);
                opt.db = f.db && tech != Technology::Lte;
                opt.gsm.input_file_paths = f.gsm.clone();
                if f.gsm_sch {
                    opt.gsm
                        .column_mapping_names
                        .insert("rsrp".into(), "SCHPower".into());
                }
                ensure!(!f.gsm.is_empty(), "Pre protokol obce pridajte GSM CSV.");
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
                    "Ku každému 5G súboru pridajte jeden LTE súbor."
                );
            }
            if self.task == Mode::Area {
                ensure!(
                    !self.reporting() || !f.lte.is_empty(),
                    "Pre protokol 5G pridajte LTE CSV."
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
            File::Grid => return self.grid_row(cx),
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
        let mut tech = row().gap_2().flex_wrap().child(label("Technológia"));
        for kind in [
            Technology::Gsm,
            Technology::Lte,
            Technology::Nsa,
            Technology::Sa,
        ] {
            let b = Button::new(("technology", kind as usize))
                .label(kind.label())
                .when(self.compact, |b| b.small())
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
        tech.when(!self.coverage.manual_tech, |v| {
            v.child(note("Podľa hlavičky CSV", p))
        })
    }
    pub(super) fn gsm_validation(&self, cx: &Cx) -> Div {
        self.toggle(
            "Skontrolovať oba výkony GSM",
            "Pri zapnutí musí riadok obsahovať platný TotalPower aj SCHPower.",
            self.coverage.both_gsm,
            cx,
            |a, b| a.coverage.both_gsm = b,
        )
    }

    pub(super) fn needs_lte(&self) -> bool {
        self.coverage.technology == Technology::Nsa
            || self.task == Mode::Area
                && self.reporting()
                && self.coverage.technology == Technology::Sa
    }
    pub(super) fn coverage_inputs(&self, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let f = &self.coverage;
        let tech = f.technology;
        let mut v = col().gap_3();
        if self.task == Mode::Area {
            v = v.child(self.coverage_file(File::Grid, cx));
        }
        if self.sources.is_empty() {
            return v;
        }
        v = v.child(self.coverage_header(cx));
        if tech == Technology::Gsm {
            v = v.child(self.gsm_validation(cx));
        } else if !f.use_sinr || !self.columns[3].names(cx).contains_key("sinr") {
            if f.use_sinr {
                v = v.child(notice("Stĺpec kvality SINR sa nenašiel. Vyberte ho v ponuke Stĺpce a kódovanie alebo vypnite kontrolu kvality, ak to metodika povoľuje.", true, p));
            }
            v = v.child(self.quality_toggle(cx));
        }
        if tech == Technology::Sa {
            v = v.child(note(
                "5G SA hodnotí samotné 5G. Ak sa má pokrytie potvrdiť cez LTE, vyberte 5G NSA.",
                p,
            ));
        }
        if self.task == Mode::Points {
            v = v.child(self.point_radius(cx));
        }
        if tech == Technology::Nsa {
            let rule = match self.task {
                Mode::Area => {
                    "V tej istej zóne musí rovnakej sieti vyhovieť aj LTE s príznakom NR. Čas nerozhoduje."
                }
                Mode::Points => {
                    "Ku každému hlavnému 5G súboru pridajte jeden LTE súbor v tom istom poradí. Stačí jedno NR áno v polomere."
                }
                _ => {
                    "Hľadá sa rovnaký operátor s príznakom NR v časovej tolerancii pred meraním alebo po ňom."
                }
            };
            v = v.child(label("Overenie NSA cez LTE")).child(note(rule, p));
        }
        if self.needs_lte() {
            v = v
                .child(section("Podporné merania LTE"))
                .child(self.file_list(List::Lte, cx));
            if f.lte.is_empty() && tech == Technology::Nsa {
                v = v.child(note("Bez LTE bude všetko NSA nepokryté. Nameraný signál 5G zostane vo výsledkoch.", p).text_color(p.error));
            }

            if self.task == Mode::Points && !f.lte.is_empty() {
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
        }

        if matches!(self.task, Mode::Area | Mode::Points) && tech != Technology::Gsm {
            let idx = self.point_index();
            v = v.child(rule(p)).child(self.toggle(
                "Vyplniť šablónu Excelu",
                "Voliteľné. Výsledky CSV sa dajú vypočítať aj bez protokolu.",
                f.report[idx],
                cx,
                move |a, b| a.coverage.report[idx] = b,
            ));
            if self.reporting() {
                let template = div()
                    .id("drop-template")
                    .rounded(px(9.))
                    .drag_over::<ExternalPaths>(move |v, _, _, _| v.bg(p.tinted))
                    .on_drop(cx.listener(|a, paths: &ExternalPaths, w, cx| {
                        if a.locked() {
                            return;
                        }
                        match paths.paths() {
                            [path]
                                if path
                                    .extension()
                                    .is_some_and(|e| e.eq_ignore_ascii_case("xlsx")) =>
                            {
                                a.coverage_field(File::Template).update(cx, |v, cx| {
                                    v.set_value(path.to_string_lossy().into_owned(), w, cx)
                                });
                                a.change(cx);
                            }
                            _ => {
                                a.fail("Do poľa Šablóna presuňte jeden súbor XLSX.");
                                cx.notify();
                            }
                        }
                    }))
                    .child(self.coverage_file(File::Template, cx));
                let mut protocol = panel(p).p_4().gap_3().child(template);
                if self.task == Mode::Area {
                    protocol = protocol
                        .child(self.editor(&f.place, "Meraná obec", "", p))
                        .child(note(
                            "Názov vyplníme do protokolu. Zóny obmedzuje iba kód obce pri mriežke.",
                            p,
                        ))
                        .child(section("Doplnkové merania GSM"))
                        .child(self.file_list(List::Gsm, cx));
                    if tech != Technology::Lte {
                        protocol = protocol.child(self.toggle(
                            "Protokol DB",
                            "Podiel nepokrytých zón a obyvateľov po oboch korekciách.",
                            f.db,
                            cx,
                            |a, b| a.coverage.db = b,
                        ));
                    } else {
                        protocol = protocol.child(note(
                            "Časť 5G NR vychádza z príznaku NR pri vyhovujúcom LTE.",
                            p,
                        ));
                    }
                }
                v = v.child(protocol);
            }
        }
        v
    }

    pub(super) fn drive_mode(&self, cx: &Cx) -> Div {
        self.toggle(
            "Časti jednej jazdy",
            "Zapnite, ak ste jednu jazdu rozdelili do viacerých súborov. Spojíme ich v poradí zoznamu. Pri samostatných prejazdoch ponechajte vypnuté pre zarovnanie podľa polohy.",
            self.coverage.contiguous,
            cx,
            |a, b| a.coverage.contiguous = b,
        )
    }
}

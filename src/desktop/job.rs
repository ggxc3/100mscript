use super::*;

pub(super) fn parse_number(field: &Field, title: &str, cx: &App) -> Result<f64> {
    let v = value(field, cx)
        .replace(',', ".")
        .replace('−', "-")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite());
    v.with_context(|| format!("V poli „{title}“ zadajte číslo. Môžete použiť čiarku alebo bodku."))
}
pub(super) fn operators(text: &str) -> Result<Vec<CustomOperator>> {
    let mut list = vec![];
    for s in text.split_whitespace() {
        let parts: Vec<_> = s.split(':').collect();
        ensure!(
            (2..=3).contains(&parts.len()) && !parts[0].is_empty() && !parts[1].is_empty(),
            "Pre operátora {s} použite formát MCC:MNC alebo MCC:MNC:PCI."
        );
        list.push(CustomOperator {
            mcc: parts[0].into(),
            mnc: parts[1].into(),
            pci: parts.get(2).copied().unwrap_or("").into(),
        });
    }
    ensure!(
        !list.is_empty(),
        "Zadajte aspoň jedného operátora, napríklad 231:1."
    );
    Ok(list)
}
impl Interval {
    // GPUI's programmatic set_value (calendar) does not emit the same
    // change event as typing. Only use the exact values the user approved.
    pub(super) fn applied(&self, cx: &App) -> Option<&TimeWindow> {
        let confirmed = self.confirmed.as_ref()?;
        (self.draft(cx).ok().as_ref() == Some(confirmed)).then_some(confirmed)
    }

    pub(super) fn draft(&self, cx: &App) -> Result<TimeWindow> {
        let [a, b, c, d] = self.fields.each_ref().map(|f| value(f, cx));
        ensure!(
            [&a, &b, &c, &d].iter().all(|v| !v.is_empty()),
            "Doplňte začiatok aj koniec intervalu."
        );
        let window = TimeWindow {
            start: format!("{a} {b}"),
            end: format!("{c} {d}"),
        };
        window.validate()?;
        Ok(window)
    }
}
impl Desktop {
    pub(super) fn add_interval(&mut self, window: &mut Window, cx: &mut Cx) {
        self.pause_intervals = false;
        let initial = self
            .timings
            .last()
            .map(|t| value(&t.fields[2], cx))
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.sources
                    .iter()
                    .find_map(|s| s.schema.as_ref()?.sample_date.clone())
            })
            .unwrap_or_default();
        let fields = [
            field(&initial, "DD.MM.RRRR", window, cx),
            field("", "hh:mm:ss", window, cx),
            field(&initial, "DD.MM.RRRR", window, cx),
            field("", "hh:mm:ss", window, cx),
        ];
        self.timings.push(Interval {
            fields,
            confirmed: None,
        });
        self.change(cx);
    }
    pub(super) fn config(&self, cx: &App) -> Result<Config> {
        ensure!(!self.sources.is_empty(), "Pridajte meranie CSV alebo SQC.");
        ensure!(!self.loading, "Načítavam merania…");
        let mut c = Config {
            mode: Some(self.task),
            sqc_technology: self.zone_stream(),
            frequency_mode_enabled: self.frequency(),
            file_path: self.sources[0].path.clone(),
            input_file_paths: self.sources.iter().map(|s| s.path.clone()).collect(),
            zone_mode: self.mode().into(),
            zone_size_m: if matches!(self.task, Mode::Area | Mode::Points) {
                100.
            } else {
                parse_number(&self.form.size, "Veľkosť", cx)?
            },
            ..Default::default()
        };
        ensure!(c.zone_size_m > 0., "Veľkosť musí byť kladné číslo.");
        let columns = self.columns.each_ref().map(|m| m.names(cx));
        if self.frequency() {
            c.frequency_column_mappings = HashMap::from([
                ("lte".to_string(), columns[1].clone()),
                ("5g".to_string(), columns[2].clone()),
            ]);
            let bandwidth = |i: usize, title| {
                let f = &self.form.bandwidth[i];
                if value(f, cx).is_empty() {
                    Ok(0.)
                } else {
                    parse_number(f, title, cx)
                }
            };
            c.frequency_lte_bv_mhz = bandwidth(0, "BW pre LTE")?;
            c.frequency_5g_bv_mhz = bandwidth(1, "BW pre 5G")?;
            ensure!(
                c.frequency_lte_bv_mhz >= 0. && c.frequency_5g_bv_mhz >= 0.,
                "BW musí byť nezáporné číslo."
            );
        } else if self.task.is_coverage() {
            self.configure_coverage(&mut c, cx)?;
        } else {
            c.column_mapping_names = columns[0].clone();
            c.rsrp_threshold = parse_number(&self.form.rsrp, "RSRP", cx)?;
            c.sinr_threshold = parse_number(&self.form.sinr, "SINR", cx)?;
            c.include_empty_zones = self.empty;
            c.add_custom_operators = self.empty && self.custom;
            if c.add_custom_operators {
                c.custom_operators = operators(&value(&self.form.operators, cx))?;
            }
            c.keep_original_rows = self.originals;
            if self.mobile {
                ensure!(
                    !self.nsa.is_empty() || self.embedded_lte(),
                    "Pridajte aspoň jeden súbor NSA LTE."
                );
                c.mobile_mode_enabled = true;
                c.mobile_nsa_lte_file_paths = self.lte_inputs();
                c.mobile_time_tolerance_ms = value(&self.form.tolerance, cx)
                    .parse::<i64>()
                    .ok()
                    .filter(|v| *v >= 0)
                    .context("Tolerancia musí byť celé nezáporné číslo v ms.")?;
            }
        }
        for (i, s) in self.sources.iter().enumerate() {
            let encoding = s.charset(cx);
            if encoding != Encoding::Auto {
                c.encoding_overrides.insert(s.path.clone(), encoding);
            }
            let schema = s
                .schema
                .as_ref()
                .with_context(|| format!("Skontrolujte vstupný súbor č. {}.", i + 1))?;
            if self.frequency() && !s.sqc.is_empty() {
                for (schema, input) in s.sqc_frequencies() {
                    let kind = if input.technology == "lte" { 1 } else { 2 };
                    engine::validate_mapping(schema, &columns[kind], Some(&input))
                        .with_context(|| filename(&s.path))?;
                    c.frequency_inputs.push(input);
                }
                continue;
            }
            let mut input = None;
            let col = if self.frequency() {
                let f = s.input(cx);
                ensure!(
                    !f.technology.is_empty(),
                    "Vyberte LTE alebo 5G pri súbore č. {}.",
                    i + 1
                );
                ensure!(
                    !f.frequency_column.is_empty(),
                    "Vyberte frekvenciu v Hz pri súbore č. {}.",
                    i + 1
                );
                let kind = if f.technology == "lte" { 1 } else { 2 };
                c.frequency_inputs.push(f);
                input = c.frequency_inputs.last();
                kind
            } else {
                0
            };
            let result = if self.task.is_coverage() {
                engine::validate_coverage_mapping(schema, &c)
            } else {
                engine::validate_mapping(schema, &columns[col], input)
            };
            if let Err(e) = result {
                bail!("{} · {e}", filename(&s.path));
            }
        }
        if !self.pause_intervals {
            for (i, t) in self.timings.iter().enumerate() {
                c.time_windows.push(
                    t.applied(cx)
                        .cloned()
                        .with_context(|| format!("Potvrďte časový interval č. {}.", i + 1))?,
                );
            }
        }
        c.filter_paths = Some(self.filter_paths());
        Ok(c)
    }
    pub(super) fn available_filters(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        self.auto_filters
            .iter()
            .chain(&self.current_filters().manual)
            .filter(|s| seen.insert(*s))
            .cloned()
            .collect()
    }

    pub(super) fn filter_paths(&self) -> Vec<String> {
        let f = self.current_filters();
        let mut paths = self.available_filters();
        paths.retain(|p| {
            (!f.disable_auto && self.auto_filters.contains(p))
                || (!f.manual_off && f.manual.contains(p))
        });
        // A newly enabled file is tested and applied in the same position.
        for (path, enabled) in &f.overrides {
            paths.retain(|p| p != path);
            if *enabled && (self.auto_filters.contains(path) || f.manual.contains(path)) {
                paths.push(path.clone());
            }
        }
        paths
    }
    pub(super) fn override_rule(&mut self, path: String, enabled: bool, cx: &mut Cx) {
        let f = &mut self.active.filters[self.active.task as usize];
        f.overrides.retain(|(p, _)| *p != path);
        f.overrides.push((path, enabled));
        self.repair = None;
        self.change(cx);
    }
    pub(super) fn checked_now(&self, cx: &App) -> Option<&Checked> {
        let checked = self.checked.as_ref()?;
        self.config(cx)
            .ok()
            .filter(|cfg| checked.config.same_review(cfg))?;
        Some(checked)
    }
    pub(super) fn current_result(&self, cx: &App) -> bool {
        let (Some(done), Some(checked)) = (&self.result, &self.checked) else {
            return false;
        };
        checked.version == done.version
            && self
                .config(cx)
                .is_ok_and(|cfg| done.config().same_calculation(&cfg))
    }

    fn ready(&mut self, w: &mut Window, cx: &mut Cx) -> Option<Config> {
        if let Some(hint) = self.file_hint(cx) {
            self.navigate(Page::Files, cx);
            self.fail(hint);
            cx.notify();
            return None;
        }
        match self.config(cx) {
            Ok(c) => Some(c),
            Err(e) => {
                if !self.focus_invalid(w, cx) {
                    let target = if !self.pause_intervals
                        && self.timings.iter().any(|t| t.applied(cx).is_none())
                    {
                        Page::Time
                    } else {
                        Page::Mapping
                    };
                    self.navigate(target, cx);
                }
                self.fail(e);
                cx.notify();
                None
            }
        }
    }

    /// The shortcut advances one step too. It must never accept exclusions
    /// on the user's behalf or implicitly publish files.
    pub(super) fn start(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        match self.page {
            Page::Welcome => self.flash("Najprv vyberte úlohu.", cx),
            Page::Settings => {
                let Some(cfg) = self.ready(w, cx) else { return };
                if self
                    .checked_now(cx)
                    .is_some_and(|v| v.accepted && v.report.blocked.is_none())
                {
                    self.process(cfg, cx);
                } else {
                    self.inspect(cfg, true, cx);
                }
            }
            Page::Review if self.checked_now(cx).is_some() => {
                if self
                    .checked
                    .as_ref()
                    .is_some_and(|v| v.report.needs_confirmation() && !v.accepted)
                {
                    self.flash(
                        "Opravte upozornenia alebo potvrďte pokračovanie tlačidlom dole.",
                        cx,
                    );
                } else {
                    self.accept_check(cx);
                }
            }
            Page::Output
            | Page::Pdf
            | Page::Results
            | Page::Reset
            | Page::Help
            | Page::Log
            | Page::About
            | Page::Map => {}
            _ => self.check(w, cx),
        }
    }

    pub(super) fn check(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.locked() || self.loading || self.grid_loading {
            return;
        }
        if let Some(cfg) = self.ready(w, cx) {
            self.inspect(cfg, false, cx);
        }
    }

    pub(super) fn accept_check(&mut self, cx: &mut Cx) {
        if self.locked() || self.checked_now(cx).is_none() {
            return;
        }
        if let Some(v) = &mut self.checked
            && v.report.blocked.is_none()
        {
            v.accepted = true;
            self.error = None;
            self.navigate(Page::Settings, cx);
        }
    }

    fn inspect(&mut self, cfg: Config, run_if_clean: bool, cx: &mut Cx) {
        self.checked = None;
        self.rule_preview = None;
        self.navigate(Page::Review, cx);
        let selected = self.filter_paths();
        let inactive = self
            .available_filters()
            .into_iter()
            .filter(|p| !selected.contains(p))
            .collect::<Vec<_>>();
        let query = cfg.clone();
        self.work(
            Operation::Check,
            "Kontrola vstupov",
            move |progress, stop| engine::inspect(&query, &inactive, progress, stop),
            move |app, (report, version), _, cx| {
                let resume =
                    run_if_clean && report.blocked.is_none() && !report.needs_confirmation();
                app.log(format!(
                    "Kontrola · {} riadkov · {} priradení · {} bez siete",
                    report.read, report.assignments, report.unassigned
                ));
                app.checked = Some(Checked {
                    config: cfg.clone(),
                    version,
                    report,
                    accepted: resume,
                });
                if resume {
                    app.process(cfg, cx);
                }
            },
            cx,
        )
    }

    pub(super) fn save(&mut self, replace: bool, cx: &mut Cx) {
        if self.locked() || self.page != Page::Output {
            return;
        }
        let Some(done) = &self.result else { return };
        let draft = done.draft.clone();
        let cfg = self.export_config(done, cx);
        let protected = self.protected_inputs(cx);
        let approved = std::mem::take(&mut self.collisions);
        let dest = draft.destinations(&cfg);
        let protocol = draft.protocol_only();
        let scope = cfg.coverage_export;
        self.work(
            Operation::Save,
            if protocol {
                "Ukladanie protokolu"
            } else {
                "Ukladanie výsledkov"
            },
            move |progress, stop| {
                let found = draft.existing_outputs(&cfg, &protected)?;
                if !found.is_empty() && (!replace || found != approved) {
                    return Ok(Some(found));
                }
                progress(engine::Activity::Phase(
                    if protocol {
                        "Ukladám kópiu XLSX"
                    } else {
                        "Ukladám kópie"
                    },
                    35,
                ));
                draft.save(&cfg, &found, &protected, stop)?;
                Ok(None)
            },
            move |app, collision, _, cx| {
                if let Some(paths) = collision {
                    app.collisions = paths;
                    return;
                }
                for p in &dest {
                    app.log(format!("Uložené · {p}"));
                }
                if let Some(done) = &mut app.result {
                    if protocol {
                        done.summary.workbook_file.clone_from(&dest[0]);
                    } else if done.task() == Mode::Frequencies {
                        done.summary.frequency_5g_file.clone_from(&dest[0]);
                        done.summary.frequency_lte_file.clone_from(&dest[1]);
                    } else {
                        if done.task().is_coverage() {
                            (done.summary.exported_rows, done.summary.generated_rows) =
                                done.summary.coverage_csv_counts(scope);
                        }
                        done.summary.zones_file.clone_from(&dest[0]);
                        done.summary.stats_file.clone_from(&dest[1]);
                    }
                    done.saved = dest;
                    app.result_details = true;
                }
                app.navigate(Page::Results, cx);
                app.flash(
                    if protocol {
                        "Protokol je uložený."
                    } else {
                        "Výsledky sú uložené."
                    },
                    cx,
                );
            },
            cx,
        )
    }

    pub(super) fn work<T: Send + 'static>(
        &mut self,
        operation: Operation,
        phase: &'static str,
        run: impl FnOnce(&engine::ActivityListener, &engine::Cancellation) -> Result<T> + Send + 'static,
        finish: impl FnOnce(&mut Desktop, T, Job, &mut Cx) + 'static,
        cx: &mut Cx,
    ) {
        let start = Instant::now();
        let stop = engine::Cancellation::default();
        self.job = Some(Job {
            operation,
            file: None,
            phase,
            stop: stop.clone(),
            start,
            percent: 0,
            steps: vec![],
        });
        self.error = None;
        self.message = None;
        let (sender, receiver) = mpsc::channel();
        let work = cx.background_spawn(async move {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run(
                    &|event| {
                        let _ = sender.send((event, start.elapsed()));
                    },
                    &stop,
                )
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Neočakávaná chyba počas spracovania.")))
        });
        cx.spawn(async move |this, cx| {
            loop {
                let mut finished = false;
                let mut updates = vec![];
                loop {
                    match receiver.try_recv() {
                        Ok(event) => updates.push(event),
                        Err(mpsc::TryRecvError::Disconnected) => {
                            finished = true;
                            break;
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                    }
                }
                if !updates.is_empty()
                    && this
                        .update(cx, |app, cx| {
                            for (event, start) in updates {
                                if let Some(job) = app.job.as_mut() {
                                    let (phase, p) = match event {
                                        engine::Activity::File(file) => {
                                            job.file = file;
                                            continue;
                                        }
                                        engine::Activity::Phase(phase, p) => (phase, p),
                                    };
                                    job.percent = p;
                                    job.phase = phase;
                                    if job.steps.last().is_none_or(|step| step.label != phase) {
                                        job.steps.push(Step {
                                            label: phase,
                                            start,
                                        });
                                        app.log(format!(
                                            "{phase}  ·  +{:.3} s",
                                            start.as_secs_f64()
                                        ));
                                    }
                                }
                            }
                            cx.notify();
                        })
                        .is_err()
                {
                    return;
                }
                if finished {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(55))
                    .await;
            }
            let result = work.await;
            let _ = this.update(cx, |app, cx| {
                let Some(job) = app.job.take() else { return };
                if job.stop.is_cancelled() {
                    let message = "Operácia bola zrušená. Výstupné súbory ostali nezmenené.";
                    app.log(message);
                    app.flash(message, cx);
                    if operation == Operation::Calculate {
                        app.navigate(Page::Settings, cx);
                    }
                    if operation == Operation::Check {
                        app.navigate(Page::Files, cx);
                    }
                } else {
                    match result {
                        Ok(value) => finish(app, value, job, cx),
                        Err(e) => {
                            if operation == Operation::Calculate {
                                app.checked = None;
                                app.navigate(Page::Settings, cx);
                            }
                            let part = e.downcast_ref::<engine::CoverageInput>().copied();
                            if app.reporting() && part.is_some() && operation != Operation::Save {
                                app.navigate(Page::Files, cx);
                                app.expanded_input = None;
                            }
                            app.fail(e);
                            app.error_part = part;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn process(&mut self, cfg: Config, cx: &mut Cx) {
        self.coverage.cut_start = None;
        let route = self.route_inputs(cx);
        self.navigate(Page::Results, cx);
        let Some(checked) = self.checked.as_ref() else {
            return;
        };
        let verified = checked.version.clone();
        let warnings = checked.report.needs_confirmation();
        let intervals = cfg.time_windows.len();
        let task = cfg.task();
        let segmented = cfg.zone_mode == "segments" && !matches!(task, Mode::Area | Mode::Points);
        let zone_size = if task == Mode::Points {
            cfg.coverage.radius_m * 2.
        } else {
            cfg.zone_size_m
        };
        let used_filters = cfg
            .filter_paths
            .as_ref()
            .is_some_and(|paths| !paths.is_empty());
        let geometry = [
            "Úseky po trase",
            "Štvorce so stredom",
            "Štvorce s prvým bodom",
        ][self.zone];
        let options = if cfg.frequency_mode_enabled {
            format!(
                "BW LTE ±{} MHz  ·  BW 5G ±{} MHz",
                cfg.frequency_lte_bv_mhz, cfg.frequency_5g_bv_mhz
            )
        } else {
            let mobile = if cfg.mobile_mode_enabled {
                "  ·  NSA LTE"
            } else {
                ""
            };
            format!(
                "Prahy {} dBm a {} dB{mobile}",
                cfg.rsrp_threshold, cfg.sinr_threshold
            )
        };
        let settings = if task.is_coverage() {
            let opt = &cfg.coverage;
            let location = match task {
                Mode::Area => "Mriežka UTM 34N · 100 m".into(),
                Mode::Points => format!("Polomer {} m", decimal(opt.radius_m)),
                _ if opt.contiguous_files => {
                    format!("{geometry} · {} m · jedna jazda", cfg.zone_size_m)
                }
                _ => format!("{geometry} · {} m", cfg.zone_size_m),
            };
            let sinr = if opt.use_sinr && opt.technology != Technology::Gsm {
                format!(" · SINR {} dB", decimal(cfg.sinr_threshold))
            } else {
                String::new()
            };
            format!(
                "{} · {location} · {} dBm{sinr} · korekcie {} a {} dB",
                opt.technology.label(),
                decimal(cfg.rsrp_threshold),
                decimal(opt.antenna_db),
                decimal(opt.building_db)
            )
        } else {
            format!("{geometry}  ·  {} m  ·  {options}", cfg.zone_size_m)
        };
        self.log(format!(
            "Spúšťam {} · {} hlavných meraní · {} filtrov · {} intervalov",
            if self.frequency() {
                "frekvencie"
            } else if task.is_coverage() {
                "pokrytie"
            } else {
                "zóny"
            },
            self.sources.len(),
            cfg.filter_paths.as_ref().map_or(0, Vec::len),
            intervals
        ));
        self.log(&settings);
        for file in &cfg.input_file_paths {
            self.log(format!("Vstup · {file}"))
        }
        if task.is_coverage() {
            let opt = &cfg.coverage;
            if task == Mode::Area {
                self.log(format!("Mriežka · {}", opt.grid_file_path));
            }
            for (tech, extra) in [("LTE", &opt.lte), ("GSM", &opt.gsm)] {
                for file in &extra.input_file_paths {
                    self.log(format!("Doplnkové {tech} · {file}"));
                }
            }
            if !opt.template_path.is_empty() {
                self.log(format!("Šablóna · {}", opt.template_path));
            }
        }
        let protocol = self.reporting();
        let map_inputs = self.map_inputs(cx);
        let snapshot = map_inputs.clone();
        self.work(
            Operation::Calculate,
            if protocol {
                "Príprava protokolu"
            } else {
                "Výpočet"
            },
            move |progress, stop| {
                verified.verify(&cfg)?;
                let version = snapshot.version();
                let (summary, mut layers, draft) = if protocol {
                    engine::calculate_protocol_with_map(&cfg, progress, stop)?
                } else {
                    engine::calculate_with_map(&cfg, progress, stop)?
                };
                let version = version.filter(|s| Some(s) == snapshot.version().as_ref());
                if task.is_coverage() {
                    let primary = cfg.coverage.technology.label();
                    layers.sort_by_key(|layer| layer.technology != Some(primary));
                }
                let csv =
                    csv_options::Selection::new(draft.csv_headers()?, &summary.signal_columns);
                verified.verify(&cfg)?;
                Ok((summary, layers, draft, version, verified, csv))
            },
            move |app, (summary, layers, draft, map_version, version, csv), job, cx| {
                let seconds = job
                    .steps
                    .last()
                    .filter(|s| s.label == "Dokončené")
                    .map_or_else(|| job.start.elapsed(), |s| s.start)
                    .as_secs_f64();
                app.indoor = false;
                app.result_details = false;
                app.log_summary(&summary, seconds);
                app.result = Some(Finished {
                    snapshot: None,
                    pdf: None,
                    csv,
                    version,
                    draft: Arc::new(draft),
                    saved: vec![],
                    warnings,
                    route,
                    map: map::Plot::new(layers, task, segmented, zone_size, used_filters),
                    map_inputs,
                    map_version,
                    settings,
                    summary,
                    steps: job.steps,
                    seconds,
                });
                app.navigate(Page::Results, cx);
            },
            cx,
        )
    }

    fn log_summary(&mut self, summary: &Summary, seconds: f64) {
        if self.reporting() {
            self.log(format!("Protokol XLSX pripravený za {seconds:.2} s"));
        } else {
            self.log(format!(
                "Hotovo za {seconds:.2} s · zóny alebo úseky {} · riadky {} · z toho doplnené {}",
                summary.exported_zones, summary.exported_rows, summary.generated_rows
            ));
        }
        let Some(d) = &summary.diagnostics else {
            return;
        };
        self.log(format!(
            "Vstupy · {} riadkov · {} neplatných · mimo mriežky {} · mimo obce {} · mimo polomeru {}",
            d.read, d.invalid, d.outside_grid, d.outside_municipality, d.outside_radius
        ));
        if d.missing_anchor > 0 {
            self.log(format!(
                "Merania 5G NSA bez potvrdenia LTE vonku · {}",
                d.missing_anchor
            ));
        }
        for (reason, count) in &d.invalid_by_reason {
            self.log(format!("Vyradené · {reason} · {count}"));
        }
        if let Some([a, b]) = d.longest_empty_range {
            self.log(format!(
                "Úseky bez merania · {} · najdlhšia medzera od {a} po {b}",
                d.empty_segments
            ));
        }
        for message in d.warnings.iter().chain(&d.examples) {
            self.log(message);
        }
    }
}

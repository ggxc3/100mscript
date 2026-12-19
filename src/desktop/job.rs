use super::*;

pub(super) fn parse_number(field: &Field, title: &str, cx: &App) -> Result<f64> {
    let v = value(field, cx)
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite());
    v.with_context(|| format!("Skontroluj hodnotu „{title}“."))
}
fn operators(text: &str) -> Result<Vec<CustomOperator>> {
    let mut list = vec![];
    for s in text.split_whitespace() {
        let parts: Vec<_> = s.split(':').collect();
        ensure!(
            (2..=3).contains(&parts.len()) && !parts[0].is_empty() && !parts[1].is_empty(),
            "Pre operátora {s} použi formát MCC:MNC alebo MCC:MNC:PCI."
        );
        list.push(CustomOperator {
            mcc: parts[0].into(),
            mnc: parts[1].into(),
            pci: parts.get(2).copied().unwrap_or("").into(),
        });
    }
    ensure!(!list.is_empty(), "Doplň vlastných operátorov.");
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
            "Doplň začiatok aj koniec intervalu."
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
        ensure!(!self.sources.is_empty(), "Pridaj aspoň jeden CSV súbor.");
        ensure!(!self.loading, "Načítavam hlavičky CSV…");
        let mut c = Config {
            mode: Some(self.task),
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
        let [a, b] = self.paths(cx);
        ensure!(a != b, "Vyber dve rôzne výstupné cesty.");
        for dest in [&a, &b] {
            ensure!(
                Path::new(dest)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("csv")),
                "Pre oba výstupy vyber súbory .csv."
            );
        }
        let columns = self.columns.each_ref().map(|m| m.names(cx));
        if self.frequency() {
            c.frequency_column_mappings = HashMap::from([
                ("lte".to_string(), columns[1].clone()),
                ("5g".to_string(), columns[2].clone()),
            ]);
            c.frequency_5g_output_path = a;
            c.frequency_lte_output_path = b;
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
            c.output_zones_file_path = a;
            c.output_stats_file_path = b;
        } else {
            c.column_mapping_names = columns[0].clone();
            c.rsrp_threshold = parse_number(&self.form.rsrp, "RSRP", cx)?;
            c.sinr_threshold = parse_number(&self.form.sinr, "SINR", cx)?;
            c.output_zones_file_path = a;
            c.output_stats_file_path = b;
            c.include_empty_zones = self.empty;
            c.add_custom_operators = self.empty && self.custom;
            if c.add_custom_operators {
                c.custom_operators = operators(&value(&self.form.operators, cx))?;
            }
            c.keep_original_rows = self.originals;
            if self.mobile {
                ensure!(!self.nsa.is_empty(), "Pridaj aspoň jeden súbor NSA LTE.");
                c.mobile_mode_enabled = true;
                c.mobile_nsa_lte_file_paths = self.nsa.clone();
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
                .with_context(|| format!("Skontroluj vstupný súbor č. {}.", i + 1))?;
            let mut input = None;
            let col = if self.frequency() {
                let f = s.input(cx);
                ensure!(
                    !f.technology.is_empty(),
                    "Vyber LTE alebo 5G pri súbore č. {}.",
                    i + 1
                );
                ensure!(
                    !f.frequency_column.is_empty(),
                    "Vyber frekvenciu v Hz pri súbore č. {}.",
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
                bail!("Súbor č. {} · {e}", i + 1);
            }
        }
        if !self.pause_intervals {
            for (i, t) in self.timings.iter().enumerate() {
                c.time_windows.push(
                    t.applied(cx)
                        .cloned()
                        .with_context(|| format!("Potvrď časový interval č. {}.", i + 1))?,
                );
            }
        }
        c.filter_paths = Some(self.filter_paths());
        Ok(c)
    }
    pub(super) fn filter_paths(&self) -> Vec<String> {
        let filter = self.current_filters();
        let mut paths = if filter.disable_auto {
            vec![]
        } else {
            self.auto_filters.clone()
        };
        if !filter.manual_off {
            paths.extend(filter.manual.clone());
        }
        let mut seen = HashSet::new();
        paths.retain(|p| seen.insert(p.clone()));
        paths
    }
    pub(super) fn start(&mut self, window: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        let cfg = match self.config(cx) {
            Ok(c) => c,
            Err(e) => {
                self.fail(e);
                cx.notify();
                return;
            }
        };
        self.busy_dialog = true;
        self.error = None;
        cx.notify();
        let check = cx.background_spawn(async move {
            let existing = engine::existing_outputs(&cfg);
            (cfg, existing)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (cfg, result) = check.await;
            let _ = this.update_in(cx, |app, w, cx| {
                app.busy_dialog = false;
                match result {
                    Ok(files) if files.is_empty() => app.process(cfg, cx),
                    Ok(files) => app.confirm_replace(cfg, files, w, cx),
                    Err(e) => app.fail(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn confirm_replace(
        &mut self,
        cfg: Config,
        files: Vec<String>,
        window: &mut Window,
        cx: &mut Cx,
    ) {
        use rfd::{AsyncMessageDialog, MessageButtons, MessageDialogResult, MessageLevel};
        let dialog = AsyncMessageDialog::new()
            .set_parent(window)
            .set_level(MessageLevel::Warning)
            .set_title("Prepísať existujúce výstupy?")
            .set_description(format!(
                "Po úspešnom spracovaní sa nahradia nasledujúce súbory.\n\n{}",
                files.join("\n")
            ))
            .set_buttons(MessageButtons::OkCancelCustom(
                "Prepísať".into(),
                "Zrušiť".into(),
            ));
        self.busy_dialog = true;
        cx.spawn(async move |this, cx| {
            let answer = dialog.show().await;
            let _ = this.update(cx, |app, cx| {
                app.busy_dialog = false;
                if answer == MessageDialogResult::Ok
                    || answer == MessageDialogResult::Custom("Prepísať".into())
                {
                    app.process(cfg, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn process(&mut self, cfg: Config, cx: &mut Cx) {
        self.coverage.cut_start = None;
        let route = self.route_inputs(cx);
        self.navigate(Page::Results, cx);
        let start = Instant::now();
        let intervals = cfg.time_windows.len();
        let task = cfg.task();
        let sources = cfg.input_file_paths.clone();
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
                Mode::Points => format!("Polomer {} m", opt.radius_m),
                _ if opt.contiguous_files => {
                    format!("{geometry} · {} m · jedna jazda", cfg.zone_size_m)
                }
                _ => format!("{geometry} · {} m", cfg.zone_size_m),
            };
            let sinr = if opt.use_sinr && opt.technology != Technology::Gsm {
                format!(" · SINR {} dB", cfg.sinr_threshold)
            } else {
                String::new()
            };
            format!(
                "{} · {location} · {} dBm{sinr} · korekcie {} a {} dB",
                opt.technology.label(),
                cfg.rsrp_threshold,
                opt.antenna_db,
                opt.building_db
            )
        } else {
            format!("{geometry}  ·  {} m  ·  {options}", cfg.zone_size_m)
        };
        self.error = None;
        let stop = engine::Cancellation::default();
        self.job = Some(Job {
            stop: stop.clone(),
            start,
            percent: 0,
            phase: "Načítanie CSV",
            steps: vec![],
        });
        self.log(format!(
            "Spúšťam {} · {} hlavných CSV · {} filtrov · {} intervalov",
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
        let (sender, receiver) = mpsc::channel();
        let map_inputs = self.map_inputs(cx);
        let snapshot = map_inputs.clone();
        let work = cx.background_spawn(async move {
            std::panic::catch_unwind(|| {
                let version = snapshot.version();
                let (summary, layers) = engine::run_with_map(
                    &cfg,
                    &|name, p| {
                        let _ = sender.send((name, p, start.elapsed()));
                    },
                    &stop,
                )?;
                let version = version.filter(|s| Some(s) == snapshot.version().as_ref());
                Ok((summary, layers, version))
            })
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
                if this
                    .update(cx, |app, cx| {
                        for (phase, p, start) in updates {
                            if let Some(job) = app.job.as_mut() {
                                job.percent = p;
                                job.phase = phase;
                                if job.steps.last().is_none_or(|step| step.label != phase) {
                                    job.steps.push(Step {
                                        label: phase,
                                        start,
                                    });
                                    app.log(format!("{phase}  ·  +{:.3} s", start.as_secs_f64()));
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
                    .timer(Duration::from_millis(70))
                    .await;
            }
            let result = work.await;
            let _ = this.update(cx, |app, cx| {
                let Some(job) = app.job.take() else { return };
                let seconds = job
                    .steps
                    .last()
                    .filter(|s| s.label == "Dokončené")
                    .map_or_else(|| job.start.elapsed(), |s| s.start)
                    .as_secs_f64();
                match result {
                    Ok((summary, layers, map_version)) => {
                        app.log(format!(
                            "Hotovo za {seconds:.2} s · zóny/úseky {} · riadky {} · z toho doplnené {}",
                            summary.exported_zones, summary.exported_rows, summary.generated_rows
                        ));
                        for p in [
                            &summary.zones_file,
                            &summary.stats_file,
                            &summary.workbook_file,
                            &summary.frequency_5g_file,
                            &summary.frequency_lte_file,
                        ] {
                            if !p.is_empty() {
                                app.log(format!("Výstup · {p}"))
                            }
                        }
                        if let Some(d) = &summary.diagnostics {
                            app.log(format!(
                                "Vstupy · {} riadkov · {} neplatných · mimo mriežky {} · mimo obce {} · mimo polomeru {}",
                                d.read, d.invalid, d.outside_grid, d.outside_municipality, d.outside_radius
                            ));
                            if d.missing_anchor > 0 {
                                app.log(format!("Merania 5G NSA bez potvrdenia LTE vonku · {}", d.missing_anchor));
                            }
                            for (reason, count) in &d.invalid_by_reason {
                                app.log(format!("Vyradené · {reason} · {count}"));
                            }
                            if let Some([a, b]) = d.longest_empty_range {
                                app.log(format!(
                                    "Úseky bez merania · {} · najdlhšia medzera od {a} po {b}",
                                    d.empty_segments
                                ));
                            }
                            for message in d.warnings.iter().chain(&d.examples) {
                                app.log(message);
                            }
                        }
                        app.result = Some(Finished {
                            task,
                            sources,
                            route,
                            map: map::Plot::new(layers, task, segmented, zone_size, used_filters),
                            map_inputs,
                            map_version,
                            settings,
                            used_filters,
                            summary,
                            steps: job.steps,
                            seconds,
                            intervals,
                            segmented,
                        });
                        app.navigate(Page::Results, cx);
                    }
                    Err(e) => {
                        if job.stop.is_cancelled() {
                            let message = "Spracovanie zrušené. Výstupné súbory ostali nezmenené.";
                            app.log(message);
                            app.flash(message, cx);
                        } else {
                            app.fail(e);
                        }
                        if app.page == Page::Results {
                            app.navigate(app.previous, cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

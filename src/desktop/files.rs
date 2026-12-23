use super::*;
use rfd::AsyncFileDialog;

#[derive(Clone)]
struct CachedFile {
    size: u64,
    time: SystemTime,
    charset: Encoding,
    schemas: Vec<Arc<Schema>>,
}
#[derive(Clone, Default)]
pub(super) struct Cache(HashMap<String, CachedFile>);
impl Cache {
    fn fetch(&mut self, path: &str, encoding: Encoding, force: bool) -> Result<Vec<Arc<Schema>>> {
        let meta = std::fs::metadata(path).with_context(|| filename(path))?;
        let modified = meta.modified()?;
        if !force
            && let Some(entry) = self.0.get(path)
            && entry.charset == encoding
            && entry.size == meta.len()
            && entry.time == modified
        {
            return Ok(entry.schemas.clone());
        }
        self.0.remove(path);
        let schema = if engine::is_sqc(path) {
            engine::preview_sqc(path)?
                .into_iter()
                .map(Arc::new)
                .collect()
        } else {
            vec![Arc::new(engine::preview_as(path, encoding)?)]
        };
        self.0.insert(
            path.into(),
            CachedFile {
                size: meta.len(),
                time: modified,
                charset: encoding,
                schemas: schema.clone(),
            },
        );
        Ok(schema)
    }
}
impl Source {
    fn new(path: String, window: &mut Window, cx: &mut Cx) -> Self {
        let options = Encoding::ALL.map(|e| e.label().to_owned()).to_vec();
        let encoding = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(options),
                Some(IndexPath::new(0)),
                window,
                cx,
            )
        });
        cx.subscribe_in(
            &encoding,
            window,
            |app, _, _: &SelectEvent<SearchableVec<String>>, w, cx| {
                app.reload(false, w, cx);
            },
        )
        .detach();
        Self {
            path,
            encoding,
            schema: None,
            sqc: vec![],
            error: None,
            technology: String::new(),
            frequency: None,
            plmn: None,
        }
    }
    pub(super) fn charset(&self, cx: &App) -> Encoding {
        let label = selected(&self.encoding, cx);
        Encoding::ALL
            .into_iter()
            .find(|e| Some(e.label()) == label.as_deref())
            .unwrap_or_default()
    }

    fn set_schema(&mut self, schema: Arc<Schema>, window: &mut Window, cx: &mut Cx) {
        if self
            .schema
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, &schema))
        {
            return;
        }
        if !self.sqc.is_empty() {
            self.schema = Some(schema);
            self.error = None;
            return;
        }
        let freq = self.frequency.as_ref().and_then(|v| selected(v, cx));
        let plmn = self.plmn.as_ref().and_then(|v| selected(v, cx));
        let cols: Vec<_> = schema
            .columns
            .iter()
            .filter(|s| !matches!(engine::token(s).as_str(), "earfcn" | "nrarfcn"))
            .cloned()
            .collect();
        let physical: Vec<_> = cols
            .iter()
            .filter(|s| matches!(engine::token(s).as_str(), "frequency" | "ssref"))
            .collect();
        let freq = freq
            .filter(|f| cols.contains(f))
            .or_else(|| (physical.len() == 1).then(|| physical[0].clone()));
        if self.technology.is_empty() && matches!(schema.technology.as_str(), "lte" | "5g") {
            self.technology = schema.technology.clone();
        }
        self.frequency = Some(choice(cols, freq, window, cx));
        self.plmn = Some(choice(schema.columns.clone(), plmn, window, cx));
        self.schema = Some(schema);
        self.error = None;
    }
    pub(super) fn input(&self, cx: &App) -> FrequencyInput {
        let get = |v: &Option<Choice>| v.as_ref().and_then(|v| selected(v, cx)).unwrap_or_default();
        FrequencyInput {
            file_path: self.path.clone(),
            technology: self.technology.clone(),
            frequency_column: get(&self.frequency),
            plmn_column: get(&self.plmn),
        }
    }

    pub(super) fn sqc_frequencies(&self) -> impl Iterator<Item = (&Schema, FrequencyInput)> {
        self.sqc
            .iter()
            .filter(|s| self.technology == "both" || self.technology == s.technology)
            .map(|schema| {
                (
                    schema.as_ref(),
                    FrequencyInput::from_sqc(&self.path, schema),
                )
            })
    }

    fn select_sqc(&mut self, task: Mode, tech: Technology, w: &mut Window, cx: &mut Cx) {
        if self.sqc.is_empty() {
            return;
        }
        let wanted = match (task, tech) {
            (Mode::Frequencies, _) if self.technology == "5g" => "5g",
            (Mode::Frequencies, _) | (_, Technology::Lte) => "lte",
            (_, Technology::Gsm) => "gsm",
            _ => "5g",
        };
        if let Some(schema) = self
            .sqc
            .iter()
            .find(|schema| schema.technology == wanted)
            .cloned()
        {
            self.set_schema(schema, w, cx);
        } else {
            self.schema = None;
            self.error = Some(match wanted {
                "gsm" => "SQC obsahuje záznamy skenerov LTE alebo 5G. Pre GSM vyberte samostatné CSV.",
                "lte" => "V tomto SQC chýba LTE. Vyberte 5G alebo iné meranie.",
                _ => "V tomto SQC chýba 5G NR. Vyberte LTE alebo iné meranie.",
            }.into());
        }
    }
}
impl Columns {
    pub(super) fn names(&self, cx: &App) -> Names {
        self.fields
            .iter()
            .filter_map(|(&k, v)| selected(v, cx).map(|s| (k.to_owned(), s)))
            .collect()
    }
    fn refresh(
        &mut self,
        items: Vec<String>,
        kind: usize,
        tech: Technology,
        reset: bool,
        window: &mut Window,
        cx: &mut Cx,
    ) {
        if !reset && self.items == items {
            return;
        }
        let defaults = if kind == 3 {
            engine::suggest_coverage(&items, tech)
        } else {
            engine::suggest_for_technology(&items, ["", "lte", "5g"][kind])
        };
        let mut fields = HashMap::new();
        if !items.is_empty() {
            for k in engine::KEYS {
                if k == "frequency" && matches!(kind, 1 | 2)
                    || kind == 3 && tech == Technology::Gsm && matches!(k, "pci" | "sinr")
                {
                    continue;
                }
                let old = self.fields.get(k).filter(|_| !reset);
                let current = match old.map(|v| selected(v, cx)) {
                    Some(Some(s)) if items.contains(&s) => Some(s),
                    Some(None) if k == "sinr" => None,
                    _ => defaults.get(k).cloned(),
                };
                fields.insert(k, choice(items.clone(), current, window, cx));
            }
        }
        self.items = items;
        self.fields = fields;
    }
}
impl Desktop {
    pub(super) fn has_sqc(&self) -> bool {
        self.sources.iter().any(|s| engine::is_sqc(&s.path))
    }
    pub(super) fn available_in_sqc(&self, stream: SqcStream) -> bool {
        let wanted = match stream {
            SqcStream::Lte => "lte",
            SqcStream::Nr => "5g",
        };
        self.sources
            .iter()
            .filter(|s| !s.sqc.is_empty())
            .all(|s| s.sqc.iter().any(|schema| schema.technology == wanted))
    }
    pub(super) fn embedded_lte(&self) -> bool {
        !self.sources.is_empty()
            && self.sources.iter().all(|s| !s.sqc.is_empty())
            && self.available_in_sqc(SqcStream::Lte)
            && if self.task == Mode::Zones {
                self.nsa.is_empty()
            } else {
                self.coverage.lte.is_empty()
            }
    }
    pub(super) fn lte_inputs(&self) -> Vec<String> {
        if self.embedded_lte() {
            self.sources.iter().map(|s| s.path.clone()).collect()
        } else if self.task == Mode::Zones {
            self.nsa.clone()
        } else {
            self.coverage.lte.clone()
        }
    }
    pub(super) fn zone_stream(&self) -> SqcStream {
        if self.mobile {
            SqcStream::Nr
        } else {
            self.sqc_stream
        }
    }

    pub(super) fn refresh_filters(&mut self) {
        match engine::default_filters() {
            Ok(v) => {
                self.log(format!("Automatické filtre · {}", v.len()));
                self.auto_filters = v
            }
            Err(e) => self.fail(e),
        }
    }
    pub(super) fn rebuild(&mut self, reset: bool, window: &mut Window, cx: &mut Cx) {
        let old = self.coverage.technology;
        let task = self.task;
        if task == Mode::Zones
            && !self.mobile
            && !self.available_in_sqc(self.sqc_stream)
            && let Some(stream) = [SqcStream::Lte, SqcStream::Nr]
                .into_iter()
                .find(|&s| self.available_in_sqc(s))
        {
            self.sqc_stream = stream;
        }
        let tech = if task == Mode::Zones {
            self.zone_stream().technology()
        } else if !self.reporting() && !self.coverage.manual_tech {
            match self
                .sources
                .first()
                .and_then(|s| s.sqc.first().or(s.schema.as_ref()))
                .map(|s| s.technology.as_str())
            {
                Some("5g") => Technology::Sa,
                Some("lte") => Technology::Lte,
                _ => old,
            }
        } else {
            old
        };
        for s in &mut self.sources {
            s.select_sqc(task, tech, window, cx);
        }
        if !self.reporting()
            && !self.coverage.manual_tech
            && let Some(s) = self.sources.first().and_then(|s| s.schema.as_ref())
        {
            self.coverage.technology = match s.technology.as_str() {
                "gsm" => Technology::Gsm,
                "5g" => Technology::Sa,
                _ => Technology::Lte,
            };
        }
        for (i, key) in ["", "lte", "5g", ""].iter().enumerate() {
            let mut items = vec![];
            let mut seen = HashSet::new();
            for s in &self.sources {
                let schema = if matches!(i, 1 | 2) && !s.sqc.is_empty() {
                    s.sqc.iter().find(|v| {
                        v.technology == *key && (s.technology == "both" || s.technology == *key)
                    })
                } else if matches!(i, 1 | 2) && s.technology != *key {
                    None
                } else {
                    s.schema.as_ref()
                };
                if let Some(schema) = schema {
                    for col in &schema.columns {
                        if seen.insert(engine::token(col)) {
                            items.push(col.clone());
                        }
                    }
                }
            }
            self.active.columns[i].refresh(
                items,
                i,
                self.active.coverage.technology,
                reset || i == 3 && old != self.active.coverage.technology,
                window,
                cx,
            );
        }
        cx.notify();
    }
    pub(super) fn preview_timeout(id: u64, cx: &mut Cx) -> gpui_kit::Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(5 * 60))
                .await;
            let _ = this.update(cx, |app, cx| {
                if !app.loading || id != app.generation.load(Ordering::SeqCst) {
                    return;
                }
                app.generation.fetch_add(1, Ordering::SeqCst);
                app.loading = false;
                app.columns = Default::default();
                for source in &mut app.sources {
                    source.schema = None;
                    source.error = Some("Čas na načítanie náhľadu vypršal.".into());
                }
                app.fail("Načítanie hlavičiek trvalo viac ako päť minút. Skontrolujte súbory a obnovte náhľad.");
                cx.notify();
            });
        })
    }

    pub(super) fn reload(&mut self, force: bool, window: &mut Window, cx: &mut Cx) {
        self.clear_map_inputs();
        if force {
            self.checked = None;
            self.repair = None;
        }
        let id = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.generation.clone();
        let paths: Vec<_> = self
            .sources
            .iter()
            .map(|s| (s.path.clone(), s.charset(cx)))
            .collect();
        self.loading = !paths.is_empty();
        self.change(cx);
        if paths.is_empty() {
            self.columns = Default::default();
            self.cache = Default::default();
            return;
        }
        // Never hold a shared lock while reading an external volume. A new
        // request can finish even if an obsolete filesystem read is blocked.
        let mut cache = self.cache.clone();
        let timeout = Self::preview_timeout(id, cx);
        let task = cx.background_spawn(async move {
            let mut results = vec![];
            for (path, encoding) in &paths {
                if id != generation.load(Ordering::SeqCst) {
                    return None;
                }
                results.push(
                    cache
                        .fetch(path, *encoding, force)
                        .map_err(|e| format!("{e:#}")),
                );
            }
            cache
                .0
                .retain(|p, _| paths.iter().any(|(path, _)| path == p));
            Some((cache, results))
        });
        cx.spawn_in(window, async move |this, cx| {
            let results = task.await;
            drop(timeout);
            let Some((cache, results)) = results else {
                return;
            };
            let _ = this.update_in(cx, |app, window, cx| {
                if app.generation.load(Ordering::SeqCst) != id {
                    return;
                }
                app.loading = false;
                app.cache = cache;
                let mut errors = vec![];
                for (s, res) in app.sources.iter_mut().zip(results) {
                    match res {
                        Ok(schemas) if engine::is_sqc(&s.path) => {
                            if s.technology.is_empty() || schemas.len() == 1 {
                                s.technology = if schemas.len() > 1 {
                                    "both".into()
                                } else {
                                    schemas[0].technology.clone()
                                };
                            }
                            s.sqc = schemas;
                        }
                        Ok(schemas) => s.set_schema(schemas[0].clone(), window, cx),
                        Err(e) => {
                            s.sqc.clear();
                            s.schema = None;
                            s.error = Some(e.clone());
                            errors.push(format!("{} · {e}", filename(&s.path)));
                        }
                    }
                }
                app.rebuild(false, window, cx);
                app.load_map_inputs(cx);
                app.log(format!(
                    "Náhľad · {} súborov, {} stĺpcov",
                    app.sources.len(),
                    app.columns[0].items.len()
                ));
                for e in errors {
                    app.log(e)
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn pick(&mut self, kind: List, window: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        let (title, ext) = match kind {
            List::Main if self.reporting() && self.coverage.technology == Technology::Lte => {
                ("Vyberte pôvodné merania LTE", "csv")
            }
            List::Main if self.reporting() => ("Vyberte pôvodné merania 5G", "csv"),
            List::Main => ("Vyberte merania", "csv"),
            List::Rules => ("Vyberte filtre", "txt"),
            List::Nsa => ("Vyberte súbory NSA LTE", "csv"),
            List::Lte => ("Vyberte doplnkové merania LTE", "csv"),
            List::Gsm => ("Vyberte doplnkové merania GSM", "csv"),
        };
        let dialog = AsyncFileDialog::new().set_title(title).set_parent(window);
        let mut dialog = if matches!(kind, List::Main | List::Lte | List::Nsa) {
            dialog.add_filter("Merania CSV a SQC", &["csv", "sqc"])
        } else {
            dialog.add_filter(ext.to_uppercase(), &[ext])
        };
        if let Some(parent) = self
            .sources
            .first()
            .and_then(|s| Path::new(&s.path).parent())
        {
            dialog = dialog.set_directory(parent)
        }
        self.busy_dialog = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let paths = dialog.pick_files().await;
            let _ = this.update_in(cx, |app, w, cx| {
                app.busy_dialog = false;
                if let Some(paths) = paths {
                    app.add(
                        kind,
                        paths.into_iter().map(|f| f.path().to_owned()).collect(),
                        w,
                        cx,
                    )
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn add(
        &mut self,
        kind: List,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Cx,
    ) {
        if self.locked() {
            return;
        }
        let work = &mut self.active;
        let mut count = 0;
        let mut invalid = 0;
        for file in files {
            let ext = if kind == List::Rules { "txt" } else { "csv" };
            if !file.extension().is_some_and(|s| {
                s.eq_ignore_ascii_case(ext)
                    || matches!(kind, List::Main | List::Lte | List::Nsa)
                        && s.eq_ignore_ascii_case("sqc")
            }) {
                invalid += 1;
                continue;
            }
            let path = file.to_string_lossy().into_owned();
            let filters = &mut work.filters[work.task as usize];
            match kind {
                List::Main if !work.sources.iter().any(|s| s.path == path) => {
                    work.sources.push(Source::new(path, window, cx))
                }
                List::Nsa if !work.nsa.contains(&path) => work.nsa.push(path),
                List::Lte if !work.coverage.lte.contains(&path) => work.coverage.lte.push(path),
                List::Gsm if !work.coverage.gsm.contains(&path) => work.coverage.gsm.push(path),
                List::Rules if !filters.manual.contains(&path) => {
                    work.repair = None;
                    filters.manual.push(path);
                    filters.manual_off = false;
                }
                _ => continue,
            }
            count += 1;
        }
        if count > 0 {
            self.log(format!("Pridané súbory · {count}"));
            self.change(cx);
            if kind == List::Main {
                self.coverage.clear_span();
                self.reload(false, window, cx);
            }
        } else if invalid == 0 {
            self.flash("Súbory už sú v zozname.", cx)
        }
        if invalid > 0 {
            let need = match kind {
                List::Rules => "Pravidlá sietí musia byť v súbore TXT.",
                List::Lte | List::Nsa => "Sem patria merania LTE v súbore CSV alebo SQC.",
                List::Gsm => "Sem patria pôvodné merania GSM v súbore CSV.",
                List::Main if self.reporting() => {
                    "Sem patrí meranie CSV alebo SQC. Excel vložte do riadka Šablóna protokolu."
                }
                List::Main => "Sem patria merania z prístroja v súbore CSV alebo SQC.",
            };
            self.fail(format!("{need} Počet vynechaných súborov · {invalid}"));
            cx.notify();
        }
    }
    pub(super) fn remove(&mut self, kind: List, all: bool, window: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        let work = &mut self.active;
        let keep = |p: &String| !all && !work.selection.contains(&(kind, p.clone()));
        match kind {
            List::Main => work.sources.retain(|s| keep(&s.path)),
            List::Nsa => work.nsa.retain(keep),
            List::Lte => work.coverage.lte.retain(keep),
            List::Gsm => work.coverage.gsm.retain(keep),
            List::Rules => {
                let f = &mut work.filters[work.task as usize];
                f.manual.retain(keep);
                f.overrides.retain(|(path, _)| {
                    self.auto_filters.contains(path) || f.manual.contains(path)
                });
                work.repair = None;
            }
        }
        self.selection.retain(|(k, _)| *k != kind);
        if kind == List::Main {
            self.coverage.clear_span();
            self.reload(false, window, cx);
            if self.sources.is_empty() {
                self.coverage.contiguous = false;
                if !self.reporting() {
                    self.coverage.manual_tech = false;
                    self.coverage.lte.clear();
                    self.coverage.gsm.clear();
                    self.selection
                        .retain(|(kind, _)| !matches!(kind, List::Lte | List::Gsm));
                }
                for f in self.form.output.iter().flatten() {
                    f.update(cx, |e, cx| e.set_value("", window, cx));
                }
                self.timings.clear();
                self.pause_intervals = false;
            }
        }
        self.change(cx);
    }
    pub(super) fn save_dialog(&mut self, index: Option<usize>, window: &mut Window, cx: &mut Cx) {
        if self.busy_dialog {
            return;
        }
        let path = match index {
            Some(i) => self.export_paths(cx)[i].clone(),
            None => format!(
                "100mscript-log-{}.txt",
                jiff::ZonedDateTime::now().strftime("%Y%m%d-%H%M%S")
            ),
        };
        let ext = if index.is_some() { "csv" } else { "txt" };
        let mut dialog = AsyncFileDialog::new()
            .set_parent(window)
            .set_file_name(filename(&path))
            .add_filter(ext.to_uppercase(), &[ext]);
        if let Some(dir) = Path::new(&path).parent().filter(|p| p.is_dir()) {
            dialog = dialog.set_directory(dir)
        }
        self.busy_dialog = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let file = dialog.save_file().await;
            let _ = this.update_in(cx, |app, w, cx| {
                app.busy_dialog = false;
                if let Some(f) = file {
                    let mut p = f.path().to_owned();
                    if p.extension().is_none() {
                        p.set_extension(ext);
                    }
                    if let Some(i) = index {
                        let path = p.to_string_lossy().into_owned();
                        app.current_outputs()[i].update(cx, |v, cx| v.set_value(path, w, cx));
                        app.change(cx);
                    } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
                        let inputs = app.protected_inputs(cx);
                        let sources = inputs.iter().map(String::as_str);
                        if let Err(e) = engine::save_log(&p, &app.logs.join("\n"), sources) {
                            app.fail(e)
                        } else {
                            app.flash("Denník bol uložený.", cx)
                        }
                    } else {
                        app.fail("Pre denník vyberte súbor .txt.")
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Desktop {
    pub(super) fn set_grid(&mut self, path: String, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        self.coverage
            .grid
            .update(cx, |v, cx| v.set_value(path.clone(), w, cx));
        self.grid_error = None;
        self.grid_loading = !path.is_empty();
        self.grid_version = self.grid_version.wrapping_add(1);
        self.change(cx);
        if path.is_empty() {
            return;
        }
        let id = self.grid_version;
        let check = cx.background_spawn(async move { engine::check_grid_header(&path) });
        cx.spawn(async move |this, cx| {
            let result = check.await;
            let _ = this.update(cx, |app, cx| {
                if app.grid_version != id {
                    return;
                }
                app.grid_loading = false;
                app.grid_error = result.err().map(|e| format!("{e:#}"));
                cx.notify();
            });
        })
        .detach()
    }
    pub(super) fn swap_grid(&mut self, i: usize, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        let path = value(&self.coverage.grid, cx);
        if path.is_empty() || self.sources.iter().any(|s| s.path == path) {
            return;
        }
        let old = std::mem::replace(&mut self.sources[i], Source::new(path, w, cx));
        self.selection.remove(&(List::Main, old.path.clone()));
        self.set_grid(old.path, w, cx);
        self.coverage.manual_tech = false;
        self.coverage.clear_span();
        self.reload(false, w, cx);
    }
    pub(super) fn replace_source(&mut self, i: usize, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        let dialog = AsyncFileDialog::new()
            .set_title("Vymeniť meranie")
            .set_parent(w)
            .add_filter("Merania CSV a SQC", &["csv", "sqc"]);
        self.busy_dialog = true;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let file = dialog.pick_file().await;
            let _ = this.update_in(cx, |app, w, cx| {
                app.busy_dialog = false;
                if let Some(file) = file {
                    let path = file.path().to_string_lossy().into_owned();
                    if app
                        .sources
                        .iter()
                        .enumerate()
                        .any(|(j, s)| j != i && s.path == path)
                    {
                        app.fail("Tento súbor už je v zozname. Vyberte iné meranie.");
                    } else {
                        let old = std::mem::replace(&mut app.sources[i], Source::new(path, w, cx));
                        app.selection.remove(&(List::Main, old.path));
                        app.coverage.clear_span();
                        app.reload(false, w, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach()
    }
}

impl Desktop {
    pub(super) fn choose_folder(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        let paths = self.export_paths(cx);
        let mut dialog = AsyncFileDialog::new()
            .set_title("Priečinok pre výsledky")
            .set_parent(w);
        if let Some(dir) = Path::new(&paths[0]).parent().filter(|p| p.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        self.busy_dialog = true;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let picked = dialog.pick_folder().await;
            let _ = this.update_in(cx, |app, w, cx| {
                app.busy_dialog = false;
                if let Some(folder) = picked {
                    let set = |field: &Field, path: &str, w: &mut Window, cx: &mut Cx| {
                        let target = folder
                            .path()
                            .join(filename(path))
                            .to_string_lossy()
                            .into_owned();
                        field.update(cx, |v, cx| v.set_value(target, w, cx));
                    };
                    if app.reporting() {
                        set(
                            app.coverage_field(coverage::File::Workbook),
                            &paths[0],
                            w,
                            cx,
                        );
                    } else {
                        for (field, path) in app.current_outputs().iter().zip(&paths) {
                            set(field, path, w, cx);
                        }
                    }
                    app.change(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

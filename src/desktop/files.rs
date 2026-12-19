use super::*;
use rfd::AsyncFileDialog;

#[derive(Clone, Default)]
pub(super) struct Cache(HashMap<String, (u64, SystemTime, Encoding, Arc<Schema>)>);
impl Cache {
    fn fetch(&mut self, path: &str, encoding: Encoding, force: bool) -> Result<Arc<Schema>> {
        let meta = std::fs::metadata(path).with_context(|| filename(path))?;
        let modified = meta.modified()?;
        if !force
            && let Some((size, time, charset, schema)) = self.0.get(path)
            && *charset == encoding
            && *size == meta.len()
            && *time == modified
        {
            return Ok(schema.clone());
        }
        self.0.remove(path);
        let schema = Arc::new(engine::preview_as(path, encoding)?);
        self.0.insert(
            path.into(),
            (meta.len(), modified, encoding, schema.clone()),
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
        if !self.coverage.manual_tech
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
                if matches!(i, 1 | 2) && s.technology != *key {
                    continue;
                }
                if let Some(schema) = &s.schema {
                    for col in &schema.columns {
                        if seen.insert(engine::token(col)) {
                            items.push(col.clone());
                        }
                    }
                }
            }
            self.columns[i].refresh(
                items,
                i,
                self.coverage.technology,
                reset || i == 3 && old != self.coverage.technology,
                window,
                cx,
            );
        }
        cx.notify();
    }
    pub(super) fn preview_timeout(id: u64, cx: &mut Cx) -> gpui_kit::Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5 * 60)).await;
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
                app.fail("Načítanie hlavičiek trvalo viac ako päť minút. Skontroluj súbory a obnov náhľad.");
                cx.notify();
            });
        })
    }

    pub(super) fn reload(&mut self, force: bool, window: &mut Window, cx: &mut Cx) {
        self.clear_map_inputs();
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
                        Ok(schema) => s.set_schema(schema, window, cx),
                        Err(e) => {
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
            List::Main => ("Vyber merania", "csv"),
            List::Rules => ("Vyber filtre", "txt"),
            List::Nsa => ("Vyber súbory NSA LTE", "csv"),
            List::Lte => ("Vyber doplnkové merania LTE", "csv"),
            List::Gsm => ("Vyber doplnkové merania GSM", "csv"),
        };
        let mut dialog = AsyncFileDialog::new()
            .set_title(title)
            .set_parent(window)
            .add_filter(ext.to_uppercase(), &[ext]);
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
        let mut count = 0;
        let mut invalid = 0;
        for file in files {
            let ext = if kind == List::Rules { "txt" } else { "csv" };
            if !file
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case(ext))
            {
                invalid += 1;
                continue;
            }
            let path = file.to_string_lossy().into_owned();
            let filters = &mut self.filters[self.task as usize];
            match kind {
                List::Main if !self.sources.iter().any(|s| s.path == path) => {
                    self.sources.push(Source::new(path, window, cx))
                }
                List::Nsa if !self.nsa.contains(&path) => self.nsa.push(path),
                List::Lte if !self.coverage.lte.contains(&path) => self.coverage.lte.push(path),
                List::Gsm if !self.coverage.gsm.contains(&path) => self.coverage.gsm.push(path),
                List::Rules if !filters.manual.contains(&path) => {
                    filters.manual.push(path);
                    filters.manual_off = false;
                }
                _ => continue,
            }
            count += 1;
        }
        if count > 0 {
            self.log(format!("Pridané súborov · {count}"));
            self.change(cx);
            if kind == List::Main {
                self.coverage.clear_span();
                self.reload(false, window, cx);
            }
        } else if invalid == 0 {
            self.flash("Súbory už sú v zozname.", cx)
        }
        if invalid > 0 {
            self.fail(format!(
                "Vynechané súbory s nesprávnou príponou · {invalid}"
            ));
            cx.notify();
        }
    }
    pub(super) fn remove(&mut self, kind: List, all: bool, window: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        let keep = |p: &String| !all && !self.selection.contains(&(kind, p.clone()));
        match kind {
            List::Main => self.sources.retain(|s| keep(&s.path)),
            List::Nsa => self.nsa.retain(keep),
            List::Lte => self.coverage.lte.retain(keep),
            List::Gsm => self.coverage.gsm.retain(keep),
            List::Rules => self.filters[self.task as usize].manual.retain(keep),
        }
        self.selection.retain(|(k, _)| *k != kind);
        if kind == List::Main {
            self.coverage.clear_span();
            self.reload(false, window, cx);
            if self.sources.is_empty() {
                self.coverage.contiguous = false;
                self.coverage.lte.clear();
                self.coverage.gsm.clear();
                self.selection
                    .retain(|(kind, _)| !matches!(kind, List::Lte | List::Gsm));
                for f in self.form.output.iter().flatten() {
                    f.update(cx, |e, cx| e.set_value("", window, cx));
                }
                self.timings.clear();
                self.coverage.manual_tech = false;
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
            Some(i) => self.paths(cx)[i].clone(),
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
                        let additional = app.coverage.protected(cx);
                        let sources = app
                            .filters
                            .iter()
                            .flat_map(|f| f.manual.iter())
                            .chain(&app.auto_filters)
                            .chain(&app.nsa)
                            .chain(&additional)
                            .chain(app.sources.iter().map(|s| &s.path))
                            .map(String::as_str);
                        if let Err(e) = engine::save_log(&p, &app.logs.join("\n"), sources) {
                            app.fail(e)
                        } else {
                            app.flash("Denník bol uložený.", cx)
                        }
                    } else {
                        app.fail("Pre denník vyber súbor .txt.")
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

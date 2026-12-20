use anyhow::{Context as _, Result, bail, ensure};
use gpui_kit::{
    App, Context, Entity, FocusHandle, Window,
    component::{
        IndexPath,
        input::{InputEvent, InputState},
        select::{SearchableVec, SelectEvent, SelectState},
    },
    prelude::*,
};
use measurements::{
    self as engine, Config, CustomOperator, Encoding, FrequencyInput, Mode, Names, Schema, Summary,
    Technology, TimeWindow,
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant, SystemTime},
};
mod calendar;
mod controls;
mod coverage;
mod details;
mod files;
mod job;
mod map;
mod pages;
mod preset;
mod render;
mod results;
mod review;
mod rules;
mod settings;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;
use controls::*;
pub use render::setup;

type Cx<'a> = Context<'a, Desktop>;
type Field = Entity<InputState>;
type Choice = Entity<SelectState<SearchableVec<String>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Welcome,
    Review,
    Settings,
    Reset,
    Help,
    Files,
    Mapping,
    Filters,
    Time,
    Results,
    Log,
    About,
    Output,
    Map,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum List {
    Main,
    Nsa,
    Rules,
    Lte,
    Gsm,
}

#[derive(Clone, Default)]
struct FilterSelection {
    manual: Vec<String>,
    disable_auto: bool,
    manual_off: bool,
    overrides: Vec<(String, bool)>,
}
struct Source {
    encoding: Choice,
    path: String,
    schema: Option<Arc<Schema>>,
    error: Option<String>,
    technology: String,
    frequency: Option<Choice>,
    plmn: Option<Choice>,
}
#[derive(Default)]
struct Columns {
    fields: HashMap<&'static str, Choice>,
    items: Vec<String>,
}
struct Interval {
    fields: [Field; 4],
    confirmed: Option<TimeWindow>,
}
struct Editors {
    size: Field,
    rsrp: Field,
    sinr: Field,
    tolerance: Field,
    bandwidth: [Field; 2],
    operators: Field,
    output: [[Field; 2]; 5],
}
struct Step {
    label: &'static str,
    start: Duration,
}
struct Checked {
    config: Config,
    version: engine::InputVersion,
    report: engine::Review,
    accepted: bool,
}
struct RulePreview {
    path: String,
    started: Instant,
    data: Option<Result<engine::FilterRule, String>>,
}
struct Repair {
    after: Config,
    original_files: engine::InputVersion,
    networks: std::collections::BTreeMap<(u16, u16), usize>,
    before: FilterSelection,
    path: String,
    unassigned: usize,
    task: Mode,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Check,
    Calculate,
    Save,
}
struct Job {
    operation: Operation,
    file: Option<String>,
    stop: engine::Cancellation,
    start: Instant,
    phase: &'static str,
    percent: usize,
    steps: Vec<Step>,
}
struct Finished {
    version: engine::InputVersion,
    draft: Arc<engine::Draft>,
    saved: Vec<String>,
    warnings: bool,
    route: Option<coverage::RouteInputs>,
    map: Option<map::Plot>,
    map_inputs: map::Inputs,
    map_version: Option<map::Version>,
    settings: String,
    steps: Vec<Step>,
    summary: Summary,
    seconds: f64,
}

impl Finished {
    fn config(&self) -> &Config {
        self.draft.config()
    }

    fn task(&self) -> Mode {
        self.config().task()
    }

    fn segmented(&self) -> bool {
        self.config().zone_mode == "segments" && !matches!(self.task(), Mode::Area | Mode::Points)
    }
}
pub struct Desktop {
    focus: FocusHandle,
    focus_page: bool,
    page: Page,
    parents: Vec<Page>,
    closing: bool,
    preset: preset::Store,
    checked: Option<Checked>,
    repair: Option<Repair>,
    rule_preview: Option<RulePreview>,
    advanced: bool,
    indoor: bool,
    result_details: bool,
    collisions: Vec<String>,
    zone_search: Field,
    grid_error: Option<String>,
    grid_version: u64,
    grid_loading: bool,
    task: Mode,
    coverage: coverage::CoverageForm,
    zone: usize,
    compact: bool,
    sources: Vec<Source>,
    nsa: Vec<String>,
    auto_filters: Vec<String>,
    filters: [FilterSelection; 5],
    selection: HashSet<(List, String)>,
    columns: [Columns; 4],
    timings: Vec<Interval>,
    pause_intervals: bool,
    calendar: Option<(usize, jiff::civil::Date)>,
    mobile: bool,
    empty: bool,
    custom: bool,
    originals: bool,
    form: Editors,
    cache: files::Cache,
    generation: Arc<AtomicU64>,
    loading: bool,
    busy_dialog: bool,
    job: Option<Job>,
    result: Option<Finished>,
    map: map::MapState,
    error: Option<String>,
    logs: Vec<String>,
    message: Option<(String, Instant)>,
}
impl Desktop {
    pub fn new(inputs: Vec<PathBuf>, window: &mut Window, cx: &mut Cx) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        // The last focused editor may disappear when navigating between
        // screens. Keep application shortcuts active in that case as well.
        cx.on_focus_lost(window, |app, w, cx| app.focus.focus(w, cx))
            .detach();
        let mut this = Self::fresh(inputs, focus, window, cx);
        this.preset = preset::Store::local();
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            weak.update(cx, |app, cx| {
                if app.locked() {
                    app.flash("Počkajte na dokončenie spracovania.", cx);
                    false
                } else if app.unsaved() {
                    app.ask_reset(true, cx);
                    false
                } else {
                    true
                }
            })
            .unwrap_or(true)
        });
        this
    }
    fn fresh(inputs: Vec<PathBuf>, focus: FocusHandle, window: &mut Window, cx: &mut Cx) -> Self {
        let form = Editors {
            size: field("100", "100", window, cx),
            rsrp: field("-110", "-110", window, cx),
            sinr: field("-5", "-5", window, cx),
            tolerance: field("1000", "1000", window, cx),
            bandwidth: std::array::from_fn(|_| field("0", "0", window, cx)),
            operators: field("", "231:01 231:02:10", window, cx),
            output: std::array::from_fn(|_| {
                std::array::from_fn(|_| field("", "Automatická cesta", window, cx))
            }),
        };
        let mut this = Self {
            focus,
            focus_page: false,
            page: if inputs.is_empty() {
                Page::Welcome
            } else {
                Page::Files
            },
            parents: vec![],
            closing: false,
            preset: Default::default(),
            checked: None,
            repair: None,
            rule_preview: None,
            advanced: false,
            indoor: false,
            result_details: false,
            collisions: vec![],
            zone_search: field("", "Zadajte číslo", window, cx),
            grid_error: None,
            grid_version: 0,
            grid_loading: false,
            task: Mode::Coverage,
            coverage: coverage::CoverageForm::new(window, cx),
            zone: 0,
            compact: false,
            sources: vec![],
            nsa: vec![],
            auto_filters: vec![],
            filters: Default::default(),
            selection: HashSet::new(),
            columns: Default::default(),
            timings: vec![],
            pause_intervals: false,
            calendar: None,
            mobile: false,
            empty: false,
            custom: false,
            originals: false,
            form,
            cache: Default::default(),
            generation: Default::default(),
            loading: false,
            busy_dialog: false,
            job: None,
            result: None,
            map: Default::default(),
            error: None,
            logs: vec![],
            message: None,
        };
        cx.subscribe_in(
            &this.zone_search,
            window,
            |a, _, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) && a.page == Page::Map {
                    a.search_map(w, cx);
                }
            },
        )
        .detach();
        this.log(format!(
            "100mscript {}  ·  {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        ));
        this.refresh_filters();
        if !inputs.is_empty() {
            this.add(List::Main, inputs, window, cx);
        }
        this
    }
    fn log(&mut self, text: impl AsRef<str>) {
        self.logs.push(format!(
            "{}   {}",
            jiff::ZonedDateTime::now().strftime("%H:%M:%S"),
            text.as_ref()
        ));
    }
    fn fail(&mut self, e: impl std::fmt::Display) {
        let s = format!("{e:#}");
        self.log(format!("Chyba · {s}"));
        self.error = Some(s);
    }
    fn flash(&mut self, s: &str, cx: &mut Cx) {
        let t = Instant::now();
        self.message = Some((s.into(), t));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = this.update(cx, |app, cx| {
                if app.message.as_ref().is_some_and(|(_, time)| *time == t) {
                    app.message = None;
                    cx.notify();
                }
            });
        })
        .detach()
    }
    fn navigate(&mut self, page: Page, cx: &mut Cx) {
        let from = self.page;
        if page == from {
            cx.notify();
            return;
        }
        if page.step().is_some() {
            self.parents.clear();
        } else if let Some(i) = self.parents.iter().rposition(|v| *v == page) {
            self.parents.truncate(i);
        } else if from != Page::Map {
            self.parents.push(from);
        }
        self.calendar = None;
        self.error = None;
        self.focus_page = true;
        self.collisions.clear();
        if matches!(from, Page::Filters | Page::Review) {
            self.rule_preview = None;
        }
        if from == Page::Map {
            self.clear_map_inputs();
        }
        self.page = page;
        if page == Page::Map {
            self.open_map(from, cx);
        }
        cx.notify();
    }
    fn back(&mut self, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        if self.page == Page::Map {
            self.close_map(cx);
            return;
        }
        let to = self.parents.last().copied().unwrap_or(match self.page {
            Page::Files | Page::Welcome => Page::Welcome,
            Page::Settings => Page::Review,
            Page::Results if self.result.as_ref().is_some_and(|r| r.task() != self.task) => {
                Page::Files
            }
            Page::Results => Page::Settings,
            _ => Page::Files,
        });
        self.navigate(to, cx);
    }
    fn ask_reset(&mut self, closing: bool, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        self.closing = closing;
        self.navigate(Page::Reset, cx);
    }
    fn reset(&mut self, reuse: bool, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        if self.closing {
            self.result = None;
            w.remove_window();
            return;
        }
        let mut fresh = Self::fresh(vec![], self.focus.clone(), w, cx);
        // Keep version counters monotone across a reset. Obsolete readers
        // must never populate a different measurement with old data.
        self.generation.fetch_add(1, Ordering::SeqCst);
        fresh.generation = self.generation.clone();
        fresh.grid_version = self.grid_version.wrapping_add(1);
        fresh.preset = std::mem::take(&mut self.preset);
        if reuse {
            fresh.task = self.task;
            fresh.zone = self.zone;
            fresh.page = Page::Files;
            fresh.coverage.reuse(&self.coverage);
            fresh.form.size = self.form.size.clone();
            fresh.form.rsrp = self.form.rsrp.clone();
            fresh.form.sinr = self.form.sinr.clone();
            fresh.form.tolerance = self.form.tolerance.clone();
            fresh.form.bandwidth = self.form.bandwidth.clone();
        }
        *self = fresh;
        self.focus.focus(w, cx);
        cx.notify();
    }
    fn unsaved(&self) -> bool {
        self.result.as_ref().is_some_and(|r| r.saved.is_empty())
    }
    fn current_step(&self) -> usize {
        self.page
            .step()
            .or_else(|| self.parents.first().and_then(|p| p.step()))
            .unwrap_or(1)
    }
    fn choose(&mut self, task: Mode, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        if self.task != task {
            self.task = task;
            self.repair = None;
            self.selection.clear();
            self.coverage.clear_span();
            self.advanced = false;
        }
        self.change(cx);
        self.navigate(Page::Files, cx);
    }
    fn change(&mut self, cx: &mut Cx) {
        self.collisions.clear();
        if (self.coverage.span != [None; 2] || self.coverage.cut_start.is_some())
            && self
                .result
                .as_ref()
                .is_none_or(|done| done.route != self.route_inputs(cx))
        {
            self.coverage.clear_span();
        }
        self.error = None;
        cx.notify();
    }
    fn locked(&self) -> bool {
        self.job.is_some() || self.busy_dialog
    }
    fn frequency(&self) -> bool {
        self.task == Mode::Frequencies
    }
    fn current_filters(&self) -> &FilterSelection {
        &self.filters[self.task as usize]
    }
    fn mode(&self) -> &'static str {
        ["segments", "center", "original"][self.zone]
    }

    fn output_task(&self) -> Mode {
        self.result.as_ref().map_or(self.task, Finished::task)
    }

    fn current_outputs(&self) -> &[Field; 2] {
        &self.form.output[self.output_task() as usize]
    }

    fn output_labels(&self) -> [&'static str; 2] {
        match self.output_task() {
            Mode::Frequencies => ["5G", "LTE"],
            Mode::Points => ["Stanovištia", "Štatistiky"],
            _ => ["Zóny", "Štatistiky"],
        }
    }

    // Only the destination fields are live. The data and settings on the
    // other wizard pages may already describe a different measurement.
    fn export_config(&self, done: &Finished, cx: &App) -> Config {
        let mut cfg = done.config().clone();
        let [a, b] = self
            .current_outputs()
            .each_ref()
            .map(|field| value(field, cx));
        if done.task() == Mode::Frequencies {
            cfg.frequency_5g_output_path = a;
            cfg.frequency_lte_output_path = b;
        } else {
            cfg.output_zones_file_path = a;
            cfg.output_stats_file_path = b;
        }
        if !cfg.coverage.template_path.is_empty() {
            cfg.coverage.workbook_path = value(self.coverage_field(coverage::File::Workbook), cx);
        }
        cfg
    }

    fn export_paths(&self, cx: &App) -> Vec<String> {
        self.result
            .as_ref()
            .map(|done| engine::destinations(&self.export_config(done, cx)))
            .unwrap_or_default()
    }

    fn protected_inputs(&self, cx: &App) -> Vec<String> {
        self.filters
            .iter()
            .flat_map(|f| f.manual.iter())
            .chain(&self.auto_filters)
            .chain(&self.nsa)
            .chain(self.sources.iter().map(|s| &s.path))
            .cloned()
            .chain(self.coverage.protected(cx))
            .collect()
    }
}
fn value(field: &Field, cx: &App) -> String {
    field.read(cx).value().trim().to_owned()
}
fn field(initial: &str, placeholder: &'static str, window: &mut Window, cx: &mut Cx) -> Field {
    let f = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(initial.to_owned())
    });
    cx.subscribe(&f, |app, f, e: &InputEvent, cx| {
        if matches!(e, InputEvent::Change) {
            for interval in &mut app.timings {
                if interval.fields.contains(&f) && interval.applied(cx).is_none() {
                    interval.confirmed = None;
                }
            }
            app.change(cx);
        }
    })
    .detach();
    f
}
fn choice(items: Vec<String>, current: Option<String>, window: &mut Window, cx: &mut Cx) -> Choice {
    let selected = current
        .and_then(|selected| items.iter().position(|v| v == &selected))
        .map(IndexPath::new);
    let list = SearchableVec::new(items);
    let f = cx.new(|cx| SelectState::new(list, selected, window, cx).searchable(true));
    cx.subscribe(&f, |app, _, _: &SelectEvent<SearchableVec<String>>, cx| {
        app.change(cx)
    })
    .detach();
    f
}
fn selected(entity: &Choice, cx: &App) -> Option<String> {
    entity.read(cx).selected_value().cloned()
}
fn filename(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path)
        .into()
}

impl Page {
    const STEPS: [Self; 5] = [
        Self::Welcome,
        Self::Files,
        Self::Review,
        Self::Settings,
        Self::Results,
    ];
    fn step(self) -> Option<usize> {
        Self::STEPS.iter().position(|v| *v == self).map(|i| i + 1)
    }
}

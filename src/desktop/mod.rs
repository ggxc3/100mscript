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
    self as engine, Config, CustomOperator, Encoding, FrequencyInput, Mode, Names, Schema,
    SqcStream, Summary, Technology, TimeWindow,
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
mod csv_options;
mod details;
mod files;
mod job;
mod labels;
mod map;
mod pages;
mod pdf;
mod preset;
mod protocol;
mod render;
mod results;
mod review;
mod rules;
mod settings;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;
mod welcome;
use controls::*;
use labels::*;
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
    Pdf,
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
    // Keep both scanner schemas when the same file supplies LTE and NR.
    sqc: Vec<Arc<Schema>>,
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
    csv: csv_options::Selection,
    version: engine::InputVersion,
    draft: Arc<engine::Draft>,
    saved: Vec<String>,
    warnings: bool,
    route: Option<coverage::RouteInputs>,
    map: Option<map::Plot>,
    snapshot: Option<map::Snapshot>,
    pdf: Option<pdf::Form>,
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
/// A mode specifies geometry. A flow specifies the user's goal and owns
/// its inputs, choices and pending result independently of other flows.
#[derive(
    Clone, Copy, PartialEq, Eq, Hash, Debug, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
enum Flow {
    #[default]
    Measurements,
    AreaReport,
    StationReport,
}

impl Flow {
    fn default_task(self) -> Mode {
        match self {
            Self::Measurements => Mode::Coverage,
            Self::AreaReport => Mode::Area,
            Self::StationReport => Mode::Points,
        }
    }

    fn from_config(c: &Config) -> Self {
        match c.task() {
            Mode::Area if !c.coverage.template_path.is_empty() => Self::AreaReport,
            Mode::Points if !c.coverage.template_path.is_empty() => Self::StationReport,
            _ => Self::Measurements,
        }
    }

    fn label(self, task: Mode) -> &'static str {
        match self {
            Self::Measurements => task_label(task),
            Self::AreaReport => "Protokol obce",
            Self::StationReport => "Protokol stanovíšť",
        }
    }
}

pub struct Workspace {
    flow: Flow,
    expanded_input: Option<protocol::Part>,
    template_reset: bool,
    checked: Option<Checked>,
    repair: Option<Repair>,
    advanced: bool,
    indoor: bool,
    result_details: bool,
    grid_error: Option<String>,
    task: Mode,
    coverage: coverage::CoverageForm,
    zone: usize,
    sources: Vec<Source>,
    sqc_stream: SqcStream,
    nsa: Vec<String>,
    filters: [FilterSelection; 5],
    selection: HashSet<(List, String)>,
    columns: [Columns; 4],
    timings: Vec<Interval>,
    pause_intervals: bool,
    mobile: bool,
    empty: bool,
    custom: bool,
    originals: bool,
    form: Editors,
    result: Option<Finished>,
}

impl Workspace {
    fn new(flow: Flow, window: &mut Window, cx: &mut Cx) -> Self {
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
        Self {
            flow,
            expanded_input: None,
            template_reset: false,
            checked: None,
            repair: None,
            advanced: false,
            indoor: false,
            result_details: false,
            grid_error: None,
            task: flow.default_task(),
            coverage: coverage::CoverageForm::new(window, cx),
            zone: 0,
            sources: vec![],
            sqc_stream: SqcStream::Lte,
            nsa: vec![],
            filters: Default::default(),
            selection: HashSet::new(),
            columns: Default::default(),
            timings: vec![],
            pause_intervals: false,
            mobile: false,
            empty: false,
            custom: false,
            originals: false,
            form,
            result: None,
        }
    }

    fn unsaved(&self) -> bool {
        self.result.as_ref().is_some_and(|r| r.saved.is_empty())
    }
    fn reporting(&self) -> bool {
        self.flow != Flow::Measurements
    }
}

pub struct Desktop {
    active: Workspace,
    parked: HashMap<Flow, Workspace>,
    focus: FocusHandle,
    focus_page: bool,
    page: Page,
    parents: Vec<Page>,
    closing: bool,
    preset: preset::Store,
    rule_preview: Option<RulePreview>,
    collisions: Vec<String>,
    zone_search: Field,
    csv_search: Field,
    map_color: Field,
    grid_version: u64,
    grid_loading: bool,
    compact: bool,
    auto_filters: Vec<String>,
    calendar: Option<(usize, jiff::civil::Date)>,
    cache: files::Cache,
    generation: Arc<AtomicU64>,
    loading: bool,
    busy_dialog: bool,
    job: Option<Job>,
    map: map::MapState,
    error: Option<String>,
    error_part: Option<protocol::Part>,
    logs: Vec<String>,
    message: Option<(String, Instant)>,
}

impl std::ops::Deref for Desktop {
    type Target = Workspace;
    fn deref(&self) -> &Workspace {
        &self.active
    }
}
impl std::ops::DerefMut for Desktop {
    fn deref_mut(&mut self) -> &mut Workspace {
        &mut self.active
    }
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
                } else if app.any_unsaved() {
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
        let mut this = Self {
            active: Workspace::new(Flow::Measurements, window, cx),
            parked: HashMap::new(),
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
            rule_preview: None,
            collisions: vec![],
            zone_search: field("", "Zadajte číslo", window, cx),
            map_color: field("", "#RRGGBB", window, cx),
            csv_search: field("", "Hľadať stĺpec podľa názvu alebo významu", window, cx),
            grid_version: 0,
            grid_loading: false,
            compact: false,
            auto_filters: vec![],
            calendar: None,
            cache: Default::default(),
            generation: Default::default(),
            loading: false,
            busy_dialog: false,
            job: None,
            map: Default::default(),
            error: None,
            error_part: None,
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
        self.error_part = None;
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
            self.remember_map(cx);
            self.clear_map_inputs();
        }
        if page == Page::Output
            && !self.reporting()
            && let Some(done) = &mut self.result
            && done.task().is_coverage()
        {
            done.csv.prepare_export();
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
            Page::Pdf => Page::Results,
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
        fresh.parked = std::mem::take(&mut self.parked);
        fresh.flow = self.flow;
        fresh.task = self.flow.default_task();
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
    fn workspaces(&self) -> impl Iterator<Item = &Workspace> {
        std::iter::once(&self.active).chain(self.parked.values())
    }
    fn any_unsaved(&self) -> bool {
        self.workspaces().any(Workspace::unsaved)
    }
    fn activate(&mut self, flow: Flow, w: &mut Window, cx: &mut Cx) {
        if self.flow == flow || self.locked() {
            return;
        }
        let next = self
            .parked
            .remove(&flow)
            .unwrap_or_else(|| Workspace::new(flow, w, cx));
        let old = std::mem::replace(&mut self.active, next);
        self.parked.insert(old.flow, old);
        self.rule_preview = None;
        self.collisions.clear();
        self.message = None;
        self.error = None;
        self.parents.clear();
        self.closing = false;
        self.clear_map_inputs();
        self.map = Default::default();
        self.zone_search.update(cx, |v, cx| v.set_value("", w, cx));
        // A pending header read from the previous workspace is never safe
        // to apply to the currently visible file list.
        let grid = value(&self.coverage.grid, cx);
        self.set_grid(grid, w, cx);
        self.reload(false, w, cx);
    }

    fn choose_report(&mut self, flow: Flow, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        self.activate(flow, w, cx);
        self.navigate(Page::Files, cx);
    }
    fn current_step(&self) -> usize {
        self.page
            .step()
            .or_else(|| self.parents.first().and_then(|p| p.step()))
            .unwrap_or(1)
    }
    fn choose(&mut self, task: Mode, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        self.activate(Flow::Measurements, w, cx);
        if self.task != task {
            self.task = task;
            self.repair = None;
            self.selection.clear();
            self.coverage.clear_span();
            self.advanced = false;
            if self.has_sqc() {
                self.rebuild(false, w, cx);
                self.load_map_inputs(cx);
            }
        }
        self.change(cx);
        self.navigate(Page::Files, cx);
    }
    fn change(&mut self, cx: &mut Cx) {
        self.collisions.clear();
        if self.template_reset
            && !value(self.coverage_field(coverage::File::Template), cx).is_empty()
        {
            self.template_reset = false;
        }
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

    // Only destinations and CSV projections are live. The other pages
    // other wizard pages may already describe a different measurement.
    fn export_config(&self, done: &Finished, cx: &App) -> Config {
        let mut cfg = done.config().clone();
        if done.draft.protocol_only() {
            cfg.coverage.workbook_path = value(self.coverage_field(coverage::File::Workbook), cx);
            return cfg;
        }
        done.csv.apply(&mut cfg);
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
        cfg
    }

    fn export_paths(&self, cx: &App) -> Vec<String> {
        self.result
            .as_ref()
            .map(|done| done.draft.destinations(&self.export_config(done, cx)))
            .unwrap_or_default()
    }

    fn protected_inputs(&self, cx: &App) -> Vec<String> {
        self.auto_filters
            .iter()
            .cloned()
            .chain(self.workspaces().flat_map(|set| {
                set.filters
                    .iter()
                    .flat_map(|f| f.manual.iter())
                    .chain(&set.nsa)
                    .chain(set.sources.iter().map(|s| &s.path))
                    .cloned()
                    .chain(set.coverage.protected(cx))
            }))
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

fn measurement_name(path: &str, tech: Option<Technology>) -> String {
    let name = filename(path);
    if !engine::is_sqc(path) {
        return name;
    }
    let scanner = match tech {
        Some(Technology::Sa | Technology::Nsa) => "5G NR",
        Some(Technology::Gsm) => "GSM",
        _ => "LTE",
    };
    format!("{scanner} · {name}")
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

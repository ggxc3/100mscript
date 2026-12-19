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
mod render;
mod results;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;
use controls::*;
pub use render::setup;

type Cx<'a> = Context<'a, Desktop>;
type Field = Entity<InputState>;
type Choice = Entity<SelectState<SearchableVec<String>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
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

#[derive(Default)]
struct FilterSelection {
    manual: Vec<String>,
    disable_auto: bool,
    manual_off: bool,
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
struct Job {
    stop: engine::Cancellation,
    start: Instant,
    phase: &'static str,
    percent: usize,
    steps: Vec<Step>,
}
struct Finished {
    task: Mode,
    route: Option<coverage::RouteInputs>,
    sources: Vec<String>,
    map: Option<map::Plot>,
    map_inputs: map::Inputs,
    map_version: Option<map::Version>,
    settings: String,
    used_filters: bool,
    steps: Vec<Step>,
    summary: Summary,
    seconds: f64,
    intervals: usize,
    segmented: bool,
}
pub struct Desktop {
    focus: FocusHandle,
    focus_page: bool,
    page: Page,
    previous: Page,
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
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        // The last focused editor may disappear when navigating between
        // screens. Keep application shortcuts active in that case as well.
        cx.on_focus_lost(window, |app, w, cx| app.focus.focus(w, cx))
            .detach();
        let mut this = Self {
            focus,
            focus_page: false,
            page: Page::Files,
            previous: Page::Files,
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
        this.log(format!(
            "100mscript {}  ·  {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        ));
        this.refresh_filters();
        if !inputs.is_empty() {
            this.add(List::Main, inputs, window, cx);
        }
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            weak.update(cx, |app, cx| {
                if app.locked() {
                    app.flash("Počkaj na dokončenie spracovania.", cx);
                    false
                } else {
                    true
                }
            })
            .unwrap_or(true)
        });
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
        self.calendar = None;
        if matches!(
            self.page,
            Page::Files | Page::Time | Page::Mapping | Page::Filters
        ) {
            self.previous = self.page;
        }
        self.focus_page = true;
        if from == Page::Map && page != Page::Map {
            self.clear_map_inputs();
        }
        self.page = page;
        if page == Page::Map && from != Page::Map {
            self.open_map(from, cx);
        }
        cx.notify();
    }
    fn change(&mut self, cx: &mut Cx) {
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
    fn current_outputs(&self) -> &[Field; 2] {
        &self.form.output[self.task as usize]
    }
    fn mode(&self) -> &'static str {
        ["segments", "center", "original"][self.zone]
    }
    fn output_labels(&self) -> [&'static str; 2] {
        if self.frequency() {
            ["5G", "LTE"]
        } else if self.task == Mode::Points {
            ["Stanovištia", "Štatistiky"]
        } else {
            ["Zóny", "Štatistiky"]
        }
    }
    fn paths(&self, cx: &App) -> [String; 2] {
        let mut c = Config {
            mode: Some(self.task),
            file_path: self
                .sources
                .first()
                .map_or_else(String::new, |s| s.path.clone()),
            frequency_mode_enabled: self.frequency(),
            mobile_mode_enabled: self.mobile && self.task == Mode::Zones,
            ..Default::default()
        };
        c.coverage.technology = self.coverage.technology;
        if c.file_path.is_empty() {
            c.file_path = "merania.csv".into()
        }
        let mut paths = engine::outputs(&c);
        for (path, field) in paths.iter_mut().zip(self.current_outputs()) {
            let v = value(field, cx);
            if !v.is_empty() {
                *path = v;
            }
        }
        paths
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
                if interval.fields.contains(&f) {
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

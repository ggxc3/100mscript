//! Narrow WASI boundary. File handles, progress and byte slices never cross
//! the network. A completed calculation remains in its own worker until closed.
use crate::{desktop, spatial};
use anyhow::{Context, Result, bail, ensure};
use measurements::*;
use serde_json::{Value, json};
use std::cell::RefCell;

#[link(wasm_import_module = "browser")]
unsafe extern "C" {
    fn receive(kind: u32, data: *const u8, size: usize);
}
fn emit(kind: u32, bytes: &[u8]) {
    // receive copies the bytes synchronously before returning to WASM.
    unsafe { receive(kind, bytes.as_ptr(), bytes.len()) }
}
pub fn points(bytes: &[f64]) {
    unsafe { receive(2, bytes.as_ptr().cast(), std::mem::size_of_val(bytes)) }
}
fn progress(event: Activity) {
    let v = match event {
        Activity::Phase(name, percent) => json!({"phase":name,"percent":percent}),
        Activity::File(name) => json!({"file":name}),
    };
    emit(1, v.to_string().as_bytes());
}
thread_local! {
    static MSG: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ENGINE: RefCell<State> = RefCell::new(State::default());
}
#[unsafe(no_mangle)]
pub extern "C" fn request(size: usize) -> *mut u8 {
    MSG.with_borrow_mut(|v| {
        v.resize(size, 0);
        v.as_mut_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn execute() {
    let result = MSG.with_borrow(|v| -> Result<Value> {
        let q: Value = serde_json::from_slice(v).context("Neplatná požiadavka.")?;
        ENGINE.with_borrow_mut(|s| s.dispatch(&q))
    });
    let packet = match result {
        Ok(value) => json!({"ok":value}),
        Err(e) => json!({"error":format!("{e:#}")}),
    };
    emit(0, packet.to_string().as_bytes());
}
struct Calculation {
    summary: Summary,
    draft: Draft,
    layers: Vec<MapLayer>,
}
#[derive(Default)]
struct State {
    done: Option<Calculation>,
    checked: Option<CheckedMap>,
    grid: Option<(String, String, ReferenceGrid)>,
}
fn schema(s: Schema) -> Value {
    let c = &s.columns;
    json!({
        "schema":s, "legacy":suggest(c), "frequency":suggest_for_technology(c,&s.technology),
        "lte":suggest_coverage(c,Technology::Lte), "5g_sa":suggest_coverage(c,Technology::Sa),
        "5g_nsa":suggest_coverage(c,Technology::Nsa), "gsm":suggest_coverage(c,Technology::Gsm),
    })
}
fn inspect_request(q: &Value, config: &Config, checked: &mut Option<CheckedMap>) -> Result<Value> {
    let inactive: Vec<String> = serde_json::from_value(q["inactive"].clone()).unwrap_or_default();
    *checked = None;
    let review = if q["prepare"] == true {
        let (review, staged) =
            inspect_for_map(config, &inactive, &progress, &Cancellation::default())?;
        *checked = staged;
        review
    } else {
        inspect(config, &inactive, &progress, &Cancellation::default())?.0
    };
    let networks = review
        .networks
        .iter()
        .map(|(&(a, b), &count)| json!([a, b, count]))
        .collect::<Vec<_>>();
    Ok(json!({
        "needsConfirmation":review.needs_confirmation(),"read":review.read,
        "sites":review.sites,"assignments":review.assignments,"networks":networks,
        "unassigned":review.unassigned,"examples":review.examples,"suggestions":review.suggestions,
        "sourceRows":review.source_rows,"issues":review.issues.values().collect::<Vec<_>>(),
        "diagnostics":review.diagnostics,"excluded":review.excluded,"corrected":review.corrected_mnc,
        "blocked":review.blocked,"filters":review.active_filters,"prepared":checked.is_some(),
    }))
}
impl State {
    fn dispatch(&mut self, q: &Value) -> Result<Value> {
        let cmd = q["cmd"].as_str().context("Chýba operácia.")?;
        let path = q["path"].as_str().unwrap_or_default();
        let config = || -> Result<Config> { Ok(serde_json::from_value(q["config"].clone())?) };
        let done = || self.done.as_ref().context("Najskôr spustite výpočet.");
        let stop = Cancellation::default();
        match cmd {
            "preview" => {
                let list = if is_sqc(path) {
                    preview_sqc(path)?
                } else {
                    vec![preview_as(
                        path,
                        serde_json::from_value(q["encoding"].clone()).unwrap_or_default(),
                    )?]
                };
                Ok(Value::Array(list.into_iter().map(schema).collect()))
            }
            "gridHeader" => {
                check_grid_header(path)?;
                Ok(Value::Null)
            }
            "filter" => Ok(serde_json::to_value(inspect_filter(path)?)?),
            "interval" => Ok(json!(interval_fields(
                q["time"].as_i64().context("Chýba čas.")?
            )?)),
            "validateTime" => {
                let window: TimeWindow = serde_json::from_value(q["window"].clone())?;
                window.validate()?;
                Ok(Value::Null)
            }
            "inspect" => inspect_request(q, &config()?, &mut self.checked),
            "observations" => spatial::observations(q),
            "grid" => spatial::grid(q, &mut self.grid),
            "calculate" => {
                let c = config()?;
                let checked = self.checked.take();
                let (summary, layers, draft) = if q["protocol"] == true {
                    calculate_protocol_with_map(&c, &progress, &stop)?
                } else if q["prepared"] == true {
                    checked
                        .context("Skontrolujte znova vstupy.")?
                        .calculate(&c, &progress, &stop)?
                } else {
                    calculate_with_map(&c, &progress, &stop)?
                };
                let headers = draft.csv_headers()?;
                let choices = headers.map(|h| {
                    json!({
                        "simple":h.columns(CoverageExport::Operators),
                        "extended":h.columns(CoverageExport::Both),
                    })
                });
                let paths = draft.destinations(&c);
                let plots = layers
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| !l.points.is_empty())
                    .map(|(i, l)| {
                        // A fit-to-all operation needs four numbers per layer, not
                        // a copy of every point of all networks in JavaScript.
                        let first=&l.points[0];
                        let mut rect=[first.east,first.north,first.east,first.north];
                        for p in &l.points[1..] {
                            rect[0]=rect[0].min(p.east);
                            rect[1]=rect[1].min(p.north);
                            rect[2]=rect[2].max(p.east);
                            rect[3]=rect[3].max(p.north);
                        }
                        json!({"id":i,"extent":rect,"technology":l.technology,"mcc":l.mcc,"mnc":l.mnc,
                                     "combined":l.combined(),"size":l.points.len()})
                    })
                    .collect::<Vec<_>>();
                let result = json!({"summary":summary,"rows":summary.workbook_rows,"signals":summary.signal_columns,
                    "layers":plots,"paths":paths,"headers":choices});
                self.done = Some(Calculation {
                    summary,
                    layers,
                    draft,
                });
                Ok(result)
            }
            "layer" | "detail" => {
                let r = done()?;
                let layer = r
                    .layers
                    .get(q["index"].as_u64().context("Vyberte sieť.")? as usize)
                    .context("Neznáma vrstva mapy.")?;
                if cmd == "detail" {
                    spatial::detail(q, layer, &r.summary)
                } else {
                    spatial::layer(layer, r.draft.config())
                }
            }
            "export" => {
                let d = &done()?.draft;
                let mut c = d.config().clone();
                if let Some(v) = q.get("scope") {
                    c.coverage_export = serde_json::from_value(v.clone())?
                }
                if let Some(v) = q.get("columns") {
                    c.output_columns = serde_json::from_value(v.clone())?
                }
                if d.protocol_only() {
                    c.coverage.workbook_path = "/out/protokol.xlsx".to_owned()
                } else if c.task() == Mode::Frequencies {
                    c.frequency_5g_output_path = "/out/5g.csv".to_owned();
                    c.frequency_lte_output_path = "/out/lte.csv".to_owned();
                } else {
                    c.output_zones_file_path = "/out/zones.csv".to_owned();
                    c.output_stats_file_path = "/out/stats.csv".to_owned();
                }
                let paths = d.destinations(&c);
                ensure!(
                    paths.iter().all(|p| p.starts_with("/out/")),
                    "Neplatný výstupný priečinok."
                );
                d.save(&c, &paths, &[], &stop)?;
                Ok(json!({"files":paths}))
            }
            "pdf" => {
                let c = done()?;
                let buf = desktop::from_browser(c.draft.config(), &c.summary, q, &progress)?;
                ensure!(buf.starts_with(b"%PDF-"), "Nepodarilo sa uložiť PDF.");
                std::fs::write("/out/protokol.pdf", buf)?;
                Ok(json!({"files":["/out/protokol.pdf"]}))
            }
            _ => bail!("Neznámy príkaz."),
        }
    }
}

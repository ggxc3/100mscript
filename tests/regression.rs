//! Public-API regression tests use disposable workspaces without external filter sets.
use measurements::{
    Config, CustomOperator, Encoding, FrequencyInput, Summary, TimeWindow, existing_outputs,
    outputs, preview, preview_as, run, suggest, validate_mapping,
};
use std::{collections::HashMap, fs, path::Path, sync::Mutex};
use tempfile::{TempDir, tempdir};

const HEADER: &str = "Latitude;Longitude;MCC;MNC;PCI;EARFCN;RSRP";
const ROW: &str = "48.14;17.10;231;1;10;50;-90";
const LTE: &str = "Latitude;Longitude;MCC;MNC;PCI;EARFCN;RSRP;Frequency";
const NR: &str = "Lat;Lon;MCC;MNC;PCI;NR-ARFCN;SSS-RSRP;SSRef";

fn put(dir: &TempDir, name: &str, data: impl AsRef<[u8]>) -> String {
    let path = dir.path().join(name);
    fs::write(&path, data).unwrap();
    path.to_str().unwrap().into()
}
fn config(dir: &TempDir, csv: &str) -> Config {
    Config {
        file_path: put(dir, "merania.csv", csv),
        filter_paths: Some(vec![]),
        ..Default::default()
    }
}
fn source(path: &str, tech: &str) -> FrequencyInput {
    FrequencyInput {
        file_path: path.into(),
        technology: tech.into(),
        frequency_column: if tech == "lte" { "Frequency" } else { "SSRef" }.into(),
        ..Default::default()
    }
}
fn frequency(dir: &TempDir, csv: &str) -> Config {
    let mut c = config(dir, csv);
    c.frequency_mode_enabled = true;
    c.frequency_inputs = vec![source(&c.file_path, "lte")];
    c
}
fn process(c: &Config) -> Summary {
    let events = Mutex::new(vec![]);
    let s = run(c, &|_, n| events.lock().unwrap().push(n)).unwrap();
    let events = events.into_inner().unwrap();
    assert!(events.is_sorted() && events.first() == Some(&0) && events.last() == Some(&100));
    s
}
fn failure(c: &Config, text: &str) {
    let e = run(c, &|_, _| {}).unwrap_err();
    assert!(format!("{e:#}").contains(text), "expected {text} in {e:#}");
}
type Record = HashMap<String, String>;
fn read(path: &str) -> Vec<Record> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(path)
        .unwrap();
    let header = reader.headers().unwrap().clone();
    reader
        .records()
        .map(|r| {
            let r = r.unwrap();
            header
                .iter()
                .zip(r.iter())
                .map(|(k, v)| (k.into(), v.into()))
                .collect()
        })
        .collect()
}
fn contents(path: &str) -> String {
    fs::read_to_string(path).unwrap()
}

#[path = "common/coverage.rs"]
mod coverage;
#[path = "common/csv_input.rs"]
mod csv_input;
#[path = "common/exports.rs"]
mod exports;
#[path = "common/frequency.rs"]
mod frequencies;
#[path = "common/mobile.rs"]
mod mobile;
#[path = "common/observations.rs"]
mod observations;
#[path = "common/overview.rs"]
mod overview;
#[path = "common/romes.rs"]
mod romes;
#[path = "common/sqc.rs"]
mod sqc;
#[path = "common/standard.rs"]
mod standard;

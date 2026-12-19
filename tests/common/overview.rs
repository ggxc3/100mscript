use super::*;
use measurements::{Cancellation, MapLayer, Reading, run_with_map};

fn mapped(c: &Config) -> (Summary, Vec<MapLayer>) {
    run_with_map(c, &|_, _| {}, &Cancellation::default()).unwrap()
}

fn check_standard(summary: &Summary, layers: &[MapLayer]) {
    assert_eq!(layers.len(), summary.operator_stats.len());
    let mut exports = HashMap::new();
    for row in read(&summary.zones_file) {
        let key = ["MCC", "MNC", "Latitude", "Longitude", "RSRP"].map(|k| row[k].clone());
        *exports.entry(key).or_insert(0usize) += 1;
    }
    let mut generated = 0;
    for layer in layers {
        assert!(layer.technology.is_none());
        let stats = summary
            .operator_stats
            .iter()
            .find(|r| r.mcc == layer.mcc && r.mnc == layer.mnc)
            .unwrap();
        let mut passed = 0;
        assert!(
            layer
                .points
                .windows(2)
                .all(|pair| pair[0].cell < pair[1].cell)
        );
        for marker in &layer.points {
            let (lat, lon) = marker.coordinates();
            let level = match marker.reading {
                Reading::Signal { rsrp, good, .. } => {
                    passed += usize::from(good);
                    format!("{rsrp:.2}")
                }
                Reading::Generated => {
                    generated += 1;
                    "-174".into()
                }
                _ => panic!("unexpected frequency marker"),
            };
            let key = [layer.mcc.clone(), layer.mnc.clone(), lat, lon, level];
            let count = exports
                .get_mut(&key)
                .expect("map point missing from zones export");
            *count -= 1;
        }
        assert_eq!(
            (passed, layer.points.len() - passed),
            (stats.good, stats.bad)
        );
    }
    assert!(exports.values().all(|n| *n == 0));
    assert_eq!(generated, summary.generated_rows);
}

#[derive(Default)]
struct Channels {
    total: usize,
    center: usize,
    wide: usize,
    best: Option<f64>,
}

fn check_frequencies(summary: &Summary, layers: &[MapLayer]) {
    for (tech, path, power) in [
        ("5g", &summary.frequency_5g_file, "SSS-RSRP"),
        ("lte", &summary.frequency_lte_file, "RSRP"),
    ] {
        let mut expected = HashMap::<_, Channels>::new();
        for row in read(path) {
            let key =
                ["MCC", "MNC", "Usek", "Usek_latitude", "Usek_longitude"].map(|k| row[k].clone());
            let item = expected.entry(key).or_default();
            item.total += 1;
            item.center += usize::from(row["Operator_sedi"] == "yes");
            item.wide += usize::from(row["Operator_sedi_BW"] == "yes");
            let value = row[power].replace(',', ".").parse::<f64>().unwrap();
            item.best = Some(item.best.map_or(value, |x| x.max(value)));
        }
        for layer in layers.iter().filter(|l| l.technology == Some(tech)) {
            for marker in &layer.points {
                let (lat, lon) = marker.coordinates();
                let key = [
                    layer.mcc.clone(),
                    layer.mnc.clone(),
                    format!("segment_{}", marker.cell.0),
                    lat,
                    lon,
                ];
                let item = expected
                    .remove(&key)
                    .expect("channel location missing from export");
                let channels = &layer.channels[&marker.cell];
                assert_eq!(channels.len(), item.total);
                assert!(channels.iter().all(|c| c.hz > 0. && c.samples > 0));
                assert_eq!(
                    channels.iter().map(|c| c.samples).sum::<usize>(),
                    marker.detail.samples
                );
                assert_eq!(channels.iter().filter(|c| c.matching).count(), item.center);
                assert_eq!(channels.iter().filter(|c| c.matching_bw).count(), item.wide);
                assert_eq!(
                    marker.reading,
                    Reading::Frequencies {
                        strongest: item.best.unwrap(),
                        channels: item.total,
                        matching: item.center,
                        matching_bw: item.wide,
                    }
                );
            }
        }
        assert!(expected.is_empty());
    }
}

#[test]
fn standard_layers_match_exported_measurements_and_generated_rows() {
    let dir = tempdir().unwrap();
    let mut c = config(
        &dir,
        &format!("{HEADER}\n{ROW}\n48.14;17.10;231;1;10;50;-86\n48.14;17.104;231;2;11;50;-123"),
    );
    c.include_empty_zones = true;
    c.add_custom_operators = true;
    c.custom_operators = vec![CustomOperator {
        mcc: "231".into(),
        mnc: "6".into(),
        pci: "1".into(),
    }];
    for mode in ["segments", "center"] {
        c.zone_mode = mode.to_owned();
        let (s, layers) = mapped(&c);
        assert!(s.generated_rows > 0);
        assert_eq!(layers.len(), 3);
        check_standard(&s, &layers);
        assert!(
            layers[2]
                .points
                .iter()
                .all(|m| m.reading == Reading::Generated)
        );
    }
}

#[test]
fn original_grid_uses_the_winning_measurements_position() {
    let dir = tempdir().unwrap();
    let mut c = config(
        &dir,
        &format!("{HEADER}\n{ROW}\n48.140001;17.100001;231;1;17;50;-65"),
    );
    c.zone_mode = "original".into();
    let (s, layers) = mapped(&c);
    assert_eq!(s.unique_zones, 1);
    let point = &layers[0].points[0];
    assert_eq!(
        point.coordinates(),
        ("48.140001".into(), "17.100001".into())
    );
    assert_eq!(
        point.reading,
        Reading::Signal {
            rsrp: -65.,
            sinr: None,
            good: true
        }
    );
}

#[test]
fn map_preserves_partial_bandwidth_matches_and_combines_channels() {
    let dir = tempdir().unwrap();
    let mut c = frequency(
        &dir,
        &format!("{LTE}\n{ROW};806000000\n{ROW};809000000\n48.14;17.10;231;1;2;50;-71;809000000"),
    );
    c.frequency_lte_bv_mhz = 2.;
    c.filter_paths = Some(vec![put(
        &dir,
        "band.txt",
        r#""MNC"=1; ("Frequency"=803000000-810000000)"#,
    )]);
    let (s, layers) = mapped(&c);
    assert_eq!(s.exported_rows, 2);
    assert_eq!(layers[0].points.len(), 1);
    assert_eq!(
        layers[0].points[0].reading,
        Reading::Frequencies {
            strongest: -71.,
            channels: 2,
            matching: 2,
            matching_bw: 1,
        }
    );
    check_frequencies(&s, &layers);
}

#[test]
fn empty_measurements_and_excluded_segments_do_not_appear_on_the_map() {
    let dir = tempdir().unwrap();
    let mut c = config(
        &dir,
        &format!(
            "{HEADER};Date;Time\n{ROW};10.09.2026;14:00:00\n48.14;17.104;231;2;11;50;-123;10.09.2026;14:01:00"
        ),
    );
    c.time_windows = vec![TimeWindow {
        start: "10.09.2026 14:00:00".into(),
        end: "10.09.2026 14:00:05".into(),
    }];
    let (s, layers) = mapped(&c);
    assert_eq!(s.excluded_measurements, 1);
    assert_eq!(layers.len(), 1);
    assert_ne!(layers[0].points[0].cell.0, 0);
    c.time_windows[0].end = "10.09.2026 14:02:00".into();
    let (s, layers) = mapped(&c);
    assert_eq!(s.exported_rows, 0);
    assert!(layers.is_empty());
}

#[test]
#[ignore = "requires local data/2100 and data/real_test"]
fn local_desktop_map_matches_real_exports() {
    let dir = tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    let file = |name| dir.path().join(name).to_str().unwrap().to_owned();
    let mut c = Config {
        file_path: root.join("real_test/LTE_D1.csv").to_str().unwrap().into(),
        include_empty_zones: true,
        output_zones_file_path: file("zones.csv"),
        output_stats_file_path: file("stats.csv"),
        ..Default::default()
    };
    let (s, layers) = mapped(&c);
    check_standard(&s, &layers);
    eprintln!("{} standard layers, {} rows", layers.len(), s.exported_rows);
    let mut paths: Vec<_> = fs::read_dir(root.join("2100"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|s| s.eq_ignore_ascii_case("csv")))
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 2);
    for path in paths
        .iter()
        .map(|p| p.to_str().unwrap())
        .chain([c.file_path.as_str()])
    {
        let schema = measurements::preview(path).unwrap();
        let total = fs::read(path)
            .unwrap()
            .split(|&b| b == b'\n')
            .skip(schema.header_line + 1)
            .filter(|line| !line.trim_ascii().is_empty())
            .count();
        let obs = measurements::read_observations(
            &measurements::MapInput {
                path: path.to_owned(),
                ..Default::default()
            },
            &Cancellation::default(),
        )
        .unwrap();
        assert_eq!(total, obs.points.len() + obs.skipped_gps);
        assert!(!obs.points.is_empty());
        assert!(obs.points.windows(2).all(|p| p[0].row < p[1].row));
        eprintln!(
            "{} displayed, {} with missing GPS",
            obs.points.len(),
            obs.skipped_gps
        );
    }
    c.frequency_inputs = paths
        .iter()
        .map(|p| {
            let path = p.to_str().unwrap();
            source(path, if path.contains("5G NR") { "5g" } else { "lte" })
        })
        .collect();
    c.frequency_mode_enabled = true;
    c.frequency_lte_bv_mhz = 2.5;
    c.frequency_5g_bv_mhz = 5.;
    c.frequency_5g_output_path = file("5g.csv");
    c.frequency_lte_output_path = file("lte.csv");
    c.include_empty_zones = false;
    let (s, layers) = mapped(&c);
    assert_eq!(s.exported_rows, 3072);
    check_frequencies(&s, &layers);
    eprintln!(
        "{} frequency layers, {} rows",
        layers.len(),
        s.exported_rows
    );
}

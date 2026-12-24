use super::*;
use measurements::{
    Cancellation, MapInput, Mode, SqcStream, Technology, preview_for, preview_sqc,
    read_observations,
};
use std::process::Command;

fn sample(dir: &TempDir) -> Config {
    Config {
        file_path: put(dir, "meranie.SQC", romes::recording()),
        filter_paths: Some(vec![]),
        ..Default::default()
    }
}

#[test]
fn preview_and_map_keep_distinct_scanners_time_pci_levels_and_position() {
    let dir = tempdir().unwrap();
    let c = sample(&dir);
    let schemas = preview_sqc(&c.file_path).unwrap();
    assert_eq!(schemas.len(), 2);
    assert_eq!(schemas[0].technology, "lte");
    assert_eq!(schemas[1].technology, "5g");
    assert_eq!(schemas[1].sample_date.as_deref(), Some("16.02.2026"));
    assert!(schemas[0].columns.iter().any(|name| name == "5G NR"));
    assert!(!schemas[1].columns.iter().any(|name| name == "5G NR"));
    assert!(preview_for(&c.file_path, Encoding::Auto, Technology::Gsm).is_err());
    let observe = |tech| {
        read_observations(
            &MapInput {
                path: c.file_path.clone(),
                technology: Some(tech),
                ..Default::default()
            },
            &Cancellation::default(),
        )
        .unwrap()
        .points
    };
    let lte = observe(Technology::Lte);
    let nr = observe(Technology::Nsa);
    assert_eq!((lte[0].row, nr[0].row), (1, 1));
    assert_eq!((lte.len(), nr.len()), (2, 2));
    assert_eq!(lte[0].network, Some((231, 1)));
    assert_eq!(nr[0].network, Some((231, 1)));
    assert_eq!(lte[0].pci, Some(11));
    assert_eq!(nr[0].pci, Some(12));
    assert_eq!(lte[0].frequency, Some(806_000_000.));
    assert_eq!(nr[0].frequency, Some(2_120_000_000.));
    assert_eq!(lte[0].sinr, Some(7.4));
    assert_eq!(lte[1].power, lte[0].power);
    assert_eq!(nr[0].power, Some(-90.08));
    assert_eq!(nr[0].sinr, Some(5.08));
    assert_eq!(lte[1].longitude, 17.10095);
    assert_eq!(nr[1].longitude, 17.10075); // the fix stamped 150 ms follows this scan
    assert_eq!(nr[0].time.unwrap() - lte[0].time.unwrap(), 1);
    assert_eq!(
        measurements::local_fields(lte[0].time.unwrap()).unwrap(),
        ["16.02.2026", "08:00:01.010"]
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn individual_scanners_support_an_explicit_nsa_pair_and_auto_detect_on_map() {
    let dir = tempdir().unwrap();
    let nr = put(&dir, "nr.sqc", romes::single_scanner(true));
    let lte = put(&dir, "lte.sqc", romes::single_scanner(false));
    for (path, name, wrong, pci) in [
        (&nr, "5g", Technology::Lte, 12),
        (&lte, "lte", Technology::Sa, 11),
    ] {
        assert_eq!(preview_sqc(path).unwrap().len(), 1);
        assert_eq!(measurements::preview(path).unwrap().technology, name);
        assert!(preview_for(path, Encoding::Auto, wrong).is_err());
        let data = read_observations(
            &MapInput {
                path: path.clone(),
                ..Default::default()
            },
            &Cancellation::default(),
        )
        .unwrap();
        assert_eq!(data.points.len(), 1);
        assert_eq!(data.points[0].pci, Some(pci));
    }
    let mut job = Config {
        mode: Some(Mode::Coverage),
        file_path: nr,
        filter_paths: Some(vec![]),
        ..Default::default()
    };
    job.coverage.technology = Technology::Nsa;
    failure(&job, "chýba skener LTE");
    job.coverage.lte.input_file_paths.push(lte);
    let result = process(&job);
    assert!(
        read(&result.zones_file)
            .iter()
            .any(|r| r["MNC"] == "1" && r["Outside"] == "yes")
    );
}

#[test]
fn autumn_clock_change_preserves_the_original_sqc_instant_on_map_and_in_time_cuts() {
    let dir = tempdir().unwrap();
    let make = |hour: u16| {
        let mut data = romes::stream();
        let offset = 768 - 184;
        // The two different UTC hours have the same local time in Bratislava.
        for (i, n) in [2026, 10, 0, 25, hour, 0, 0, 900].into_iter().enumerate() {
            data[offset + i * 2..offset + i * 2 + 2].copy_from_slice(&n.to_le_bytes());
        }
        let path = put(
            &dir,
            &format!("h{hour}.sqc"),
            romes::archive(&[("test.rscmd", &data)]),
        );
        let data = read_observations(
            &MapInput {
                path: path.clone(),
                ..Default::default()
            },
            &Cancellation::default(),
        )
        .unwrap();
        (path, data.points[0].time.unwrap())
    };
    let (a, first) = make(0);
    let (b, last) = make(1);
    assert_eq!(last - first, 3_600_000);
    assert_eq!(
        measurements::local_fields(first).unwrap(),
        measurements::local_fields(last).unwrap()
    );
    let moment = measurements::interval_fields(first).unwrap().join(" ");
    assert!(moment.ends_with("+02:00"));
    let c = Config {
        input_file_paths: vec![a, b],
        // A route cut removes the entire shared segment. Here we want to
        // distinguish two timestamps at the very same coordinates.
        zone_mode: "center".into(),
        time_windows: vec![measurements::TimeWindow {
            start: moment.clone(),
            end: moment,
        }],
        filter_paths: Some(vec![]),
        ..Default::default()
    };
    let s = process(&c);
    assert_eq!(s.excluded_measurements, 1);
}

#[test]
fn zones_use_the_selected_scanner_and_can_reuse_lte_for_mobile() {
    let dir = tempdir().unwrap();
    let mut c = sample(&dir);
    let first = process(&c);
    assert!(first.exported_rows > 0);
    let data = read(&first.zones_file);
    assert_eq!(data[0]["EARFCN"], "6300");
    assert_eq!(data[0]["5G NR"], "yes");
    c.sqc_technology = SqcStream::Nr;
    let second = process(&c);
    assert_ne!(first.zones_file, second.zones_file);
    assert_ne!(first.stats_file, second.stats_file);
    assert_eq!(read(&first.zones_file), data);
    let nr = read(&second.zones_file);
    assert_eq!(nr[0]["NR-ARFCN"], "424000");
    assert_eq!(nr[0]["SSS-RSRP"], "-90.05");
    c.mobile_mode_enabled = true;
    c.mobile_require_nr_yes = true;
    let mobile = process(&c);
    assert!(mobile.exported_rows > 0);
    assert_ne!(mobile.zones_file, second.zones_file);
    assert_eq!(fs::read(&c.file_path).unwrap(), romes::recording());
}

#[test]
fn frequency_mode_accepts_both_streams_but_not_double_counting() {
    let dir = tempdir().unwrap();
    let mut c = sample(&dir);
    c.mode = Some(Mode::Frequencies);
    c.frequency_inputs = vec![source(&c.file_path, "lte"), source(&c.file_path, "5g")];
    c.frequency_lte_filter_paths = Some(vec![]);
    c.frequency_5g_filter_paths = Some(vec![]);
    let mut automatic = c.clone();
    automatic.frequency_inputs.clear();
    let auto = process(&automatic);
    let from_both = [
        contents(&auto.frequency_lte_file),
        contents(&auto.frequency_5g_file),
    ];
    let s = process(&c);
    assert_eq!(
        from_both,
        [
            contents(&s.frequency_lte_file),
            contents(&s.frequency_5g_file)
        ]
    );
    assert!(contents(&s.frequency_lte_file).contains("806000000"));
    assert!(contents(&s.frequency_5g_file).contains("2120000000"));
    c.frequency_inputs.push(c.frequency_inputs[0].clone());
    failure(&c, "dvakrát");
    c.output_zones_file_path = c.file_path.clone();
    c.mode = Some(Mode::Zones);
    assert!(run(&c, &|_, _| {}).is_err());
    assert_eq!(fs::read(&c.file_path).unwrap(), romes::recording());
}

#[test]
fn cli_preview_and_nsa_report_read_one_archive_in_place() {
    let dir = tempdir().unwrap();
    let mut c = sample(&dir);
    let binary = env!("CARGO_BIN_EXE_measure");
    let inspect = Command::new(binary)
        .arg("--preview")
        .arg(&c.file_path)
        .output()
        .unwrap();
    assert!(inspect.status.success());
    assert_eq!(
        String::from_utf8(inspect.stdout).unwrap().lines().count(),
        2
    );
    c.mode = Some(Mode::Coverage);
    c.coverage.technology = Technology::Nsa;
    let path = put(&dir, "job.json", serde_json::to_vec(&c).unwrap());
    let result = Command::new(binary).arg(path).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let out: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let data = read(out["zones_file"].as_str().unwrap());
    assert!(
        data.iter()
            .any(|r| r["MNC"] == "1" && r["Outside"] == "yes")
    );
    assert!(!dir.path().join("test.RSCMD").exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 4);
}

#[test]
fn missing_lte_confirmation_is_explained_for_the_affected_network_in_nsa_only() {
    let dir = tempdir().unwrap();
    let mut c = sample(&dir);
    c.mode = Some(Mode::Coverage);
    c.coverage.technology = Technology::Nsa;
    c.mobile_time_tolerance_ms = 100;
    let review = |c: &Config| {
        measurements::inspect(c, &[], &|_| {}, &Cancellation::default())
            .unwrap()
            .0
            .diagnostics
    };
    let warned = |d: &measurements::Diagnostics| {
        d.warnings
            .iter()
            .any(|w| w.contains("231/1") && w.contains("LTE"))
    };
    assert!(!warned(&review(&c)));
    c.mobile_time_tolerance_ms = 0;
    assert!(warned(&review(&c)));
    c.mobile_time_tolerance_ms = 100;
    for flag in [0, 255] {
        let data = romes::stream_with_lte_flag(flag);
        fs::write(&c.file_path, romes::archive(&[("test.RSCMD", &data)])).unwrap();
        let d = review(&c);
        assert!(warned(&d));
        assert!(d.warnings.iter().any(|w| w.contains("±100 ms")));
        if flag == 255 {
            assert!(
                d.examples
                    .iter()
                    .any(|e| e.contains("LTE ·") && e.contains("príznak NR"))
            );
        }
        let result = process(&c);
        assert!(warned(result.diagnostics.as_ref().unwrap()));
        assert!(
            !read(&result.zones_file)
                .iter()
                .any(|r| r["Outside"] == "yes")
        );
        c.coverage.technology = Technology::Sa;
        assert!(!warned(&review(&c)));
        c.coverage.technology = Technology::Nsa;
    }
}

#[test]
fn nr_beam_signal_pairs_remain_separately_selectable() {
    let dir = tempdir().unwrap();
    let c = sample(&dir);
    for (prefix, code) in [
        ("PSS", 4),
        ("SSS", 5),
        ("DM_RS", 6),
        ("PBCH", 7),
        ("SS_PBCH", 8),
        ("SSS_PBCH", 9),
    ] {
        let input = MapInput {
            path: c.file_path.clone(),
            technology: Some(Technology::Sa),
            names: HashMap::from([
                ("rsrp".to_owned(), format!("{prefix}-RSRP")),
                ("sinr".to_owned(), format!("{prefix}-SINR")),
            ]),
            ..Default::default()
        };
        let data = read_observations(&input, &Cancellation::default()).unwrap();
        assert_eq!(data.power_column, format!("{prefix}-RSRP"));
        for point in data.points {
            assert_eq!(point.power, Some((-9000 - code) as f32 / 100.));
            assert_eq!(point.sinr, Some((500 + code) as f32 / 100.));
        }
    }
}

#[test]
fn cancelling_after_reading_sqc_packets_preserves_both_old_outputs() {
    let dir = tempdir().unwrap();
    let mut c = sample(&dir);
    c.output_zones_file_path = put(&dir, "zones.csv", "zones before");
    c.output_stats_file_path = put(&dir, "stats.csv", "stats before");
    let stop = Cancellation::default();
    let result = measurements::run_cancellable(
        &c,
        &|_, n| {
            if n > 0 && n < 25 {
                stop.cancel();
            }
        },
        &stop,
    );
    assert!(result.is_err() && stop.is_cancelled());
    assert_eq!(contents(&c.output_zones_file_path), "zones before");
    assert_eq!(contents(&c.output_stats_file_path), "stats before");
    assert_eq!(fs::read(&c.file_path).unwrap(), romes::recording());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
}

#[test]
fn malformed_and_unsupported_archives_never_publish_partial_results() {
    let dir = tempdir().unwrap();
    let mut c = sample(&dir);
    c.output_zones_file_path = put(&dir, "keep.csv", "old");
    let data = romes::stream();
    let mut damaged = data.clone();
    damaged[768 + 4..768 + 8].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut version = data.clone();
    version[12] ^= 1;
    let mut counts = data.clone();
    let scan = 768 + 384 + 384 + 192;
    counts[scan + 80..scan + 84].copy_from_slice(&u32::MAX.to_le_bytes());
    for input in [
        b"no zip".to_vec(),
        romes::archive(&[("a.sqz", b"")]),
        romes::archive(&[("a.rscmd", &data), ("b.rscmd", &data)]),
        romes::archive(&[("a.rscmd", &damaged)]),
        romes::archive(&[("a.rscmd", &version)]),
        romes::archive(&[("a.rscmd", &counts)]),
        romes::archive(&[("a.rscmd", &data[..data.len() - 1])]),
    ] {
        fs::write(&c.file_path, &input).unwrap();
        assert!(run(&c, &|_, _| {}).is_err());
        assert_eq!(contents(&c.output_zones_file_path), "old");
        assert_eq!(fs::read(&c.file_path).unwrap(), input);
    }
}

#[test]
fn export_columns_are_independent_for_both_sqc_scanners_and_reversible() {
    let dir = tempdir().unwrap();
    let mut c = sample(&dir);
    c.mode = Some(Mode::Frequencies);
    c.frequency_5g_filter_paths = Some(vec![]);
    c.frequency_lte_filter_paths = Some(vec![]);
    let (initial, _, draft) =
        measurements::calculate_with_map(&c, &|_| {}, &Cancellation::default()).unwrap();
    let headers = draft.csv_headers().unwrap();
    assert!(
        headers[0]
            .columns(Default::default())
            .iter()
            .any(|s| s == "SSRef")
    );
    let stop = || Cancellation::default();
    let save = |c: &Config| draft.save(c, &draft.destinations(c), &[], &stop());
    c.output_columns.frequencies_5g = Some(vec!["SSRef".into(), "PCI".into()]);
    c.output_columns.frequencies_lte = Some(vec!["Frequency".into()]);
    save(&c).unwrap();
    let nr = &initial.frequency_5g_file;
    let lte = &initial.frequency_lte_file;
    assert!(contents(nr).starts_with('\n'));
    assert_eq!(read(nr)[0].len(), 2);
    assert_eq!(read(lte)[0].len(), 1);
    assert!(read(lte)[0].contains_key("Frequency"));
    let files = [contents(nr), contents(lte)];
    c.output_columns.frequencies_lte = Some(vec!["SSRef".into()]);
    assert!(save(&c).is_err());
    failure(&c, "SSRef");
    c.output_columns.frequencies_lte = Some(vec![]);
    failure(&c, "aspoň jeden");
    assert_eq!([contents(nr), contents(lte)], files);
    c.output_columns = Default::default();
    fs::remove_file(&c.file_path).unwrap();
    save(&c).unwrap();
    assert!(read(nr)[0].len() > 10);
    assert!(read(lte)[0].len() > 10);
}

#[test]
fn legacy_zone_projection_preserves_quoted_fields_and_input_order() {
    let dir = tempdir().unwrap();
    let mut c = config(
        &dir,
        &format!("{HEADER};Poznámka\n{ROW};\"Žilina; \"\"test\"\"\""),
    );
    c.output_columns.zones = Some(vec!["Poznámka".into(), "PCI".into()]);
    let s = process(&c);
    assert!(contents(&s.zones_file).starts_with("\nPCI;Poznámka\n"));
    assert_eq!(read(&s.zones_file)[0]["Poznámka"], "Žilina; \"test\"");
    assert_eq!(read(&s.stats_file)[0].len(), 4);
    c.output_columns.zones = Some(vec!["PCI".into(), "PCI".into()]);
    failure(&c, "dvakrát");
    c = sample(&dir);
    c.output_columns.zones = Some(vec!["EARFCN".into(), "MNC".into()]);
    c.output_columns.stats = Some(vec!["MCC".into()]);
    let job = put(&dir, "cli.json", serde_json::to_vec(&c).unwrap());
    let result = Command::new(env!("CARGO_BIN_EXE_measure"))
        .arg(job)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let s: Summary = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(read(&s.zones_file)[0].len(), 2);
    assert_eq!(read(&s.stats_file)[0].len(), 1);
}

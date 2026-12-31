use super::*;

#[test]
fn suffix_and_override_are_independent() {
    let c = Config {
        file_path: "road.csv".into(),
        mobile_mode_enabled: true,
        output_suffix: "test".into(),
        ..Default::default()
    };
    assert_eq!(
        outputs(&c),
        ["road_test_mobile_zones.csv", "road_test_mobile_stats.csv"]
    );
    let c = Config {
        output_suffix: "_mobile".into(),
        output_stats_file_path: "elsewhere.csv".into(),
        ..c
    };
    assert_eq!(outputs(&c), ["road_mobile_zones.csv", "elsewhere.csv"]);
}
#[test]
fn both_modes_protect_each_input_and_each_destination() {
    let d = tempdir().unwrap();
    let data = format!("{LTE}\n{ROW};790000000");
    for freq in [false, true] {
        let c = if freq {
            frequency(&d, &data)
        } else {
            config(&d, &data)
        };
        let other = put(&d, "another.csv", &data);
        let target = put(&d, "previous.csv", "previous");
        let alias = d.path().join(if freq { "a.csv" } else { "b.csv" });
        fs::hard_link(&c.file_path, &alias).unwrap();
        for dest in [&c.file_path, &other, alias.to_str().unwrap(), &target] {
            let mut cfg = c.clone();
            cfg.input_file_paths = vec![c.file_path.clone(), other.clone()];
            cfg.frequency_inputs.push(source(&other, "lte"));
            cfg.frequency_lte_output_path = dest.to_string();
            cfg.output_stats_file_path = dest.to_string();
            cfg.frequency_5g_output_path = target.clone();
            cfg.output_zones_file_path = target.clone();
            assert!(existing_outputs(&cfg).is_err());
            assert!(run(&cfg, &|_, _| {}).is_err());
            assert_eq!(contents(&c.file_path), data);
            assert_eq!(contents(&other), data);
            assert_eq!(contents(&target), "previous");
        }
    }
}

#[cfg(unix)]
#[test]
fn symbolic_links_and_directory_aliases_cannot_replace_data() {
    use std::os::unix::fs::symlink;
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{HEADER}\n{ROW}"));
    let alias = d.path().join("link.csv");
    symlink(&c.file_path, &alias).unwrap();
    c.output_zones_file_path = alias.to_str().unwrap().into();
    failure(&c, "bežný súbor");
    let dir = d.path().join("alias");
    symlink(d.path(), &dir).unwrap();
    c.output_zones_file_path = dir.join("x.csv").to_str().unwrap().into();
    c.output_stats_file_path = d.path().join("x.csv").to_str().unwrap().into();
    failure(&c, "rôzne výstupné");
}
#[test]
fn nsa_files_and_filters_cannot_be_destinations() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{HEADER}\n{ROW}"));
    let nsa = put(&d, "device.csv", "UTC;MCC;MNC;NR\n1;231;1;yes");
    let rule = put(&d, "rule.txt", r#""MNC" = 2; "PCI" = 10"#);
    c.mobile_mode_enabled = true;
    c.mobile_nsa_lte_file_paths = vec![nsa.clone()];
    c.filter_paths = Some(vec![rule.clone()]);
    for path in [nsa, rule] {
        c.output_stats_file_path = path;
        failure(&c, "prepísať");
    }
}
#[test]
fn failed_second_export_preserves_both_old_files_and_leaves_no_temps() {
    let d = tempdir().unwrap();
    let mut c = frequency(&d, &format!("{LTE};Operator_sedi\n{ROW};790000000;yes"));
    let nr = put(&d, "nr.csv", format!("{NR}\n{ROW};800000000"));
    c.frequency_inputs.push(source(&nr, "5g"));
    let dest = outputs(&c);
    for p in &dest {
        fs::write(p, "old").unwrap();
    }
    assert_eq!(existing_outputs(&c).unwrap(), dest);
    failure(&c, "Rezervovaný");
    for p in &dest {
        assert_eq!(contents(p), "old");
    }
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 4);
}
#[test]
fn existing_outputs_are_replaced_on_success_only() {
    let d = tempdir().unwrap();
    let c = config(&d, &format!("{HEADER}\n{ROW}"));
    assert!(existing_outputs(&c).unwrap().is_empty());
    let s = process(&c);
    assert_eq!(existing_outputs(&c).unwrap(), outputs(&c));
    fs::write(&s.zones_file, "old").unwrap();
    process(&c);
    assert_ne!(contents(&s.zones_file), "old");
    assert!(Path::new(&s.stats_file).is_file());
}

#[test]
fn null_collections_and_explicitly_disabled_filters_are_understood() {
    let dir = tempdir().unwrap();
    let mut cfg: Config = serde_json::from_str(
        r#"{
        "input_file_paths":null,"encoding_overrides":null,
        "column_mapping":null,"column_mapping_names":null,
        "excluded_original_rows":null,"time_windows":null,
        "frequency_inputs":null,"frequency_column_mappings":null,
        "frequency_lte_filter_paths":[],"frequency_5g_filter_paths":null,
        "mobile_nsa_lte_file_paths":null,"filter_paths":null,"custom_operators":null
    }"#,
    )
    .unwrap();
    assert_eq!(cfg.filter_paths, None);
    assert_eq!(cfg.frequency_lte_filter_paths, Some(vec![]));
    assert_eq!(cfg.zone_size_m, 100.);
    let path = put(&dir, "device.csv", format!("{LTE}\n{ROW};790000000"));
    cfg.input_file_paths.push(path.clone());
    assert_eq!(outputs(&cfg)[0], path.replace(".csv", "_zones.csv"));
    cfg.frequency_inputs = vec![source(&path, "lte")];
    cfg.frequency_mode_enabled = true;
    let [first, second] = outputs(&cfg);
    let s = process(&cfg);
    assert_eq!(first, s.frequency_5g_file);
    assert_eq!(second, s.frequency_lte_file);
    assert_eq!(read(&second)[0]["Operator_sedi"], "yes");
}

#[test]
fn log_export_protects_sources_and_replaces_only_the_requested_log() {
    let dir = tempdir().unwrap();
    let source = put(&dir, "vstup.csv", "merania");
    let alias = dir.path().join("alias.txt");
    fs::hard_link(&source, &alias).unwrap();
    let protected = [source.as_str()];
    assert!(measurements::save_log(&alias, "log", protected).is_err());
    let log = dir.path().join("denník.txt");
    measurements::save_log(&log, "log", protected).unwrap();
    measurements::save_log(&log, "nový log", protected).unwrap();
    assert_eq!(fs::read_to_string(&log).unwrap(), "nový log");
    assert_eq!(contents(&source), "merania");
    assert_eq!(fs::read_to_string(&alias).unwrap(), "merania");
}

#[test]
fn cli_preview_and_protection_of_configuration_file() {
    use std::process::Command;
    let dir = tempdir().unwrap();
    let mut c = config(&dir, &format!("{HEADER};Date;Text\n{ROW};2.3.2026;meranie"));
    let cli = || Command::new(env!("CARGO_BIN_EXE_measure"));
    let preview = cli().args(["--preview", &c.file_path]).output().unwrap();
    assert!(preview.status.success());
    let meta: serde_json::Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert_eq!(meta["sample_date"], "02.03.2026");
    assert_eq!(meta["technology"], "lte");
    assert!(!cli().arg("--preview").output().unwrap().status.success());
    let file = dir.path().join("config.json");
    c.output_stats_file_path = file.to_str().unwrap().into();
    let raw = serde_json::to_string(&c).unwrap();
    fs::write(&file, &raw).unwrap();
    let p = cli().arg(&file).output().unwrap();
    assert!(!p.status.success());
    assert!(String::from_utf8_lossy(&p.stderr).contains("konfiguráciu"));
    assert_eq!(fs::read_to_string(&file).unwrap(), raw);
    assert!(!Path::new(&outputs(&c)[0]).exists());
    c.output_stats_file_path.clear();
    fs::write(&file, serde_json::to_string(&c).unwrap()).unwrap();
    let p = cli().arg(&file).output().unwrap();
    assert!(p.status.success());
    let result: Summary = serde_json::from_slice(&p.stdout).unwrap();
    assert_eq!(read(&result.zones_file)[0]["Text"], "meranie");
    assert!(String::from_utf8_lossy(&p.stderr).contains("100%"));
}

#[test]
fn packaged_examples_run_in_a_fresh_directory() {
    use std::{path::PathBuf, process::Command};
    let temp = tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dest = temp.path().join("examples");
    fs::create_dir(&dest).unwrap();
    for file in [
        "meranie_5g.csv",
        "meranie_lte.csv",
        "zony.json",
        "frekvencie.json",
    ] {
        fs::copy(root.join("examples").join(file), dest.join(file)).unwrap();
    }
    // A previous installation may still contain stale files. Neither
    // missing nor null filter_paths may load even a single TXT implicitly.
    for folder in ["filters", "filtre_5G"] {
        let dir = temp.path().join(folder);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("obsolete.txt"), "invalid legacy rule").unwrap();
    }
    let execute = |filename: &str| {
        let result = Command::new(env!("CARGO_BIN_EXE_measure"))
            .arg(filename)
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        serde_json::from_slice::<Summary>(&result.stdout).unwrap()
    };
    let zones = execute("examples/zony.json");
    assert_eq!(
        (
            zones.unique_zones,
            zones.exported_zones,
            zones.generated_rows
        ),
        (3, 5, 2)
    );
    assert_eq!(
        read(temp.path().join(zones.zones_file).to_str().unwrap()).len(),
        5
    );
    let freq = execute("examples/frekvencie.json");
    assert_eq!((freq.corrected_mnc, freq.exported_rows), (1, 6));
    let lte = read(temp.path().join(freq.frequency_lte_file).to_str().unwrap());
    assert_eq!(lte[0]["Ostatne_PCI"], "31");
    assert_eq!(lte[0]["Operator_sedi_BW"], "yes");
    let mut job: serde_json::Value =
        serde_json::from_slice(&fs::read(dest.join("frekvencie.json")).unwrap()).unwrap();
    let run_with = |job: &mut serde_json::Value, selection: serde_json::Value| {
        job["filter_paths"] = selection;
        fs::write(
            temp.path().join("job.json"),
            serde_json::to_vec(job).unwrap(),
        )
        .unwrap();
        let stats = execute("job.json");
        read(temp.path().join(stats.frequency_lte_file).to_str().unwrap())[0]["Operator_sedi"]
            .clone()
    };
    assert_eq!(run_with(&mut job, serde_json::Value::Null), "yes");
    // A non-matching user rule is effective only on explicit request.
    fs::write(
        temp.path().join("mine.txt"),
        r#""MNC"=6; ("Frequency"=806000000)"#,
    )
    .unwrap();
    assert_eq!(run_with(&mut job, serde_json::json!(["mine.txt"])), "no");
    assert_eq!(run_with(&mut job, serde_json::json!([])), "yes");
}

#[test]
fn cancellation_before_commit_preserves_both_destination_files_at_every_phase() {
    use measurements::{Cancellation, run_cancellable};
    for freq in [false, true] {
        let d = tempdir().unwrap();
        let data = format!("{LTE}\n{ROW};806000000");
        let c = if freq {
            frequency(&d, &data)
        } else {
            config(&d, &data)
        };
        let dest = outputs(&c);
        for path in &dest {
            fs::write(path, "old").unwrap();
        }
        let phases = Mutex::new(vec![]);
        let probe = Cancellation::default();
        let _ = run_cancellable(
            &c,
            &|_, n| {
                phases.lock().unwrap().push(n);
                if n == 99 {
                    assert!(probe.cancel());
                }
            },
            &probe,
        )
        .unwrap_err();
        let phases = phases.into_inner().unwrap();
        assert_eq!(phases.last(), Some(&99));
        for phase in phases {
            let stop = Cancellation::default();
            let handle = stop.clone();
            let error = run_cancellable(
                &c,
                &|_, n| {
                    if n == phase {
                        assert!(handle.cancel());
                    }
                },
                &stop,
            )
            .unwrap_err();
            assert!(stop.is_cancelled() && !stop.is_committing());
            assert!(format!("{error:#}").contains("zrušené"));
            assert!(!stop.cancel());
            for path in &dest {
                assert_eq!(contents(path), "old");
            }
            assert_eq!(fs::read_dir(d.path()).unwrap().count(), 3);
        }
        let stop = Cancellation::default();
        let s = run_cancellable(
            &c,
            &|_, n| {
                if n == 100 {
                    assert!(!stop.cancel());
                }
            },
            &stop,
        )
        .unwrap();
        assert_eq!(s.exported_rows, 1);
        assert!(stop.is_committing() && !stop.is_cancelled());
        for path in &dest {
            assert_ne!(contents(path), "old");
        }
    }
}

#[test]
fn streamed_progress_can_cancel_a_single_csv_before_it_is_fully_loaded() {
    use measurements::{Cancellation, run_cancellable};
    let d = tempdir().unwrap();
    let c = config(
        &d,
        &format!("{HEADER}\n{}", format!("{ROW}\n").repeat(120_000)),
    );
    let stop = Cancellation::default();
    let result = run_cancellable(
        &c,
        &|_, n| {
            assert!(n < 25);
            if n > 0 {
                assert!(stop.cancel());
            }
        },
        &stop,
    );
    assert!(result.is_err() && stop.is_cancelled());
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);
}

#[test]
fn separate_pdf_rechecks_inputs_extensions_cancellation_and_each_overwrite() {
    use measurements::Cancellation;
    let dir = tempdir().unwrap();
    let data = format!("{LTE}\n{ROW};790000000");
    let c = config(&dir, &data);
    let (_, _, draft) =
        measurements::calculate_with_map(&c, &|_| {}, &Cancellation::default()).unwrap();
    let dest = put(&dir, "previous.PDF", "previous");
    let approved = std::slice::from_ref(&dest);
    let bytes = b"%PDF-1.7\n";
    let save = |approved: &[String], extra: &[String], stop: &Cancellation| {
        draft.save_pdf(&dest, bytes, approved, extra, stop)
    };
    let alias = dir.path().join("input.pdf");
    fs::hard_link(&c.file_path, &alias).unwrap();
    assert!(draft.check_pdf(alias.to_str().unwrap(), &[]).is_err());
    assert!(draft.check_pdf(&outputs(&c)[1], &[]).is_err());
    #[cfg(unix)]
    {
        let link = dir.path().join("alias.pdf");
        std::os::unix::fs::symlink(&dest, &link).unwrap();
        assert!(draft.check_pdf(link.to_str().unwrap(), &[]).is_err());
    }
    assert!(draft.check_pdf(&dest, &[]).unwrap());
    assert!(save(&[], &[], &Cancellation::default()).is_err());
    assert!(save(approved, approved, &Cancellation::default()).is_err());
    let cancelled = Cancellation::default();
    cancelled.cancel();
    assert!(save(approved, &[], &cancelled).is_err());
    assert!(
        draft
            .save_pdf(&dest, b"invalid", approved, &[], &Cancellation::default())
            .is_err()
    );
    assert_eq!(contents(&dest), "previous");
    save(approved, &[], &Cancellation::default()).unwrap();
    assert_eq!(fs::read(dest).unwrap(), bytes);
    assert_eq!(contents(&c.file_path), data);
}

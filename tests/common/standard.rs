use super::*;

#[test]
fn processing_zone_exports_again_preserves_all_previous_annotations() {
    let d = tempdir().unwrap();
    let mut c = config(
        &d,
        &format!(
            "{HEADER};Riadky_v_zone;Frekvencie_v_zone;Riadky_v_zone_2\n{ROW};original;old band;earlier"
        ),
    );
    let first = process(&c);
    let r = &read(&first.zones_file)[0];
    assert_eq!(r["Riadky_v_zone"], "1");
    assert_eq!(r["Riadky_v_zone_2"], "earlier");
    assert_eq!(r["Riadky_v_zone_3"], "original");
    assert_eq!(r["Frekvencie_v_zone"], "50 # Meraní: 1");
    assert_eq!(r["Frekvencie_v_zone_2"], "old band");

    c.file_path = first.zones_file;
    let next = process(&c);
    let r = &read(&next.zones_file)[0];
    assert_eq!(r["Riadky_v_zone"], "2");
    assert_eq!(r["Riadky_v_zone_2"], "earlier");
    assert_eq!(r["Riadky_v_zone_3"], "original");
    assert_eq!(r["Riadky_v_zone_4"], "1");
    assert_eq!(r["Frekvencie_v_zone_2"], "old band");
    assert_eq!(r["Frekvencie_v_zone_3"], "50 # Meraní: 1");
    assert_eq!(preview(&next.zones_file).unwrap().columns.len(), 14);
}

#[test]
fn qualifying_average_outranks_stronger_poor_quality_signal() {
    let d = tempdir().unwrap();
    let c = config(
        &d,
        &format!(
            "{HEADER};SINR;Info\n{ROW};3;first\n48.14;17.10;231;1;10;50;-100;1;second\n48.14;17.10;231;1;20;60;-65;-9;stronger"
        ),
    );
    let s = process(&c);
    assert_eq!(
        (s.unique_zones, s.unique_operators, s.total_zone_rows),
        (1, 1, 1)
    );
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["PCI"], "10");
    assert_eq!(rows[0]["RSRP"], "-95.00");
    assert_eq!(rows[0]["SINR"], "2.00");
    assert_eq!(rows[0]["Info"], "first");
    assert_eq!(rows[0]["Riadky_v_zone"], "1,2");
    assert_eq!(rows[0]["Frekvencie_v_zone"], "50 # Meraní: 2");
    assert_eq!(
        contents(&s.stats_file),
        "MNC;MCC;RSRP >= -110 a SINR >= -5;RSRP < -110 alebo SINR < -5\n1;231;1;0\n"
    );
}

#[test]
fn tie_prefers_count_then_lower_channel_and_pci() {
    let d = tempdir().unwrap();
    let rows = [
        (4, 10),
        (15, 12),
        (15, 12),
        (10, 12),
        (10, 12),
        (8, 52),
        (8, 52),
    ];
    let mut text = HEADER.to_owned();
    for (pci, channel) in rows {
        text.push_str(&format!("\n48.14;17.10;231;1;{pci};{channel};-100"));
    }
    let s = process(&config(&d, &text));
    let row = &read(&s.zones_file)[0];
    assert_eq!(row["PCI"], "10");
    assert_eq!(row["EARFCN"], "12");
    assert!(!contents(&s.stats_file).contains("SINR"));
}

#[test]
fn missing_gps_and_non_numeric_signal_are_not_measurements() {
    let d = tempdir().unwrap();
    let mut c = config(
        &d,
        &format!("{HEADER}\n;;231;1;10;50;-90\n48;17;231;1;20;50;NaN\n{ROW}"),
    );
    c.include_empty_zones = true;
    let s = process(&c);
    let rows = read(&s.zones_file);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["Riadky_v_zone"], "3");
    fs::write(&c.file_path, format!("{HEADER}\n;;231;1;10;50;-90")).unwrap();
    let s = process(&c);
    assert_eq!(s.unique_zones, 0);
    assert!(read(&s.zones_file).is_empty());
}

#[test]
fn malformed_gps_is_diagnosed_instead_of_being_placed_on_the_route() {
    let d = tempdir().unwrap();
    for lat in ["abc", "NaN", "-100", "Inf"] {
        let c = config(&d, &format!("{HEADER}\n{lat};17;231;1;10;50;-90"));
        failure(&c, "radnic");
    }
}
#[test]
fn three_zone_modes_preserve_domain_geometry_and_grid_metrics() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{HEADER}\n{ROW}\n48.14;17.12;231;1;10;50;-90"));
    let route = process(&c);
    assert!(route.range_x_m.is_none());
    c.zone_mode = "center".into();
    let center = process(&c);
    let centers = read(&center.zones_file);
    assert_eq!(center.unique_zones, 2);
    assert!(center.coverage_percent.is_some_and(|p| p > 0. && p < 100.));
    c.zone_mode = "original".into();
    let original = process(&c);
    let first = read(&original.zones_file);
    assert_eq!(center.coverage_percent, original.coverage_percent);
    assert!(first.iter().all(|r| r["Latitude"] == "48.14"));
    assert_ne!(centers[0]["Latitude"], first[0]["Latitude"]);
}

#[test]
fn exclusions_respect_supplied_excel_numbers_and_merged_sequence() {
    let d = tempdir().unwrap();
    let mut c = config(
        &d,
        &format!("{HEADER};original_excel_row;UTC\n{ROW};26;2\n{ROW};28;3"),
    );
    c.excluded_original_rows = vec![26];
    assert_eq!(read(&process(&c).zones_file)[0]["Riadky_v_zone"], "28");
    let other = put(&d, "first.csv", format!("{HEADER};UTC\n{ROW};1"));
    c.input_file_paths = vec![c.file_path.clone(), other];
    c.excluded_original_rows = vec![1, 3];
    assert_eq!(read(&process(&c).zones_file)[0]["Riadky_v_zone"], "2");
}

#[test]
fn fills_unmeasured_segments_and_adds_custom_operator_only_once() {
    let d = tempdir().unwrap();
    let mut c = config(
        &d,
        &format!("{HEADER};SINR\n{ROW};8\n48.14;17.105;231;1;10;50;-120;2"),
    );
    c.include_empty_zones = true;
    c.add_custom_operators = true;
    c.custom_operators = ["1", "2", "2"]
        .map(|mnc| CustomOperator {
            mcc: "231".into(),
            mnc: mnc.into(),
            pci: "23".into(),
        })
        .to_vec();
    let s = process(&c);
    let rows = read(&s.zones_file);
    assert_eq!(rows.len(), 8);
    assert_eq!(s.total_zone_rows, 3); // legacy statistical groups
    assert_eq!(s.exported_rows, rows.len());
    assert_eq!(s.generated_rows, 6);
    assert_eq!(s.exported_zones, 4);
    assert_eq!(
        rows.iter()
            .filter(|r| r["MNC"] == "2" && r["PCI"] == "23")
            .count(),
        4
    );
    assert_eq!(
        rows.iter()
            .filter(|r| r["RSRP"] == "-174" && r["SINR"] == "-50")
            .count(),
        6
    );
    assert_eq!(s.unique_operators, 2);
    assert!(contents(&s.stats_file).ends_with("1;231;1;3\n2;231;0;4\n"));
}

#[test]
fn most_specific_rule_wins_and_repeated_values_produce_combinations() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{HEADER}\n{ROW}"));
    c.filter_paths = Some(vec![
        put(&d, "a.txt", r#""MNC" = 8; ("MCC" = 231)"#),
        put(
            &d,
            "b.txt",
            r#"<Query>("MNC" = 2 AND "MNC" = 4 AND "MCC" = 231 AND "MCC" = 232); ("MCC" = 111) OR ("MCC" = 231 AND "RSRP" = -80--90)</Query>"#,
        ),
    ]);
    assert_eq!(process(&c).unique_operators, 4);
    c.keep_original_rows = true;
    let s = process(&c);
    let rows = read(&s.zones_file);
    let pairs = rows
        .iter()
        .map(|r| (r["MCC"].as_str(), r["MNC"].as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        pairs,
        [
            ("231", "1"),
            ("231", "2"),
            ("231", "4"),
            ("232", "2"),
            ("232", "4")
        ]
    );
}

#[test]
fn rule_ranges_are_half_open_and_file_order_breaks_equal_specificity() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{HEADER}\n{ROW}"));
    c.filter_paths = Some(vec![
        put(&d, "z.txt", r#""MNC"=8; "EARFCN" = 50"#),
        put(&d, "a.txt", r#""MNC"=6; "EARFCN" = 50-100"#),
        put(&d, "0.txt", r#""MNC"=9; "EARFCN" = 0-50"#),
    ]);
    assert_eq!(read(&process(&c).zones_file)[0]["MNC"], "6");
}

fn interval(start: &str, end: &str) -> TimeWindow {
    TimeWindow {
        start: format!("10.09.2026 {start}"),
        end: format!("10.09.2026 {end}"),
    }
}
#[test]
fn grid_time_windows_use_local_pair_preferentially_and_include_last_second() {
    let d = tempdir().unwrap();
    let mut c = config(
        &d,
        &format!(
            "{HEADER};Date;Time;UTC\n{ROW};10.09.2026;14:00:00.500;1\n{ROW};10.9.2026;14:00:01,999;2\n{ROW};;;2026-09-10T12:00:02.321Z\n{ROW};;;2026-09-10T12:00:04Z"
        ),
    );
    c.zone_mode = "center".into();
    c.time_windows = vec![
        interval("14:00:00", "14:00:01"),
        interval("14:00:01", "14:00:02.321"),
    ];
    let s = process(&c);
    assert_eq!((s.excluded_measurements, s.excluded_zones), (3, 0));
    assert_eq!(read(&s.zones_file)[0]["Riadky_v_zone"], "4");
}

#[test]
fn cutting_a_gap_excludes_interpolated_segments_without_renumbering() {
    let d = tempdir().unwrap();
    let mut c = config(
        &d,
        &format!(
            "{HEADER};Date;Time\n{ROW};10.9.2026;14:00:00\n48.14;17.12;231;1;10;50;-90;10.9.2026;14:01:00"
        ),
    );
    c.include_empty_zones = true;
    let before = read(&process(&c).zones_file);
    c.time_windows = vec![interval("14:00:20", "14:00:40")];
    let s = process(&c);
    let after = read(&s.zones_file);
    assert_eq!(s.excluded_measurements, 0);
    assert!(s.excluded_zones >= 5);
    assert_eq!(before.len() - after.len(), s.excluded_zones);
    assert_eq!(&before[..2], &after[..2]);
}

#[test]
fn incomplete_or_impossible_time_windows_fail_before_export() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{HEADER}\n{ROW}"));
    assert!(interval("14:02", "13:02").validate().is_err());
    assert!(interval("25:10", "26:10").validate().is_err());
    c.time_windows = vec![interval("14:00", "14:01")];
    failure(&c, "časové údaje");
}

#[test]
fn malformed_condition_cannot_broaden_a_filter_or_overwrite_an_export() {
    let dir = tempdir().unwrap();
    let mut cfg = config(&dir, &format!("{HEADER}\n{ROW}\n"));
    let old = process(&cfg);
    let initial = contents(&old.zones_file);
    let rule = put(&dir, "chybny-filter.txt", "");
    cfg.filter_paths = Some(vec![rule.clone()]);
    for invalid in [
        r#""MNC"=8; ("MCC"=231 AND "Frequency"=invalid)"#,
        r#""MNC"=8; ("MCC"=231 AND "Frequency"=)"#,
        r#""MNC"=8; ("MCC"=231 AND "Frequency"=1-2-3)"#,
        r#""MNC"=8; ("MCC"=231 AND "Frequency"=100MHz)"#,
        r#""MNC"=8; ("MCC"=231 AND "Frequency"=1"#,
        r#""MNC"=8; ("MCC"=231) AND "Frequency"=123"#,
        r#""MNC"=8 AND "MCC"=xxx; ("MCC"=231)"#,
        r#""MNC"=2-5; ("MCC"=231)"#,
    ] {
        fs::write(&rule, invalid).unwrap();
        failure(&cfg, "chybny-filter.txt");
        assert_eq!(contents(&old.zones_file), initial);
    }
}

#[test]
fn merging_files_preserves_physical_hz_next_to_the_mapped_channel() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{LTE};SITE\n{ROW};806000000;prvy"));
    let other = put(
        &d,
        "ine.csv",
        "Frequency;Latitude;Longitude;MCC;MNC;PCI;EARFCN;RSRP;SITE\n806000000;48.14;17.10;231;1;10;50;-94;druhy",
    );
    c.filter_paths = Some(vec![put(
        &d,
        "freq.txt",
        r#""MNC" = 2; ("Frequency" = 806000000)"#,
    )]);
    for paths in [
        vec![c.file_path.clone(), other.clone()],
        vec![other, c.file_path.clone()],
    ] {
        c.input_file_paths = paths;
        let output = read(&process(&c).zones_file);
        assert_eq!(output.len(), 1);
        assert_eq!(output[0]["MNC"], "2");
        assert_eq!(output[0]["EARFCN"], "50");
        assert_eq!(output[0]["Frequency"], "806000000");
        assert_eq!(output[0]["RSRP"], "-92.00");
    }
}

#[test]
fn frequency_filter_uses_ssref_for_sources_without_frequency() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{LTE}\n{ROW};806000000"));
    let nr = put(
        &d,
        "nr.csv",
        format!("{NR}\n48.14;17.10;231;1;10;50;-94;806000000"),
    );
    c.column_mapping_names = suggest(&preview(&c.file_path).unwrap().columns);
    c.filter_paths = Some(vec![put(
        &d,
        "freq.txt",
        r#""MNC" = 2; ("Frequency" = 806000000)"#,
    )]);
    for paths in [
        vec![c.file_path.clone(), nr.clone()],
        vec![nr, c.file_path.clone()],
    ] {
        c.input_file_paths = paths;
        let output = read(&process(&c).zones_file);
        assert_eq!(output.len(), 1);
        assert_eq!(output[0]["MNC"], "2");
        assert_eq!(output[0]["RSRP"], "-92.00");
        assert_eq!(output[0]["Riadky_v_zone"], "1,2");
    }
}

#[test]
fn no_geometry_never_creates_a_fictitious_bad_zone_for_custom_operators() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{HEADER}\n;;231;1;10;50;-90"));
    c.include_empty_zones = true;
    c.add_custom_operators = true;
    c.custom_operators = vec![CustomOperator {
        mcc: "231".into(),
        mnc: "99".into(),
        ..Default::default()
    }];
    for mode in ["segments", "center", "original"] {
        c.zone_mode = mode.into();
        let s = process(&c);
        assert_eq!(
            (
                s.unique_zones,
                s.unique_operators,
                s.total_zone_rows,
                s.exported_rows
            ),
            (0, 0, 0, 0)
        );
        assert!(s.operator_stats.is_empty());
        assert!(contents(&s.stats_file).trim().is_empty());
        assert!(read(&s.zones_file).is_empty());
    }
}

#[test]
fn manual_networks_match_normalized_identifiers_in_the_actual_export() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{HEADER}\n{ROW}"));
    c.include_empty_zones = true;
    c.add_custom_operators = true;
    c.custom_operators = ["01", "1.0", "02", "2"]
        .map(|mnc| CustomOperator {
            mcc: "231".into(),
            mnc: mnc.into(),
            ..Default::default()
        })
        .to_vec();
    let s = process(&c);
    assert_eq!(
        (s.unique_operators, s.exported_rows, s.generated_rows),
        (2, 2, 1)
    );
    assert_eq!(s.operator_stats.len(), 2);
    assert_eq!((s.operator_stats[0].good, s.operator_stats[1].bad), (1, 1));
    assert!(contents(&s.stats_file).ends_with("1;231;1;0\n2;231;0;1\n"));
}

#[test]
fn calculated_csv_fields_with_delimiters_stay_in_one_cell() {
    let d = tempdir().unwrap();
    let c = config(&d, &format!("{HEADER}\n48.14;17.10;231;1;10;\"a;b\";-90"));
    let s = process(&c);
    let r = read(&s.zones_file);
    assert_eq!(r[0]["EARFCN"], "a;b");
    assert_eq!(r[0]["Frekvencie_v_zone"], "a;b # Meraní: 1");
}

#[test]
fn channel_and_pci_spellings_do_not_split_a_signal_average() {
    let d = tempdir().unwrap();
    for (pci, channel) in [
        ("010", "50"),
        ("10.0", "50"),
        ("10", "050"),
        ("10", "50,0"),
        ("10", "50 "),
        (" 10,0", "5e1"),
    ] {
        let mut c = config(
            &d,
            &format!("{HEADER};SINR\n{ROW};10\n48.14;17.10;231;1;{pci};{channel};-130;0"),
        );
        c.rsrp_threshold = -105.;
        let result = process(&c);
        let rows = read(&result.zones_file);
        assert_eq!(rows[0]["Riadky_v_zone"], "1,2", "{pci} / {channel}");
        assert_eq!(rows[0]["RSRP"], "-110.00");
        assert_eq!(rows[0]["SINR"], "5.00");
        assert_eq!(result.operator_stats[0].bad, 1);
        assert_eq!(result.operator_stats[0].good, 0);
    }
}

#[test]
fn channel_ties_use_pci_and_preserve_the_winning_measurements_metadata() {
    let d = tempdir().unwrap();
    let c = config(
        &d,
        &format!("{HEADER}\n48.14;17.10;231;1;11;0050;-90\n{ROW}\n48.14;17.20;231;1;12;050;-80"),
    );
    let rows = read(&process(&c).zones_file);
    assert_eq!(rows[0]["PCI"], "10");
    assert_eq!(rows[0]["Frekvencie_v_zone"], "50 # Meraní: 1");
    assert_eq!(rows[1]["EARFCN"], "050");
    assert_eq!(rows[1]["Frekvencie_v_zone"], "050 # Meraní: 1");
}

#[test]
fn operator_equivalence_is_applied_before_averages_and_gap_filling() {
    let d = tempdir().unwrap();
    let mut c = config(
        &d,
        &format!(
            "{HEADER}\n{ROW}\n48.14;17.10;231;01;10;50;-130\n48.14;17.105;231.0;1,0;20;50;-90"
        ),
    );
    c.include_empty_zones = true;
    c.add_custom_operators = true;
    c.custom_operators = vec![CustomOperator {
        mcc: "231".into(),
        mnc: "01".into(),
        pci: "33".into(),
    }];
    let s = process(&c);
    assert_eq!(
        (s.unique_operators, s.exported_rows, s.generated_rows),
        (1, 4, 2)
    );
    assert_eq!(s.operator_stats.len(), 1);
    let r = read(&s.zones_file);
    assert_eq!(r[0]["RSRP"], "-110.00");
    assert_eq!(r[0]["Riadky_v_zone"], "1,2");
    assert!(r.iter().all(|v| v["MCC"] == "231" && v["MNC"] == "1"));
    assert!(contents(&s.stats_file).ends_with("1;231;2;2\n"));
}

#[test]
fn desktop_reports_missing_coordinates_and_power_in_both_legacy_modes() {
    for frequencies in [true, false] {
        let d = tempdir().unwrap();
        let data = format!(
            "{LTE}\n{ROW};806000000\n;17;231;1;10;50;-90;806000000\n48;17;231;1;10;50;bad;806000000"
        );
        let c = if frequencies {
            frequency(&d, &data)
        } else {
            config(&d, &data)
        };
        let (r, _) =
            measurements::inspect(&c, &[], &|_| {}, &measurements::Cancellation::default())
                .unwrap();
        assert_eq!((r.read, r.assignments, r.diagnostics.invalid), (3, 1, 2));
        assert!(r.needs_confirmation());
        assert_eq!(r.source_rows, vec![3]);
        assert!(
            r.issues
                .values()
                .any(|i| i.column == "Latitude" && i.examples[0].value.is_empty())
        );
        assert!(
            r.issues
                .values()
                .any(|i| i.column == "RSRP" && i.examples[0].value == "bad")
        );
        assert!(existing_outputs(&c).unwrap().is_empty());
    }
}

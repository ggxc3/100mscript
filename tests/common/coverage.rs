use super::*;
use measurements::{Cancellation, Mode, Reading, Technology, destinations, run_with_map};
use std::process::Command;

const GRID: &str = "ID,POKRYTI,POCET_OBYV,KOD_OBEC,KOD_OKRES,SILNICE,ZELEZNICE,X_UTM,Y_UTM
41,1,90,0010,BA,0,1,209900,5339200
42,1,10,0011,BA,1,0,210000,5339200
43,1,100,0010,BA,0,0,210100,5339200";
const HEAD: &str = "Date;Time;Latitude;Longitude;MCC;MNC;PCI;Frequency;RSRP;SINR;5G NR;Speed";
const FIRST: &str = "10.9.2026;14:00:00;48.14;17.10075;231;1;11;806000000;-85;-12;no;20";
const NEXT: &str = "10.9.2026;14:01:00;48.14;17.10075;231;01;22;806000000;-102;3;yes;10";
const SECOND: &str = "10.9.2026;14:02:00;48.14;17.10095;231;2;33;806000000;-107;2;yes;10";
const FIVE:&str="Date;Time;Latitude;Longitude;MCC;MNC;PCI;NR-ARFCN;SSRef;SSS-RSRP;SSS-SINR;SS_PBCH-RSRP;SS_PBCH-SINR
10.9.2026;14:03:00;48.14;17.10075;231;1;12;424000;2120000000;-118;-1;-92;2
10.9.2026;14:03:00;48.14;17.10095;231;1;13;424000;2120000000;-119;3;-93;4";
const GSM: &str = "Date;Time;Latitude;Longitude;MCC;MNC;Frequency;TotalPower;SCHPower
10.9.2026;14:00:00;48.14;17.10075;231;1;950000000;-85;-91
10.9.2026;14:00:00;48.14;17.10095;231;1;950000000;-112;-115";
fn area(dir: &TempDir, csv: &str) -> Config {
    let mut c = config(dir, csv);
    c.mode = Some(Mode::Area);
    c.coverage.grid_file_path = put(dir, "grid.csv", GRID);
    c
}
fn stats(s: &Summary, mnc: u16) -> &measurements::CoverageStats {
    s.coverage_stats
        .iter()
        .find(|r| r.mcc == 231 && r.mnc == mnc)
        .unwrap()
}
fn row<'a>(rows: &'a [Record], id: &str, mnc: &str) -> &'a Record {
    rows.iter()
        .find(|r| r["ID"] == id && r["MNC"] == mnc)
        .unwrap()
}
fn best_row<'a>(rows: &'a [Record], id: &str, mnc: &str) -> &'a Record {
    let best = rows
        .iter()
        .find(|r| r["ID"] == id && r["Scope"] == "any_network")
        .unwrap();
    assert_eq!(best["MNC"], mnc);
    let normal = rows
        .iter()
        .find(|r| r["ID"] == id && r["Scope"] == "operator" && r["MNC"] == mnc)
        .unwrap();
    for (field, value) in normal {
        if field != "Scope" && !field.starts_with("Networks_") {
            assert_eq!(best[field], *value, "{id} · {mnc} · {field}");
        }
    }
    best
}

#[test]
fn visited_ids_share_denominators_and_mapped_centres_across_operators() {
    let dir = tempdir().unwrap();
    let mut c = area(&dir, &format!("{HEAD}\n{FIRST}\n{NEXT}\n{SECOND}"));
    let (s, layers) = run_with_map(&c, &|_, _| {}, &Cancellation::default()).unwrap();
    assert_eq!(
        (
            s.unique_zones,
            s.unique_operators,
            s.exported_rows,
            s.generated_rows
        ),
        (2, 4, 8, 6)
    );
    let v = stats(&s, 1);
    assert_eq!(
        (v.outside, v.zones, v.residents_outside, v.residents),
        (1, 2, 90, 100)
    );
    assert_eq!(
        (v.outside_percent, v.residents_outside_percent),
        (50., Some(90.))
    );
    assert_eq!(stats(&s, 2).residents_outside_percent, Some(10.));
    for n in [3, 6] {
        let v = stats(&s, n);
        assert_eq!(
            (v.missing, v.outside, v.residents_outside, v.residents),
            (2, 0, 0, 100)
        );
    }
    let rows = read(&s.zones_file);
    let winner = row(&rows, "41", "1");
    assert_eq!(winner["PCI"], "22");
    assert_eq!(winner["5G NR"], "yes");
    assert_eq!(winner["KOD_OBEC"], "0010");
    assert_eq!(winner["ZELEZNICE"], "1");
    assert_eq!(row(&rows, "42", "2")["X_UTM"], "210000");
    assert!(!rows.iter().any(|r| r["ID"] == "43"));
    let missing = row(&rows, "42", "1");
    assert_eq!(
        (
            &missing["RSRP"][..],
            &missing["SINR"][..],
            &missing["Generated"][..]
        ),
        ("-175.00", "-20.00", "yes")
    );
    assert_eq!(layers.len(), 4);
    let marker = layers[0].points[0];
    assert_eq!(marker.cell, (41, 0));
    assert!(matches!(
        marker.reading,
        Reading::Coverage {
            power: -102.,
            outside: true,
            ..
        }
    ));
    assert!((marker.east - winner["X_SJTSK"].parse::<f64>().unwrap()).abs() < 0.001);
    assert!((marker.north - winner["Y_SJTSK"].parse::<f64>().unwrap()).abs() < 0.001);
    assert_eq!(layers[2].points[1].reading, Reading::Generated);
    let summary = read(&s.stats_file);
    assert_eq!(summary[0]["Residents_outside_percent"], "90.00");
    c.coverage.use_sinr = false;
    let s = process(&c);
    assert_eq!(row(&read(&s.zones_file), "41", "1")["PCI"], "11");
    c.coverage.municipality_code = "0010".into();
    let s = process(&c);
    assert_eq!((s.unique_zones, stats(&s, 1).residents), (1, 90));
    assert_eq!(s.diagnostics.unwrap().outside_municipality, 1);
}
#[test]
fn only_real_samples_can_pass_even_when_limits_are_below_the_missing_values() {
    let dir = tempdir().unwrap();
    let mut c = area(&dir, &format!("{HEAD}\n{}", FIRST.replace("-85", "-180")));
    let s = process(&c);
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["RSRP"], "-180.00");
    assert_eq!(rows[0]["Generated"], "no");
    assert_eq!(stats(&s, 1).missing, 0);
    c.rsrp_threshold = -200.;
    c.sinr_threshold = -30.;
    let s = process(&c);
    assert_eq!(stats(&s, 1).outside, 1);
    assert_eq!(stats(&s, 2).outside, 0);
    assert_eq!(stats(&s, 6).inside, 0);
}
#[test]
fn partial_measurements_are_rejected_before_averaging_and_rounding_is_inclusive() {
    let dir = tempdir().unwrap();
    let mut c = area(
        &dir,
        &format!(
            "{HEAD}\n{}\n{}\n{}\n{}\n{}\n{}",
            FIRST.replace("-85;-12", "-112.004;-6"),
            FIRST
                .replace("-85;-12", "-108.004;-4")
                .replace("14:00", "16:00"),
            FIRST.replace("-12", ""),
            FIRST.replace("48.14", "987"),
            FIRST.replace(";20", ";151"),
            FIRST.replace("-85", "40")
        ),
    );
    let s = process(&c);
    let d = s.diagnostics.unwrap();
    assert_eq!(d.invalid, 4);
    assert_eq!(d.invalid_by_reason.values().sum::<usize>(), d.invalid);
    assert_eq!(d.invalid_by_reason["LTE · chýba alebo je chybný SINR"], 1);
    assert_eq!(d.invalid_by_reason["LTE · neplatná šírka GPS"], 1);
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["Samples"], "2");
    assert_eq!(rows[0]["RSRP"], "-110.00");
    assert_eq!(rows[0]["SINR"], "-5.00");
    assert_eq!(rows[0]["Outside"], "yes");
    c.coverage.use_sinr = false;
    let s = process(&c);
    assert_eq!(s.diagnostics.unwrap().invalid, 3);
    assert_eq!(read(&s.zones_file)[0]["Samples"], "3");
}
#[test]
fn rounding_half_away_from_zero_and_decimal_thresholds_survive_binary_conversion() {
    let dir = tempdir().unwrap();
    let mut c = area(
        &dir,
        &format!(
            "{HEAD}\n{}\n{}\n{}",
            NEXT.replace("-102", "-111.85"),
            NEXT.replace("-102", "-111.86"),
            SECOND.replace("-107", "-109.98"),
        ),
    );
    c.coverage.antenna_db = 0.01;
    c.coverage.building_db = 0.01;
    let output = read(&process(&c).zones_file);
    assert_eq!(row(&output, "41", "1")["RSRP"], "-111.86");
    assert_eq!(row(&output, "42", "2")["Inside"], "yes");
    c.coverage.building_db = 0.010001;
    let output = read(&process(&c).zones_file);
    assert_eq!(row(&output, "42", "2")["Inside"], "no");
}

#[test]
fn another_visit_and_another_frequency_do_not_duplicate_residents_or_merge_channels() {
    let dir = tempdir().unwrap();
    let mut c = area(&dir, &format!("{HEAD}\n{}", NEXT.replace("-102", "-120")));
    c.input_file_paths = vec![
        c.file_path.clone(),
        put(
            &dir,
            "later.csv",
            format!(
                "{HEAD}\n{}\n{}",
                NEXT.replace("-102", "-80").replace("10.9", "12.9"),
                NEXT.replace("806000000", "816000000")
                    .replace("-102", "-99")
            ),
        ),
    ];
    c.coverage.antenna_db = 2.;
    c.coverage.building_db = 10.;
    let s = process(&c);
    let r = read(&s.zones_file);
    assert_eq!(r[0]["Samples"], "1");
    assert_eq!(r[0]["Frequency"], "816000000");
    assert_eq!(
        (
            stats(&s, 1).residents,
            stats(&s, 1).outside,
            stats(&s, 1).inside
        ),
        (90, 1, 0)
    );
    c.input_file_paths.pop();
    c.input_file_paths.push(put(
        &dir,
        "last.csv",
        format!("{HEAD}\n{}", NEXT.replace("-102", "-76")),
    ));
    let r = read(&process(&c).zones_file);
    assert_eq!(r[0]["Samples"], "2");
    assert_eq!(r[0]["RSRP"], "-98.00");
    assert_eq!(r[0]["Inside"], "yes");
}
#[test]
fn incomplete_grid_overlap_is_counted_but_invalid_definitions_cannot_replace_results() {
    let dir = tempdir().unwrap();
    let c = area(
        &dir,
        &format!("{HEAD}\n{NEXT}\n{}", SECOND.replace("17.10095", "17.15")),
    );
    let s = process(&c);
    assert_eq!(s.diagnostics.unwrap().outside_grid, 1);
    let prior = contents(&s.zones_file);
    for (grid, error) in [
        (GRID.replace("42,1", "41,1"), "duplicitné ID"),
        (GRID.replace("210000", "209900"), "duplicitný stred"),
        (GRID.replace("209900", "209901"), "násobkoch 100"),
        (GRID.replace("90,0010", "-90,0010"), "POCET_OBYV"),
        (GRID.replace("POCET_OBYV", "POP"), "POCET_OBYV"),
        (GRID.replace("5339200", "5500000"), "mimo mriežky"),
    ] {
        put(&dir, "grid.csv", grid);
        failure(&c, error);
        assert_eq!(contents(&s.zones_file), prior);
    }
    put(
        &dir,
        "grid.csv",
        GRID.replace(",90,", ",0,").replace(',', ";"),
    );
    let s = process(&c);
    assert_eq!(stats(&s, 1).residents_outside_percent, None);
    assert_eq!(read(&s.stats_file)[0]["Residents_outside_percent"], "");
}
#[test]
fn gsm_power_selection_and_5g_pairs_never_require_a_phantom_pci_or_mix_defaults() {
    let dir = tempdir().unwrap();
    let mut c = area(&dir, GSM);
    c.coverage.technology = Technology::Gsm;
    c.rsrp_threshold = -88.;
    let s = process(&c);
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["GSM_dBm"], "-85.00");
    assert_eq!(rows[0]["PCI"], "");
    assert_eq!(rows[0]["SCHPower"], "-91.00");
    assert_eq!(rows[1]["GSM_dBm"], "-174.00");
    assert_eq!(stats(&s, 1).outside, 1);
    c.column_mapping_names
        .insert("rsrp".into(), "SCHPower".into());
    assert_eq!(stats(&process(&c), 1).outside, 0);
    c.file_path = put(
        &dir,
        "single.csv",
        GSM.replace("TotalPower;", "")
            .replace("-85;", "")
            .replace("-112;", ""),
    );
    failure(&c, "TotalPower");
    c.coverage.check_both_gsm_powers = false;
    assert_eq!(process(&c).unique_zones, 2);
    let mut c = area(&dir, FIVE);
    c.coverage.technology = Technology::Sa;
    let s = process(&c);
    assert_eq!(stats(&s, 1).outside, 2);
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["RSRP"], "-92.00");
    assert_eq!(rows[0]["SSS-RSRP"], "-118.00");
    assert_eq!(rows[0]["Frequency"], "2120000000");
    for name in ["SSS", "DM_RS", "PBCH", "PSS", "SSS_PBCH", "SS_PBCH"] {
        c.file_path = put(
            &dir,
            "pair.csv",
            FIVE.replace("SS_PBCH-", "Alternate-")
                .replace("SSS-", &format!("{name}-")),
        );
        c.column_mapping_names = HashMap::from([
            ("rsrp".into(), format!("{name}-RSRP")),
            ("sinr".into(), format!("{name}-SINR")),
        ]);
        assert_eq!(stats(&process(&c), 1).outside, 0);
    }
    c.column_mapping_names
        .insert("rsrp".into(), "Not available".into());
    failure(&c, "Not available");
}

#[test]
fn same_operator_means_three_different_things_for_area_station_and_route_nsa() {
    let dir = tempdir().unwrap();
    let mut c = area(&dir, FIVE);
    c.coverage.technology = Technology::Nsa;
    c.coverage.building_db = 10.;
    c.coverage.lte.input_file_paths = vec![put(
        &dir,
        "anchor.csv",
        format!(
            "{HEAD}\n{}\n{}\n{SECOND}",
            NEXT.replace("yes", "no").replace("-102", "-108"),
            NEXT.replace("14:01", "14:00")
        ),
    )];
    let s = process(&c);
    assert_eq!(
        (
            stats(&s, 1).outside,
            stats(&s, 1).inside,
            stats(&s, 1).residents_outside
        ),
        (1, 0, 90)
    );
    let rows = read(&s.zones_file);
    assert_eq!(
        (
            rows[0]["5G NR"].as_str(),
            rows[0]["LTE_Outside"].as_str(),
            rows[0]["LTE_Inside"].as_str()
        ),
        ("yes", "yes", "no")
    );
    assert_eq!(s.diagnostics.unwrap().missing_anchor, 1);
    c.mode = Some(Mode::Points);
    c.coverage.grid_file_path.clear();
    c.coverage.radius_m = 15.;
    let s = process(&c);
    assert_eq!((stats(&s, 1).outside, stats(&s, 1).inside), (1, 1));
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["5G NR"], "yes");
    assert_eq!(rows[0]["RSRP"], "-92.00");
    c.mode = Some(Mode::Coverage);
    let s = process(&c);
    assert_eq!(stats(&s, 1).outside, 0);
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["Generated"], "no");
    assert_eq!(rows[0]["5G NR"], "no");
    c.coverage.lte.input_file_paths.clear();
    let s = process(&c);
    assert_eq!(stats(&s, 1).outside, 0);
    c.coverage.technology = Technology::Sa;
    let s = process(&c);
    assert_eq!(stats(&s, 1).outside, 1);
}

#[test]
fn sparse_lte_file_is_matched_inclusively_by_time_and_operator_with_any_yes() {
    let dir = tempdir().unwrap();
    let mut c = config(&dir, FIVE);
    c.mode = Some(Mode::Coverage);
    c.coverage.technology = Technology::Nsa;
    c.coverage.lte.input_file_paths = vec![put(
        &dir,
        "sparse.csv",
        "Date;Time;MCC;MNC;5G NR\n10.9.2026;14:03:00;231;1;no\n10.9.2026;14:03:00;231;2;yes\n10.9.2026;14:02:59;231;01;1",
    )];
    let s = process(&c);
    assert_eq!(stats(&s, 1).outside, 1);
    c.mobile_time_tolerance_ms = 999;
    assert_eq!(stats(&process(&c), 1).outside, 0);
    put(
        &dir,
        "sparse.csv",
        "Date;Time;MCC;MNC;5G NR\n10.9.2026;14:03:00;231;1;no",
    );
    assert_eq!(stats(&process(&c), 1).outside, 0);
}

#[test]
fn qgis_can_reconstruct_the_nr_indication_even_if_the_strongest_lte_cell_lacks_it() {
    let dir = tempdir().unwrap();
    let mut c = area(
        &dir,
        &format!("{HEAD}\n{}\n{NEXT}", FIRST.replace("-12", "8")),
    );
    c.coverage.building_db = 10.;
    let s = process(&c);
    let records = read(&s.zones_file);
    let lte = row(&records, "41", "1");
    assert_eq!(lte["PCI"], "11");
    assert_eq!(lte["5G NR"], "no");
    assert_eq!(lte["Inside"], "yes");
    assert_eq!(lte["NR_from_LTE_Outside"], "yes");
    assert_eq!(lte["NR_from_LTE_Inside"], "no");
    assert_eq!(row(&records, "41", "3")["NR_from_LTE_Outside"], "no");
}

#[test]
fn flags_do_not_move_from_an_unqualified_lte_cell_to_another_or_between_stations() {
    let dir = tempdir().unwrap();
    let mut c = area(&dir, FIVE);
    c.coverage.technology = Technology::Nsa;
    let anchor = format!(
        "{HEAD}\n{}\n{}",
        FIRST.replace("-12", "2"),
        NEXT.replace("-102", "-130")
    );
    let file = put(&dir, "anchor.csv", &anchor);
    c.coverage.lte.input_file_paths = vec![file.clone()];
    let s = process(&c);
    assert_eq!(stats(&s, 1).outside, 0);
    assert_eq!(read(&s.zones_file)[0]["5G NR"], "yes");
    c.mode = Some(Mode::Points);
    c.coverage.grid_file_path.clear();
    c.coverage.radius_m = 12.;
    c.input_file_paths = vec![c.file_path.clone(), put(&dir, "visit2.csv", FIVE)];
    failure(&c, "po jednom LTE");
    c.coverage
        .lte
        .input_file_paths
        .push(put(&dir, "anchor2.csv", anchor.replace("yes", "no")));
    let s = process(&c);
    assert_eq!(s.exported_rows, 8);
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["Latitude"], rows[4]["Latitude"]);
    assert_eq!(rows[0]["Longitude"], rows[4]["Longitude"]);
    assert_eq!(rows[0]["Outside"], "yes");
    assert_eq!(rows[4]["Outside"], "no");
    assert_eq!(rows[4]["Source"], "visit2.csv");
    assert_eq!(stats(&s, 1).outside_percent, 50.);
}

#[test]
fn stations_derive_their_centre_after_validation_and_check_the_geodesic_radius() {
    let dir = tempdir().unwrap();
    let data = format!(
        "{HEAD}\n{FIRST}\n{NEXT}\n{}\n{}",
        FIRST.replace("17.10075", "17.10081").replace("-85", "-40"),
        NEXT.replace("17.10075", "17.2").replace(";3;yes", ";;yes")
    );
    let mut c = config(&dir, &data);
    c.mode = Some(Mode::Points);
    c.coverage.radius_m = 1.6;
    let s = process(&c);
    let d = s.diagnostics.unwrap();
    assert_eq!((d.invalid, d.outside_radius), (1, 1));
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["Longitude"], "17.10077000");
    assert_eq!(rows[0]["PCI"], "11");
    assert_eq!(rows[0]["Outside"], "no");
    c.coverage.point_prefer_passing = true;
    assert_eq!(read(&process(&c).zones_file)[0]["PCI"], "22");
    c.coverage.radius_m = 0.1;
    failure(&c, "mimo polomeru");
}
#[test]
fn sharing_does_not_duplicate_a_measurement_and_filter_assignments_use_hz_even_when_grouping_by_channel()
 {
    let dir = tempdir().unwrap();
    let mut c = area(
        &dir,
        &format!(
            "{HEAD};EARFCN\n{};6300\n{FIRST};6300",
            NEXT.replace("231;01", "231;3")
        ),
    );
    c.column_mapping_names
        .insert("frequency".into(), "EARFCN".into());
    c.filter_paths = Some(vec![
        put(
            &dir,
            "a.txt",
            r#"("MCC" = 231 AND "MNC" = 1);("Frequency" = 806000000 AND "MCC" = 231 AND "MNC" = 3)"#,
        ),
        put(
            &dir,
            "b.txt",
            r#"("MCC" = 231 AND "MNC" = 1);("Frequency" = 801000000-811000000)"#,
        ),
    ]);
    let s = process(&c);
    assert_eq!((stats(&s, 3).missing, stats(&s, 1).outside), (1, 1));
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["PCI"], "22");
    assert_eq!(rows[0]["Frequency"], "806000000");
    assert_eq!(rows[0]["Channel"], "6300");
    c.keep_original_rows = true;
    let s = process(&c);
    assert_eq!(stats(&s, 3).outside, 1);
    c.coverage.use_sinr = false;
    let rows = read(&process(&c).zones_file);
    assert_eq!(rows[0]["PCI"], "11");
    assert_eq!(rows[0]["Samples"], "1");
    assert_eq!(rows[2]["Samples"], "1");
}

#[test]
fn shared_endpoint_belongs_to_one_band_and_different_separators_can_coexist() {
    let dir = tempdir().unwrap();
    let mut c = area(
        &dir,
        &FIVE.replace("2120000000", "2130000000").replace(';', ","),
    );
    c.coverage.technology = Technology::Sa;
    c.input_file_paths = vec![
        c.file_path.clone(),
        put(
            &dir,
            "tab.csv",
            FIVE.replace("2120000000", "2130000000").replace(';', "\t"),
        ),
    ];
    c.filter_paths = Some(vec![
        put(
            &dir,
            "a.txt",
            r#"("MCC" = 231 AND "MNC" = 1);("Frequency" = 2110000000-2130000000)"#,
        ),
        put(
            &dir,
            "b.txt",
            r#"("MCC" = 231 AND "MNC" = 2);("Frequency" = 2130000000-2150000000)"#,
        ),
    ]);
    let s = process(&c);
    assert_eq!(stats(&s, 1).missing, 2);
    assert_eq!(stats(&s, 2).outside, 2);
    let rows = read(&s.zones_file);
    assert_eq!(rows[1]["Samples"], "2");
    assert_eq!(rows[1]["Frequency"], "2130000000");
}

#[test]
fn segments_include_completely_empty_gaps_without_reintroducing_exclusions() {
    let dir = tempdir().unwrap();
    let mut c = config(&dir, include_str!("../../examples/meranie_5g.csv"));
    c.mode = Some(Mode::Coverage);
    c.coverage.technology = Technology::Sa;
    let s = process(&c);
    assert_eq!(
        (s.unique_zones, s.exported_rows, s.generated_rows),
        (5, 20, 17)
    );
    let rows = read(&s.zones_file);
    let d = s.diagnostics.as_ref().unwrap();
    assert_eq!(d.empty_segments, 2);
    assert_eq!(d.longest_empty_range, Some([2, 3]));
    for mnc in ["1", "2", "3", "6"] {
        let r = row(&rows, "segment_2", mnc);
        assert_eq!(r["Generated"], "yes");
        assert_eq!(r["Outside"], "no");
        assert_eq!(r["SSS-RSRP"], "-175.00");
        assert_eq!(r["SSS-SINR"], "-20.00");
        assert_eq!(r["RSRP"], "");
        assert_eq!(r["SINR"], "");
    }
    assert_eq!(stats(&s, 1).outside_percent, 40.);
    c.time_windows = vec![TimeWindow {
        start: "10.9.2026 14:00:12".into(),
        end: "10.9.2026 14:00:12".into(),
    }];
    let s = process(&c);
    assert_eq!((s.exported_zones, s.excluded_zones), (4, 1));
    assert!(!read(&s.zones_file).iter().any(|r| r["ID"] == "segment_1"));
    c.coverage.start_segment = Some(2);
    c.coverage.end_segment = Some(3);
    let s = process(&c);
    assert_eq!((s.exported_zones, s.generated_rows), (2, 8));
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["ID"], "segment_2");
    assert_eq!(rows[7]["ID"], "segment_3");
    c.coverage.end_segment = Some(1);
    failure(&c, "rozsah úsekov");
}

#[test]
fn gaps_use_the_schema_of_their_own_drive_even_with_a_segment_cut() {
    let dir = tempdir().unwrap();
    let input = include_str!("../../examples/meranie_5g.csv");
    let east = input
        .replace("SSS-", "SS-")
        .replace("17.10", "20.10")
        .replace("14:00:", "15:00:");
    let mut c = config(&dir, input);
    c.input_file_paths = vec![c.file_path.clone(), put(&dir, "east.csv", east)];
    c.mode = Some(Mode::Coverage);
    c.coverage.technology = Technology::Sa;
    c.coverage_export = measurements::CoverageExport::AnyNetwork;
    let summary = process(&c);
    let rows = read(&summary.zones_file);
    let gaps: Vec<_> = rows.iter().filter(|r| r["Generated"] == "yes").collect();
    assert_eq!(gaps.len(), 4);
    assert_eq!(gaps[0]["SSS-RSRP"], "-175.00");
    assert_eq!(gaps[0]["SS-RSRP"], "");
    let n = gaps[2]["ID"]
        .strip_prefix("segment_")
        .unwrap()
        .parse()
        .unwrap();
    c.coverage.start_segment = Some(n);
    c.coverage.end_segment = Some(n);
    let only_gap = process(&c);
    assert_eq!((only_gap.exported_rows, only_gap.generated_rows), (1, 1));
    let rows = read(&only_gap.zones_file);
    let gap = &rows[0];
    assert_eq!(*gap, *gaps[2]);
    for field in [
        "MCC", "MNC", "PCI", "Row", "Time", "Source", "RSRP", "SINR", "SSS-RSRP", "SSS-SINR",
    ] {
        assert_eq!(gap[field], "", "{field}");
    }
    assert_eq!(gap["SS-RSRP"], "-175.00");
    assert_eq!(gap["SS-SINR"], "-20.00");
    assert_eq!(gap["Samples"], "0");
    assert_eq!(gap["Networks_measured"], "0");
}

#[test]
fn distant_drives_never_add_a_fictitious_uncovered_route_between_them() {
    let dir = tempdir().unwrap();
    let drive = |hour, lon: f64, reverse| {
        let mut lines = vec![HEAD.to_owned()];
        for i in 0..15 {
            let at = if reverse { 14 - i } else { i };
            lines.push(format!(
                "10.9.2026;{hour}:00:{i:02};48.14;{};231;1;11;800000000;-99;2;no;60",
                lon + at as f64 * 0.00027
            ));
        }
        lines.join("\n")
    };
    let mut c = config(&dir, &drive(13, 17.1, false));
    c.mode = Some(Mode::Coverage);
    let second = put(&dir, "east.csv", drive(16, 20.4, false));
    c.input_file_paths = vec![
        second.clone(),
        put(&dir, "return-west.csv", drive(14, 17.1, true)),
        c.file_path.clone(),
        put(&dir, "return-east.csv", drive(17, 20.4, true)),
    ];
    let s = process(&c);
    assert_eq!(s.unique_zones, 6);
    assert_eq!(stats(&s, 1).outside_percent, 100.);
    let d = s.diagnostics.unwrap();
    assert_eq!(d.route_starts, [0, 3]);
    assert_eq!(d.empty_segments, 0);
    assert_eq!(d.longest_empty_range, None);
    assert!(d.warnings.iter().any(|w| w.contains("samostatné trasy")));
    let rows = read(&s.zones_file);
    for i in 0..6 {
        let r = row(&rows, &format!("segment_{i}"), "1");
        assert_eq!(r["Route"], (1 + i / 3).to_string());
        assert_eq!(r["Route_segment"], (i % 3).to_string());
        let lon = r["Longitude"].parse::<f64>().unwrap();
        let origin = if i < 3 { 17.1 } else { 20.4 };
        assert!((lon - origin).abs() < 0.004);
    }
    c.coverage.start_segment = Some(3);
    let s = process(&c);
    assert_eq!(s.unique_zones, 3);
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["ID"], "segment_3");
    assert_eq!(rows[0]["Route_segment"], "0");
    c.coverage.start_segment = None;
    c.coverage.contiguous_files = true;
    c.input_file_paths = vec![c.file_path.clone(), second];
    let s = process(&c);
    let d = s.diagnostics.unwrap();
    assert_eq!(d.route_starts, [0]);
    assert!(d.empty_segments > 2_000);
}

#[test]
fn opposite_directions_with_twenty_metre_separation_use_the_same_route() {
    let dir = tempdir().unwrap();
    let track = |reverse: bool| {
        let mut lines = vec![HEAD.to_owned()];
        for i in 0..50 {
            let at = if reverse { 49 - i } else { i };
            let lat = if reverse { 48.14018 } else { 48.14 };
            let mnc = if reverse { 2 } else { 1 };
            lines.push(format!(
                "10.9.2026;14:00:{i:02};{lat};{};231;{mnc};11;806000000;-99;2;no;180",
                17.1 + at as f64 * 0.00027
            ));
        }
        lines.join("\n")
    };
    let mut c = config(&dir, &track(false));
    c.input_file_paths = vec![c.file_path.clone(), put(&dir, "reverse.csv", track(true))];
    c.mode = Some(Mode::Coverage);
    let s = process(&c);
    assert_eq!(s.exported_zones, 10);
    assert_eq!((stats(&s, 1).outside, stats(&s, 2).outside), (10, 10));
}

fn template(dir: &TempDir, points: bool) -> String {
    let path = dir
        .path()
        .join(if points { "point.xlsx" } else { "obec.xlsx" });
    let mut book = umya_spreadsheet::new_file();
    let w = book.sheet_mut(0).unwrap();
    // Offset from A1, merged field labels, extra sheet and formula unrelated to the report.
    w.cell_mut("N40").set_formula("1+1");
    if points {
        w.cell_mut("C4").set_value("Dátum");
        for (i, n) in [3, 1, 2, 6].into_iter().enumerate() {
            w.cell_mut((7 + 4 * i as u32, 3u32)).set_value_number(231);
            w.cell_mut((8 + 4 * i as u32, 3u32)).set_value_number(n);
        }
    } else {
        w.cell_mut("C3").set_value("Meraná obec:");
        w.add_merge_cells("C3:E3");
        w.cell_mut("C4").set_value("Dátum merania:");
        w.cell_mut("C5").set_value("Korekcia výšky antény (dB):");
        w.cell_mut("C6")
            .set_value("Korekcia vnútorného prostredia (dB):");
        for (start, name) in [(8u32, "GSM"), (16, "LTE"), (24, "5G NR")] {
            w.cell_mut((3u32, start)).set_value(name);
            for (i, n) in [1, 2, 3, 6].iter().enumerate() {
                w.cell_mut((3u32, start + i as u32 + 1))
                    .set_value(format!("231 0{n}"));
            }
            w.cell_mut((3u32, start + 5))
                .set_value("Celkový počet zón 100 × 100 m/obyvateľov:");
        }
    }
    book.new_sheet("Ďalší hárok")
        .unwrap()
        .cell_mut("A1")
        .set_value("Ponechať");
    umya_spreadsheet::writer::xlsx::write(&book, &path).unwrap();
    path.to_str().unwrap().into()
}
fn workbook(c: &Config) -> calamine::Range<calamine::Data> {
    use calamine::{Reader, Xlsx, open_workbook};
    let mut book: Xlsx<_> = open_workbook(&destinations(c)[2]).unwrap();
    assert_eq!(
        book.worksheet_range_at(1)
            .unwrap()
            .unwrap()
            .get_value((0, 0))
            .unwrap()
            .to_string(),
        "Ponechať"
    );
    let formula = book.worksheet_formula(&book.sheet_names()[0]).unwrap();
    assert_eq!(formula.get_value((39, 13)).unwrap(), "1+1");
    book.worksheet_range_at(0).unwrap().unwrap()
}
fn protocol(dir: &TempDir) -> Config {
    let mut c = area(dir, FIVE);
    c.coverage.technology = Technology::Nsa;
    c.coverage.municipality = "Skúšobná obec".into();
    c.coverage.building_db = 10.;
    c.coverage.template_path = template(dir, false);
    c.coverage
        .gsm
        .input_file_paths
        .push(put(dir, "gsm.csv", GSM));
    c.coverage.gsm.power_threshold = Some(-98.);
    let lte = format!(
        "{HEAD}\n{}\n{}",
        NEXT.replace("-102", "-105"),
        SECOND
            .replace("231;2", "231;1")
            .replace("-107", "-90")
            .replace("yes", "no")
    );
    c.coverage
        .lte
        .input_file_paths
        .push(put(dir, "lte.csv", lte));
    c
}
#[test]
fn standard_and_db_workbooks_preserve_template_and_use_the_correct_denominators() {
    use calamine::DataType;
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    let original = fs::read(&c.coverage.template_path).unwrap();
    for (tech, db, expected) in [
        (
            Technology::Nsa,
            false,
            vec![0.5, 1., 0., 0., 0.9, 90., 0., 0.],
        ),
        (
            Technology::Sa,
            false,
            vec![1., 2., 1., 2., 1., 100., 1., 100.],
        ),
        (Technology::Nsa, true, vec![1., 0., 2., 1., 0., 100.]),
        (Technology::Sa, true, vec![0., 2., 0., 0., 100., 0.]),
        (
            Technology::Lte,
            false,
            vec![0.5, 1., 0., 0., 0.9, 90., 0., 0.],
        ),
    ] {
        c.coverage.technology = tech;
        c.coverage.db = db;
        if tech == Technology::Lte {
            c.file_path = c.coverage.lte.input_file_paths.remove(0);
        }
        let result = process(&c);
        assert!(Path::new(&result.workbook_file).is_file());
        assert_eq!(result.coverage_stats.len(), 12);
        assert_eq!(
            result.exported_rows,
            if tech == Technology::Lte { 16 } else { 24 }
        );
        let sheet = workbook(&c);
        let cell = |x, y| sheet.get_value((y - 1u32, x - 1u32)).unwrap();
        assert_eq!(cell(6, 3).to_string(), "Skúšobná obec");
        assert_eq!(cell(4, 4).to_string(), "10.9.2026");
        for y in [13, 21, 29] {
            assert_eq!(cell(4, y).to_string(), "2/100");
        }
        for (i, n) in expected.into_iter().enumerate() {
            assert_eq!(
                cell(4 + i as u32, 25).as_f64(),
                Some(n),
                "{tech:?} DB={db}, position {i}"
            );
        }
        assert_eq!(cell(4, 28).as_f64(), Some(if db { 1. } else { 0. }));
        if tech == Technology::Lte {
            assert_eq!(result.coverage_stats[8].technology, "NR z LTE");
            assert!(
                result
                    .diagnostics
                    .unwrap()
                    .warnings
                    .iter()
                    .any(|m| m.contains("Priame 5G"))
            );
        }
        assert_eq!(fs::read(&c.coverage.template_path).unwrap(), original);
    }
}
#[test]
fn area_totals_next_to_merged_section_titles_are_scoped_and_protected() {
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    let mut book = umya_spreadsheet::reader::xlsx::read(&c.coverage.template_path).unwrap();
    let w = book.sheet_mut(0).unwrap();
    for (row, tech) in [(8u32, "GSM"), (16, "LTE"), (24, "5G NR")] {
        w.cell_mut((3, row + 5)).set_blank();
        w.cell_mut((3, row))
            .set_value(format!("Vyhodnotenie pokrytia {tech}"));
        w.add_merge_cells(format!("C{row}:F{row}"));
        w.cell_mut((7, row))
            .set_value("Celkový počet zón 100x100m/obyvateľov:");
        w.add_merge_cells(format!("G{row}:J{row}"));
        w.cell_mut((11, row)).set_value("predošlý súčet");
    }
    let save = |b: &umya_spreadsheet::Workbook, c: &Config| {
        umya_spreadsheet::writer::xlsx::write(b, &c.coverage.template_path).unwrap();
    };
    let review = |c: &Config| measurements::inspect(c, &[], &|_| {}, &Cancellation::default());
    save(&book, &c);
    let original = fs::read(&c.coverage.template_path).unwrap();
    for db in [false, true] {
        c.coverage.db = db;
        review(&c).unwrap();
        process(&c);
        let sheet = workbook(&c);
        for row in [8, 16, 24] {
            assert_eq!(sheet.get_value((row - 1, 10)).unwrap().to_string(), "2/100");
            assert!(
                sheet
                    .get_value((row - 1, 6))
                    .unwrap()
                    .to_string()
                    .contains("100x100m")
            );
        }
        assert_eq!(fs::read(&c.coverage.template_path).unwrap(), original);
    }
    book.sheet_mut(0).unwrap().cell_mut("G16").set_blank();
    save(&book, &c);
    let error = format!("{:#}", review(&c).unwrap_err());
    assert!(
        error.contains("LTE od riadka 16") && error.contains("Celkový počet"),
        "{error}"
    );
    let sheet = book.sheet_mut(0).unwrap();
    sheet
        .cell_mut("G16")
        .set_value("Celkový počet zón 100 × 100 m/obyvateľov");
    sheet.cell_mut("K16").set_formula("1+1");
    save(&book, &c);
    let error = format!("{:#}", review(&c).unwrap_err());
    assert!(error.contains("vzorec na riadku 16"), "{error}");
}

#[test]
fn point_template_follows_network_columns_and_has_one_row_per_visit() {
    use calamine::DataType;
    let dir = tempdir().unwrap();
    let mut c = config(&dir, FIVE);
    c.mode = Some(Mode::Points);
    c.coverage.technology = Technology::Nsa;
    c.coverage.radius_m = 15.;
    c.coverage.template_path = template(&dir, true);
    c.input_file_paths = vec![c.file_path.clone(), put(&dir, "visit2.csv", FIVE)];
    c.coverage.lte.input_file_paths = vec![
        put(&dir, "lte.csv", format!("{HEAD}\n{NEXT}")),
        put(&dir, "lte2.csv", format!("{HEAD}\n{FIRST}")),
    ];
    process(&c);
    let sheet = workbook(&c);
    let at = |x, y| sheet.get_value((y - 1u32, x - 1u32)).unwrap();
    assert_eq!(at(3, 5).to_string(), "10.9.2026");
    assert_eq!(at(7, 5).as_f64(), Some(-175.));
    assert_eq!(at(8, 5).as_f64(), Some(-20.));
    assert_eq!(at(11, 5).as_f64(), Some(-92.));
    assert_eq!(at(13, 5).as_f64(), Some(2120.));
    assert_eq!(at(14, 5).to_string(), "yes");
    assert_eq!(at(14, 6).to_string(), "no");
}
#[test]
fn recognizable_template_layouts_cannot_silently_change_the_meaning_of_columns() {
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    let fields = |path: &str, cell: &str, label: &str| {
        let mut book = umya_spreadsheet::reader::xlsx::read(path).unwrap();
        book.sheet_mut(0).unwrap().cell_mut(cell).set_value(label);
        umya_spreadsheet::writer::xlsx::write(&book, path).unwrap();
    };
    let files = destinations(&c);
    for path in &files {
        fs::write(path, "original").unwrap();
    }
    fields(&c.coverage.template_path, "D8", "Nepokryté zóny (%)");
    failure(&c, "Zapni Protokol DB");
    fields(&c.coverage.template_path, "D8", "Zóny vonku (%)");
    c.coverage.db = true;
    failure(&c, "Vypni Protokol DB");
    fields(&c.coverage.template_path, "D8", "Vonkajšie prostredie");
    failure(&c, "Vypni Protokol DB");
    for path in &files {
        assert_eq!(contents(path), "original");
    }
    let mut c = config(&dir, FIVE);
    c.mode = Some(Mode::Points);
    c.coverage.technology = Technology::Sa;
    c.coverage.radius_m = 15.;
    c.coverage.template_path = template(&dir, true);
    fields(&c.coverage.template_path, "J4", "NR v LTE");
    failure(&c, "stĺpec NR pre NSA");
}

#[test]
fn invalid_template_or_cancel_before_commit_preserves_all_existing_files() {
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    let files = destinations(&c);
    for f in &files {
        fs::write(f, "original").unwrap();
    }
    let stop = Cancellation::default();
    let r = measurements::run_cancellable(
        &c,
        &|_, percent| {
            if percent == 99 {
                stop.cancel();
            }
        },
        &stop,
    );
    assert!(r.is_err() && stop.is_cancelled());
    for f in &files {
        assert_eq!(contents(f), "original");
    }
    let mut book = umya_spreadsheet::reader::xlsx::read(&c.coverage.template_path).unwrap();
    book.sheet_mut(0)
        .unwrap()
        .cell_mut("D25")
        .set_formula("1+1");
    umya_spreadsheet::writer::xlsx::write(&book, &c.coverage.template_path).unwrap();
    let error = measurements::inspect(&c, &[], &|_| {}, &Cancellation::default()).unwrap_err();
    assert!(matches!(
        error.downcast_ref::<measurements::CoverageInput>(),
        Some(measurements::CoverageInput::Template)
    ));
    assert!(format!("{error:#}").contains("vzorec na riadku 25"));
    failure(&c, "vzorec");
    c.coverage.template_path = template(&dir, true);
    failure(&c, "Meraná obec");
    for f in &files {
        assert_eq!(contents(f), "original");
    }
    c.coverage.workbook_path = c.coverage.template_path.clone();
    failure(&c, "prepísať vstupný súbor");
    c.coverage.workbook_path.clear();
    c.output_zones_file_path = c.coverage.grid_file_path.clone();
    failure(&c, "prepísať vstupný súbor");
    c.output_zones_file_path = c.coverage.lte.input_file_paths[0].clone();
    failure(&c, "prepísať vstupný súbor");
}
#[test]
fn actual_cli_rejects_bad_modes_and_does_not_replace_its_own_config_with_xlsx() {
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    let exe = env!("CARGO_BIN_EXE_measure");
    let config_file = dir.path().join("config.json");
    let cli = |c: &Config| {
        fs::write(&config_file, serde_json::to_string(c).unwrap()).unwrap();
        Command::new(exe).arg(&config_file).output().unwrap()
    };
    let output = cli(&c);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let s: Summary = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(s.coverage_stats[0].residents_outside_percent, Some(90.));
    assert_eq!(existing_outputs(&c).unwrap().len(), 3);
    let alias = dir.path().join("alias.xlsx");
    fs::hard_link(&config_file, &alias).unwrap();
    c.coverage.workbook_path = alias.to_str().unwrap().into();
    let output = cli(&c);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("konfiguráciu"));
    let _: Config = serde_json::from_str(&fs::read_to_string(&config_file).unwrap()).unwrap();
    let bad = put(&dir, "mode.json", r#"{"mode":"abc"}"#);
    let output = Command::new(exe).arg(bad).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown variant"));
}

#[test]
fn continuous_files_match_single_drive_even_when_cut_falls_between_recordings() {
    let dir = tempdir().unwrap();
    let data = include_str!("../../examples/meranie_5g.csv");
    let lines: Vec<_> = data.lines().collect();
    let mut c = config(&dir, data);
    c.mode = Some(Mode::Coverage);
    c.coverage.technology = Technology::Sa;
    let mut split = c.clone();
    split.input_file_paths = vec![
        put(&dir, "z-start.csv", lines[..4].join("\n")),
        put(&dir, "a-end.csv", format!("{}\n{}", lines[0], lines[4])),
    ];
    split.coverage.contiguous_files = true;
    let comparable = |s: &Summary| {
        let mut rows = read(&s.zones_file);
        for r in &mut rows {
            r.remove("Source");
            r.remove("Row");
        }
        rows
    };
    for cut in [false, true] {
        if cut {
            c.time_windows = vec![TimeWindow {
                start: "10.9.2026 14:00:20".into(),
                end: "10.9.2026 14:00:20".into(),
            }];
            split.time_windows = c.time_windows.clone();
        }
        let whole = process(&c);
        let parts = process(&split);
        assert_eq!(whole.excluded_zones, usize::from(cut));
        assert_eq!(parts.excluded_zones, whole.excluded_zones);
        assert_eq!(whole.coverage_stats, parts.coverage_stats);
        assert_eq!(comparable(&whole), comparable(&parts));
        let out = read(&parts.zones_file);
        let last = row(&out, "segment_4", "1");
        assert_eq!(last["Source"], "a-end.csv");
        assert_eq!(last["Row"], "2");
    }
    split.zone_mode = "center".into();
    failure(&split, "časti jednej jazdy");
}

#[test]
fn longer_return_trip_does_not_reverse_the_start_of_the_first_recording() {
    let dir = tempdir().unwrap();
    let drive = |return_trip: bool| {
        let hour = if return_trip { 15 } else { 14 };
        let mut text = vec![HEAD.to_string()];
        for i in 0..if return_trip { 58 } else { 50 } {
            let at = if return_trip { 57 - i } else { i };
            text.push(format!(
                "10.9.2026;{hour}:00:{i:02};48.14;{};231;1;11;800000000;-99;2;no;60",
                17.1 + at as f64 * 0.00027
            ));
        }
        text.join("\n")
    };
    let mut c = config(&dir, &drive(false));
    c.input_file_paths = vec![c.file_path.clone(), put(&dir, "return.csv", drive(true))];
    c.mode = Some(Mode::Coverage);
    let s = process(&c);
    assert_eq!(s.unique_zones, 12);
    let rows = read(&s.zones_file);
    let first = row(&rows, "segment_0", "1");
    assert!((first["Longitude"].parse::<f64>().unwrap() - 17.1).abs() < 0.0001);
    assert_eq!(first["Source"], "merania.csv");
}

#[test]
fn coverage_recognizes_reference_signals_without_channel_or_ssref() {
    let dir = tempdir().unwrap();
    for signal in [
        "SS_PBCH", "SSS", "SSS_PBCH", "DM_RS", "PBCH", "PSS", "SS", "NRSS",
    ] {
        let header = HEAD.replace("RSRP;SINR", &format!("{signal}-RSRP;{signal}-SINR"));
        let mut c = config(&dir, &format!("{header}\n{NEXT}"));
        let schema = measurements::preview(&c.file_path).unwrap();
        assert_eq!(schema.technology, "5g");
        c.mode = Some(Mode::Coverage);
        c.coverage.technology = Technology::Sa;
        let s = process(&c);
        let rows = read(&s.zones_file);
        assert_eq!(rows[0]["Power_column"], format!("{signal}-RSRP"));
        assert_eq!(rows[0]["SINR_column"], format!("{signal}-SINR"));
        let power = &rows[0]["Power_column"];
        let quality = &rows[0]["SINR_column"];
        assert_eq!(rows[0][power], "-102.00");
        assert_eq!(rows[0][quality], "3.00");
        assert_eq!(rows[1][power], "-175.00");
        assert_eq!(rows[1][quality], "-20.00");
        for field in [
            "RSRP",
            "SINR",
            "SSS-RSRP",
            "SSS-SINR",
            "SS_PBCH-RSRP",
            "SS_PBCH-SINR",
        ] {
            if field != power && field != quality {
                assert_eq!(rows[1][field], "", "unexpected {field} for {signal}");
            }
        }
        assert_eq!(rows[0]["Outside"], "yes");
    }
}

#[test]
fn custom_signal_headers_survive_projection_and_an_unmapped_quality_stays_empty() {
    let dir = tempdir().unwrap();
    let csv = format!("{HEAD}\n{NEXT}").replace("RSRP;SINR", "Scanner A;Scanner B");
    let mut c = area(&dir, &csv);
    c.column_mapping_names = HashMap::from([
        ("rsrp".into(), "Scanner A".into()),
        ("sinr".into(), "Scanner B".into()),
    ]);
    c.output_columns.zones = Some(
        ["MNC", "Scanner A", "Scanner B", "RSRP", "SINR"]
            .map(String::from)
            .to_vec(),
    );
    let rows = read(&process(&c).zones_file);
    assert_eq!(rows[0]["Scanner A"], "-102.00");
    assert_eq!(rows[0]["Scanner B"], "3.00");
    assert_eq!(rows[1]["Scanner A"], "-175.00");
    assert_eq!(rows[1]["Scanner B"], "-20.00");
    assert_eq!(rows[1]["RSRP"], "");
    assert_eq!(rows[1]["SINR"], "");
    c.coverage.use_sinr = false;
    c.column_mapping_names.remove("sinr");
    c.output_columns.zones = None;
    let rows = read(&process(&c).zones_file);
    assert_eq!(rows[1]["Scanner A"], "-175.00");
    assert_eq!(rows[1]["SINR_column"], "");
    assert_eq!(rows[1]["SINR"], "");
}

#[test]
fn a_single_5g_mapping_override_selects_its_partner_or_reports_it_missing() {
    let dir = tempdir().unwrap();
    let mut c = area(&dir, FIVE);
    c.coverage.technology = Technology::Sa;
    for (field, col) in [("rsrp", "SSS-RSRP"), ("sinr", "SSS-SINR")] {
        c.column_mapping_names = HashMap::from([(field.into(), col.into())]);
        let rows = read(&process(&c).zones_file);
        assert_eq!(rows[0]["Power_column"], "SSS-RSRP");
        assert_eq!(rows[0]["SINR_column"], "SSS-SINR");
        assert_eq!(rows[0]["SINR"], "-1.00");
        assert_eq!(rows[0]["SSS-RSRP"], "-118.00");
        assert_eq!(rows[0]["Outside"], "no");
        assert_eq!(rows[1]["SSS-RSRP"], "-175.00");
        assert_eq!(rows[1]["SSS-SINR"], "-20.00");
        assert_eq!(rows[1]["SS_PBCH-RSRP"], "");
        assert_eq!(rows[1]["SS_PBCH-SINR"], "");
    }
    c.column_mapping_names
        .insert("rsrp".into(), "SS_PBCH-RSRP".into());
    failure(&c, "rozdielnym signálom");
    c.coverage.use_sinr = false;
    assert_eq!(read(&process(&c).zones_file)[0]["SINR"], "");
    c.coverage.use_sinr = true;
    c.file_path = put(&dir, "partial.csv", FIVE.replace("SS_PBCH-SINR", "OTHER"));
    c.column_mapping_names.remove("sinr");
    failure(&c, "sinr");
}

#[test]
fn incomplete_optional_headers_are_visible_in_diagnostics() {
    let dir = tempdir().unwrap();
    let mut c = config(&dir, FIVE);
    c.mode = Some(Mode::Coverage);
    c.coverage.technology = Technology::Nsa;
    c.coverage.max_speed_kmh = Some(70.);
    c.coverage.lte.input_file_paths = vec![put(
        &dir,
        "radio.csv",
        "UTC;MCC;MNC;Flag\n1789041780;231;1;yes",
    )];
    let s = process(&c);
    let d = s.diagnostics.unwrap();
    assert!(d.warnings.iter().any(|w| w.contains("Speed")));
    assert!(d.warnings.iter().any(|w| w.contains("príznak NR")));
    assert_eq!(s.coverage_stats[0].outside, 0);
    c.coverage
        .lte
        .column_mapping_names
        .insert("nr".into(), "missing".into());
    failure(&c, "stĺpec príznaku NR");
    c.coverage
        .lte
        .column_mapping_names
        .insert("nr".into(), "Flag".into());
    assert_eq!(process(&c).diagnostics.unwrap().invalid, 0);
}

#[test]
fn prefixed_workbooks_accept_section_titles_and_keep_unrelated_content() {
    use std::io::{Read, Write};
    use zip::{ZipArchive, ZipWriter};
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    let mut book = umya_spreadsheet::reader::xlsx::read(&c.coverage.template_path).unwrap();
    let s = book.sheet_mut(0).unwrap();
    s.cell_mut("C16").set_value("2. LTE (meranie)");
    s.cell_mut("C24").set_value("3. Pokrytie 5G NR");
    s.cell_mut("B10").set_value("Filter");
    s.cell_mut("N41").set_value("x: Popis & príklad");
    let mut bytes = std::io::Cursor::new(Vec::new());
    umya_spreadsheet::writer::xlsx::write_writer(&book, &mut bytes).unwrap();
    let mut plain = ZipArchive::new(bytes).unwrap();
    let path = dir.path().join("namespaced.xlsx");
    let mut prefixed = ZipWriter::new(fs::File::create(&path).unwrap());
    // Simulate other producers that use a namespace prefix throughout.
    let tag = regex::Regex::new(r"<(/?)([a-zA-Z0-9]+)([ />])").unwrap();
    for i in 0..plain.len() {
        let mut part = plain.by_index(i).unwrap();
        if matches!(
            part.name(),
            "xl/workbook.xml" | "xl/sharedStrings.xml" | "xl/styles.xml"
        ) || part.name().starts_with("xl/worksheets/sheet")
        {
            prefixed.start_file(part.name(), part.options()).unwrap();
            let mut xml = String::new();
            part.read_to_string(&mut xml).unwrap();
            let xml = xml.replace(
                "xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"",
                "xmlns:x=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"",
            );
            prefixed
                .write_all(tag.replace_all(&xml, "<${1}x:$2$3").as_bytes())
                .unwrap();
        } else {
            prefixed.raw_copy_file(part).unwrap();
        }
    }
    drop(prefixed.finish().unwrap());
    c.coverage.template_path = path.to_str().unwrap().into();
    let original = fs::read(&path).unwrap();
    process(&c);
    assert_eq!(fs::read(path).unwrap(), original);
    let sheet = workbook(&c);
    assert_eq!(
        sheet.get_value((40, 13)).unwrap().to_string(),
        "x: Popis & príklad"
    );
    assert_eq!(sheet.get_value((24, 3)).unwrap().to_string(), "0.5");
}

#[test]
fn utc_only_station_writes_the_same_local_timestamp_to_csv_and_excel() {
    let dir = tempdir().unwrap();
    let mut c = config(
        &dir,
        "UTC;Latitude;Longitude;MCC;MNC;PCI;Frequency;RSRP;SINR\n2026-09-10T12:05:06.123Z;48.14;17.10075;231;1;10;806000000;-99;6",
    );
    c.mode = Some(Mode::Points);
    c.coverage.template_path = template(&dir, true);
    let rows = read(&process(&c).zones_file);
    let sheet = workbook(&c);
    assert_eq!(rows[0]["Date"], "10.09.2026");
    assert_eq!(rows[0]["Time"], "14:05:06.123");
    assert_eq!(
        sheet.get_value((4, 2)).unwrap().to_string(),
        rows[0]["Date"]
    );
    assert_eq!(
        sheet.get_value((4, 3)).unwrap().to_string(),
        rows[0]["Time"]
    );
}

#[test]
fn inspection_uses_the_real_rules_and_does_not_guess_ambiguous_networks() {
    use measurements::inspect;
    let dir = tempdir().unwrap();
    let raw = NEXT.replace("231;01", ";");
    let mut c = area(
        &dir,
        &format!("{HEAD}\n{raw}\n{}\n{SECOND}", raw.replace("48.14", "")),
    );
    let rule = put(
        &dir,
        "off.txt",
        r#"("MCC" = 231 AND "MNC" = 1);("Frequency" = 801000000-811000000)"#,
    );
    let alt = put(
        &dir,
        "conflict.txt",
        r#"("MCC" = 231 AND "MNC" = 6);("Frequency" = 806000000)"#,
    );
    let check = |cfg: &Config, inactive: &[String]| {
        inspect(cfg, inactive, &|_| {}, &Cancellation::default()).unwrap()
    };
    let (review, version) = check(&c, std::slice::from_ref(&rule));
    assert_eq!(
        (review.read, review.assignments, review.unassigned),
        (3, 1, 1)
    );
    assert!(review.needs_confirmation());
    let issue = review.issues.values().next().unwrap();
    assert_eq!(issue.examples[0].row, 3);
    assert!(issue.examples[0].value.is_empty());
    assert_eq!(issue.column, "Latitude");
    assert_eq!(review.source_rows, vec![3]);
    assert_eq!(review.suggestions.len(), 1);
    let repair = &review.suggestions[0];
    assert_eq!((repair.network, repair.recovered), ((231, 1), 1));
    let row = &repair.examples[0];
    assert_eq!((row.row, row.hz), (2, Some(806_000_000.)));
    assert!(check(&c, &[rule.clone(), alt]).0.suggestions.is_empty());
    assert_eq!(version, measurements::InputVersion::read(&c).unwrap());
    assert!(existing_outputs(&c).unwrap().is_empty());
    c.filter_paths = Some(vec![rule]);
    let (fixed, updated) = check(&c, &[]);
    assert_ne!(version, updated);
    assert_eq!(
        (
            fixed.assignments,
            fixed.unassigned,
            fixed.networks[&(231, 1)]
        ),
        (2, 0, 2)
    );
    assert_eq!(fixed.sites, process(&c).unique_zones);
}

#[test]
fn staged_output_is_retryable_and_never_implicitly_overwrites() {
    let dir = tempdir().unwrap();
    let mut c = area(&dir, &format!("{HEAD}\n{FIRST}\n{SECOND}"));
    let (summary, layers, draft) =
        measurements::calculate_with_map(&c, &|_| {}, &Cancellation::default()).unwrap();
    assert_eq!(summary.unique_zones, 2);
    assert_eq!(layers.iter().filter(|l| !l.combined()).count(), 4);
    assert_eq!(layers.iter().filter(|l| l.combined()).count(), 1);
    assert!(existing_outputs(&c).unwrap().is_empty());
    let original = process(&c);
    let expected = fs::read(&original.zones_file).unwrap();
    c.output_zones_file_path = dir.path().join("new.csv").to_str().unwrap().into();
    c.output_stats_file_path = put(&dir, "report.csv", "before");
    let stop = Cancellation::default();
    stop.cancel();
    assert!(draft.save(&c, &[], &[], &stop).is_err());
    assert!(draft.save(&c, &[], &[], &Cancellation::default()).is_err());
    assert!(!Path::new(&c.output_zones_file_path).exists());
    assert_eq!(
        fs::read_to_string(&c.output_stats_file_path).unwrap(),
        "before"
    );
    let replace = existing_outputs(&c).unwrap();
    let mut changed = c.clone();
    changed.coverage.building_db = 8.;
    assert!(draft.config().same_review(&changed));
    assert!(
        draft
            .save(&changed, &replace, &[], &Cancellation::default())
            .is_err()
    );
    draft
        .save(&c, &replace, &[], &Cancellation::default())
        .unwrap();
    assert_eq!(fs::read(&c.output_zones_file_path).unwrap(), expected);
    assert_eq!(
        fs::read(&c.output_stats_file_path).unwrap(),
        fs::read(&original.stats_file).unwrap()
    );
    c.output_zones_file_path = c.file_path.clone();
    assert!(
        draft
            .save(&c, &[c.file_path.clone()], &[], &Cancellation::default())
            .is_err()
    );
}

#[test]
fn inspection_separates_unresolved_rows_and_cancels_while_opening_the_input() {
    use measurements::{Activity, inspect, inspect_filter};
    let d = tempdir().unwrap();
    let raw = NEXT.replace("231;01", ";");
    let other = raw.replace("806000000", "811000000");
    let c = area(&d, &format!("{HEAD}\n{raw}\n{other}"));
    let rule = put(
        &d,
        "test.txt",
        r#"("MCC" = 231 AND "MNC" = 1);("Frequency" = 801000000-811000000)"#,
    );
    let broken = put(&d, "broken.txt", "Invalid");
    let decoded = inspect_filter(&rule).unwrap();
    let test = &decoded.groups[0][0];
    assert!(test.physical_frequency());
    assert_eq!((test.lo, test.hi), (801_000_000., 811_000_000.));
    let events = Mutex::new(vec![]);
    let (review, _) = inspect(
        &c,
        &[rule, broken],
        &|event| {
            if let Activity::File(Some(file)) = event {
                events.lock().unwrap().push(file);
            }
        },
        &Cancellation::default(),
    )
    .unwrap();
    assert_eq!(
        events.into_inner().unwrap(),
        [c.coverage.grid_file_path.clone(), c.file_path.clone()]
    );
    assert!(review.blocked.is_some());
    assert_eq!(review.unassigned, 2);
    assert_eq!(review.suggestions.len(), 1);
    assert_eq!(review.suggestions[0].examples[0].row, 2);
    assert_eq!(review.examples.len(), 1);
    assert_eq!(review.examples[0].row, 3);
    let stop = Cancellation::default();
    let result = inspect(
        &c,
        &[],
        &|event| {
            if matches!(event, Activity::File(Some(path)) if path==c.file_path) {
                stop.cancel();
            }
        },
        &stop,
    );
    assert!(result.is_err() && stop.is_cancelled());
    assert!(existing_outputs(&c).unwrap().is_empty());
}

#[test]
fn separate_protocol_writes_only_the_workbook_and_keeps_cli_tables_unchanged() {
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    let source = fs::read(&c.coverage.template_path).unwrap();
    for db in [false, true] {
        c.coverage.db = db;
        let cli = process(&c);
        let reference = workbook(&c);
        let paths = destinations(&c);
        for path in &paths[..2] {
            fs::write(path, "predošlý výpočet").unwrap();
        }
        let phases = std::sync::Mutex::new(Vec::new());
        let (s, draft) = measurements::calculate_protocol(
            &c,
            &|a| {
                if let measurements::Activity::Phase(name, _) = a {
                    phases.lock().unwrap().push(name);
                }
            },
            &Cancellation::default(),
        )
        .unwrap();
        assert!(draft.protocol_only());
        assert_eq!(s.workbook_rows.len(), 12);
        for line in &s.workbook_rows {
            let measurements::WorkbookRow::Area { row, stats } = line else {
                panic!("expected municipality")
            };
            let share = if db {
                stats.zones - stats.inside
            } else {
                stats.outside
            } as f64
                / stats.zones as f64;
            let share_people = if db {
                stats.residents - stats.residents_inside
            } else {
                stats.residents_outside
            } as f64
                / stats.residents as f64;
            let cell = |col| reference.get_value((*row - 1, col)).unwrap();
            assert_eq!(cell(3), &calamine::Data::Float(share));
            assert_eq!(
                cell(if db { 6 } else { 7 }),
                &calamine::Data::Float(share_people)
            );
        }
        assert!(
            serde_json::to_value(&s)
                .unwrap()
                .get("workbook_rows")
                .is_none()
        );
        assert_eq!(s.coverage_stats, cli.coverage_stats);
        assert!(s.zones_file.is_empty() && s.stats_file.is_empty());
        assert_eq!(s.exported_rows, 0);
        assert!(!phases.lock().unwrap().contains(&"Export pre QGIS"));
        let target = draft.destinations(&c);
        assert_eq!(target, std::slice::from_ref(&s.workbook_file));
        assert!(target[0].ends_with(".xlsx") && !paths.contains(&target[0]));
        assert!(!Path::new(&target[0]).exists());
        assert!(draft.existing_outputs(&c, &[]).unwrap().is_empty());
        let mut other = c.clone();
        other.coverage.workbook_path = c.coverage.template_path.clone();
        assert!(
            draft
                .save(
                    &other,
                    std::slice::from_ref(&other.coverage.workbook_path),
                    &[],
                    &Cancellation::default()
                )
                .is_err()
        );
        other.coverage.workbook_path = paths[0].clone();
        assert!(
            draft
                .save(&other, &[], &[], &Cancellation::default())
                .is_err()
        );
        let cancelled = Cancellation::default();
        cancelled.cancel();
        assert!(draft.save(&c, &[], &[], &cancelled).is_err());
        assert!(!Path::new(&target[0]).exists());
        draft.save(&c, &[], &[], &Cancellation::default()).unwrap();
        assert_eq!(draft.existing_outputs(&c, &[]).unwrap(), target);
        assert!(draft.save(&c, &[], &[], &Cancellation::default()).is_err());
        other.coverage.workbook_path = target[0].clone();
        assert_eq!(workbook(&other), reference);
        for path in &paths[..2] {
            assert_eq!(fs::read_to_string(path).unwrap(), "predošlý výpočet");
        }
        assert_eq!(fs::read(&c.coverage.template_path).unwrap(), source);
    }
}

#[test]
fn protocol_review_rejects_mixed_templates_and_requires_nsa_partners() {
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    let wrong = template(&dir, true);
    let area = std::mem::replace(&mut c.coverage.template_path, wrong.clone());
    let check = |c: &Config| measurements::inspect(c, &[], &|_| {}, &Cancellation::default());
    let err = check(&c).unwrap_err();
    assert!(format!("{err:#}").contains("šablónu stanovíšť"));
    let mut station = config(&dir, FIVE);
    station.mode = Some(Mode::Points);
    station.coverage.radius_m = 15.;
    station.coverage.technology = Technology::Nsa;
    station.coverage.template_path = area;
    let err = check(&station).unwrap_err();
    assert!(format!("{err:#}").contains("šablónu obce"));
    station.coverage.template_path = wrong;
    let run =
        |cfg: &Config| measurements::calculate_protocol(cfg, &|_| {}, &Cancellation::default());
    assert!(run(&station).err().unwrap().to_string().contains("LTE"));
    station
        .coverage
        .lte
        .input_file_paths
        .push(put(&dir, "pair.csv", format!("{HEAD}\n{NEXT}")));
    check(&station).unwrap();
    let (summary, draft) = run(&station).unwrap();
    assert_eq!(
        draft.destinations(&station),
        std::slice::from_ref(&summary.workbook_file)
    );
    assert!(!Path::new(&summary.workbook_file).exists());
    station.coverage.template_path.clear();
    assert!(run(&station).is_err());
    assert!(!Path::new(&summary.workbook_file).exists());
}

#[test]
fn report_review_rejects_duplicate_area_operators_and_occupied_station_cells() {
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    let check = |c: &Config, expected: &str| {
        let e = measurements::inspect(c, &[], &|_| {}, &Cancellation::default()).unwrap_err();
        assert_eq!(
            e.downcast_ref::<measurements::CoverageInput>(),
            Some(&measurements::CoverageInput::Template)
        );
        assert!(format!("{e:#}").contains(expected), "{e:#}");
    };
    let mut book = umya_spreadsheet::reader::xlsx::read(&c.coverage.template_path).unwrap();
    book.sheet_mut(0)
        .unwrap()
        .cell_mut("C18")
        .set_value("231/1");
    umya_spreadsheet::writer::xlsx::write(&book, &c.coverage.template_path).unwrap();
    check(&c, "Duplicitná sieť 231/1 v tabuľke LTE na riadku 18");
    c = config(&dir, FIVE);
    c.mode = Some(Mode::Points);
    c.coverage.technology = Technology::Sa;
    c.input_file_paths = vec![c.file_path.clone(), put(&dir, "more.csv", FIVE)];
    c.coverage.template_path = template(&dir, true);
    let mut book = umya_spreadsheet::reader::xlsx::read(&c.coverage.template_path).unwrap();
    book.sheet_mut(0).unwrap().cell_mut("G6").set_formula("1+1");
    umya_spreadsheet::writer::xlsx::write(&book, &c.coverage.template_path).unwrap();
    check(&c, "vzorec na riadku 6");
    assert!(destinations(&c).iter().all(|p| !Path::new(p).exists()));
}

#[test]
fn sqc_fills_nsa_workbooks_for_station_and_area_with_a_separate_gsm_input() {
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    c.file_path = put(&dir, "station.sqc", romes::recording());
    c.coverage.lte.input_file_paths.clear();
    let result = process(&c);
    assert!(result.exported_zones > 0);
    assert!(!workbook(&c).is_empty());
    c.mode = Some(Mode::Points);
    c.coverage.grid_file_path.clear();
    c.coverage.gsm.input_file_paths.clear();
    c.coverage.template_path = template(&dir, true);
    c.coverage.radius_m = 100.;
    let result = process(&c);
    assert_eq!(result.exported_zones, 1);
    assert!(!workbook(&c).is_empty());
}

/// Reuse the native tests' synthetic recordings and Excel layouts in the
/// browser regression suite. No fixture is served with the public app.
#[test]
fn web_workbook_parity_fixtures() {
    let dir = tempdir().unwrap();
    let mut c = protocol(&dir);
    c.file_path = put(&dir, "station.sqc", romes::recording());
    c.coverage.lte.input_file_paths.clear();
    let output = std::env::var_os("MEASURE_WEB_FIXTURES").map(std::path::PathBuf::from);
    if let Some(target) = &output {
        fs::create_dir(target).unwrap();
        for (name, data) in [
            ("gsm.csv", GSM.to_string()),
            ("grid.csv", GRID.to_string()),
            ("lte.csv", format!("{HEAD}\n{NEXT}\n{SECOND}")),
            ("nr.csv", FIVE.to_string()),
        ] {
            fs::write(target.join(name), data).unwrap();
        }
        fs::copy(&c.file_path, target.join("station.sqc")).unwrap();
        fs::write(target.join("nr.sqc"), romes::single_scanner(true)).unwrap();
        fs::write(target.join("lte.sqc"), romes::single_scanner(false)).unwrap();
    }
    for (mode, name) in [(Mode::Area, "area"), (Mode::Points, "points")] {
        c.mode = Some(mode);
        if mode == Mode::Points {
            c.coverage.grid_file_path.clear();
            c.coverage.gsm.input_file_paths.clear();
            c.coverage.template_path = template(&dir, true);
            c.coverage.radius_m = 100.;
        }
        c.coverage.workbook_path = dir
            .path()
            .join(format!("result-{name}.xlsx"))
            .display()
            .to_string();
        let (summary, layers, draft) =
            measurements::calculate_protocol_with_map(&c, &|_| {}, &Cancellation::default())
                .unwrap();
        assert!(summary.exported_zones > 0 && !layers.is_empty());
        draft.save(&c, &[], &[], &Cancellation::default()).unwrap();
        if let Some(target) = &output {
            fs::copy(
                &c.coverage.template_path,
                target.join(format!("{name}.xlsx")),
            )
            .unwrap();
            fs::copy(
                &c.coverage.workbook_path,
                target.join(format!("result-{name}.xlsx")),
            )
            .unwrap();
            fs::write(
                target.join(format!("{name}.json")),
                serde_json::to_vec(&summary).unwrap(),
            )
            .unwrap();
        }
    }
}

#[test]
fn any_network_counts_a_zone_once_keeps_indoor_separate_and_groups_by_village() {
    use measurements::CoverageExport;
    let dir = tempdir().unwrap();
    // Two passing operators in ID 41, one passing in ID 42. The third,
    // unvisited grid cell with 100 more residents is outside the denominator.
    let overlap = NEXT.replace("231;01", "231;6").replace("-102", "-90");
    let mut c = area(
        &dir,
        &format!("{HEAD}\n{NEXT}\n{overlap}\n{NEXT}\n{SECOND}"),
    );
    c.coverage.building_db = 12.;
    let per_op = process(&c);
    assert_eq!(per_op.coverage_stats.len(), 4);
    let overall = &per_op.overall_coverage[0];
    assert_eq!(
        (
            overall.outside,
            overall.inside,
            overall.zones,
            overall.missing
        ),
        (2, 1, 2, 0)
    );
    assert_eq!(
        (
            overall.residents_outside,
            overall.residents_inside,
            overall.residents
        ),
        (100, 90, 100)
    );
    assert_eq!(
        (
            overall.outside_percent,
            overall.inside_percent,
            overall.residents_inside_percent
        ),
        (100., 50., Some(90.))
    );
    assert_eq!(per_op.municipal_coverage.len(), 2);
    assert_eq!(per_op.municipal_coverage[0].code, "0010");
    assert_eq!(per_op.municipal_coverage[1].totals.residents_inside, 0);
    assert!(!contents(&per_op.stats_file).contains("Scope"));
    let (a, b) = (contents(&per_op.zones_file), contents(&per_op.stats_file));
    let (_, layers, draft) =
        measurements::calculate_with_map(&c, &|_| {}, &Cancellation::default()).unwrap();
    let map = layers.iter().find(|l| l.combined()).unwrap();
    assert_eq!(map.points.len(), 2);
    assert_eq!(map.points[0].detail.best_network, Some((231, 6)));
    assert_eq!(map.points[1].detail.best_network, Some((231, 2)));
    assert_eq!(
        map.points[0].reading,
        Reading::Combined {
            measured: 2,
            outside: 2,
            inside: 1
        }
    );
    let save = |c: &Config| {
        draft
            .save(c, &draft.destinations(c), &[], &Cancellation::default())
            .unwrap();
    };
    save(&c);
    assert_eq!(contents(&per_op.zones_file), a);
    assert_eq!(contents(&per_op.stats_file), b);
    c.coverage_export = CoverageExport::Both;
    save(&c);
    let rows = read(&per_op.zones_file);
    assert_eq!(rows.len(), 10);
    let best = best_row(&rows, "41", "6");
    assert_eq!(best["Networks_inside"], "1");
    assert_eq!(best["RSRP"], "-90.00");
    assert_eq!(best["Samples"], "1");
    assert_eq!(best_row(&rows, "42", "2")["PCI"], "33");
    assert_eq!(read(&per_op.stats_file).len(), 7);
    c.coverage_export = CoverageExport::AnyNetwork;
    c.output_columns.zones = Some(vec!["Outside".into(), "ID".into(), "Inside".into()]);
    c.output_columns.stats = Some(vec!["KOD_OBEC".into(), "Scope".into(), "Residents".into()]);
    save(&c);
    let filtered = contents(&per_op.zones_file);
    assert!(filtered.starts_with("ID;Outside;Inside\n"));
    let reduced = contents(&per_op.stats_file);
    assert!(reduced.contains("90;0010;municipality"));
    assert_eq!(read(&per_op.zones_file).len(), 2);
    let direct = process(&c);
    assert_eq!(direct.exported_rows, 2);
    assert_eq!(contents(&direct.zones_file), filtered);
    assert_eq!(contents(&direct.stats_file), reduced);
    assert_eq!(per_op.coverage_stats, direct.coverage_stats);
    c.coverage.municipality_code = "0010".into();
    let isolated = process(&c);
    assert_eq!(isolated.overall_coverage[0].residents, 90);
    let stats = read(&isolated.stats_file);
    assert_eq!(stats.len(), 1);
    assert_eq!(stats[0]["KOD_OBEC"], "0010");
}

#[test]
fn best_operator_keeps_a_whole_measured_record_including_failures_and_exact_ties() {
    let dir = tempdir().unwrap();
    let clean = NEXT.replace("231;01", "231;6");
    let weak = SECOND.replace("-107", "-180");
    let weaker = weak.replace("-180", "-182").replace("231;2", "231;3");
    let mut c = area(&dir, &format!("{HEAD}\n{FIRST}\n{weaker}"));
    c.input_file_paths = vec![
        c.file_path.clone(),
        put(&dir, "other.csv", format!("{HEAD}\n{clean}\n{weak}")),
    ];
    c.coverage_export = measurements::CoverageExport::Both;
    let rows = read(&process(&c).zones_file);
    // Stronger network 1 failed SINR, network 6 passed.
    let best = best_row(&rows, "41", "6");
    assert_eq!(best["Source"], "other.csv");
    assert_eq!(best["Row"], "2");
    assert_eq!(best["RSRP"], "-102.00");
    assert_eq!(best["SINR"], "3.00");
    assert_eq!(best["NR_from_LTE_Outside"], "yes");
    // Both failed. Even a value below the placeholder beats a generated row.
    let failed = best_row(&rows, "42", "2");
    assert_eq!(failed["Generated"], "no");
    assert_eq!(failed["Outside"], "no");
    assert_eq!(failed["RSRP"], "-180.00");
    c.coverage.use_sinr = false;
    let rows = read(&process(&c).zones_file);
    let best = best_row(&rows, "41", "1");
    assert_eq!(best["NR_from_LTE_Outside"], "no");
    assert_eq!(best["5G NR"], "no");
    assert_eq!(best["SINR"], "-12.00");
    // Lower PLMN wins an exact tie even when its file comes last.
    fs::write(&c.input_file_paths[0], format!("{HEAD}\n{NEXT}")).unwrap();
    for _ in 0..2 {
        c.input_file_paths.reverse();
        best_row(&read(&process(&c).zones_file), "41", "1");
    }
}

#[test]
fn best_nsa_prefers_both_environments_over_stronger_outdoor_only_service() {
    let dir = tempdir().unwrap();
    let first = FIVE.lines().nth(1).unwrap().replace("-92;2", "-81;2");
    let second = first
        .replace("231;1;12", "231;2;43")
        .replace("-81;2", "-88;7")
        .replace("-118;-1", "-121;6");
    let mut c = area(
        &dir,
        &format!("{}\n{first}\n{second}", FIVE.lines().next().unwrap()),
    );
    c.coverage.technology = Technology::Nsa;
    c.coverage.building_db = 15.;
    c.coverage_export = measurements::CoverageExport::Both;
    let anchor = NEXT.replace("231;01", "231;2").replace("-102", "-91");
    c.coverage
        .lte
        .input_file_paths
        .push(put(&dir, "lte.csv", format!("{HEAD}\n{NEXT}\n{anchor}")));
    let s = process(&c);
    let rows = read(&s.zones_file);
    let best = best_row(&rows, "41", "2");
    assert_eq!(best["Networks_outside"], "2");
    assert_eq!(best["Networks_inside"], "1");
    assert_eq!(best["LTE_Inside"], "yes");
    assert_eq!(best["SS_PBCH-RSRP"], "-88.00");
    assert_eq!(best["SSS-RSRP"], "-121.00");
    assert_eq!(best["PCI"], "43");
}

#[test]
fn combined_nsa_does_not_borrow_another_networks_lte_flag() {
    let dir = tempdir().unwrap();
    let mut c = area(&dir, FIVE);
    c.coverage.technology = Technology::Nsa;
    c.coverage
        .lte
        .input_file_paths
        .push(put(&dir, "anchors.csv", format!("{HEAD}\n{SECOND}")));
    c.coverage_export = measurements::CoverageExport::AnyNetwork;
    let s = process(&c);
    assert_eq!(s.overall_coverage[0].outside, 0);
    assert_eq!(s.overall_coverage[0].missing, 0);
    assert!(read(&s.zones_file).iter().all(|r| r["Outside"] == "no"));
    fs::write(
        &c.coverage.lte.input_file_paths[0],
        format!("{HEAD}\n{SECOND}\n{NEXT}"),
    )
    .unwrap();
    let s = process(&c);
    assert_eq!(s.overall_coverage[0].outside, 1);
    assert_eq!(s.overall_coverage[0].residents_outside, 90);
}

#[test]
fn heading_comes_from_the_trip_not_the_grid_ids_or_a_different_file() {
    // The vehicle travelled east but IDs decrease in that direction.
    let dir = tempdir().unwrap();
    let mut c = area(&dir, &format!("{HEAD}\n{FIRST}\n{NEXT}\n{SECOND}"));
    c.coverage.grid_file_path = put(&dir, "reverse.csv", GRID.replace("41,1,90", "91,1,90"));
    let calculate = |cfg: &Config| {
        measurements::calculate_with_map(cfg, &|_| {}, &Cancellation::default())
            .unwrap()
            .1
    };
    let layers = calculate(&c);
    let combined = layers.iter().find(|l| l.combined()).unwrap();
    assert_eq!(combined.points[0].cell.0, 42);
    assert_eq!(combined.points[1].cell.0, 91);
    assert!(combined.points[0].east > combined.points[1].east);
    for marker in layers.iter().flat_map(|l| &l.points) {
        if marker.reading == Reading::Generated {
            assert_eq!(marker.heading, None);
        } else {
            assert!(marker.heading.unwrap().east > 0.98);
        }
    }
    let raw = measurements::read_observations(
        &measurements::MapInput {
            path: c.file_path.clone(),
            ..Default::default()
        },
        &Cancellation::default(),
    )
    .unwrap();
    assert!(
        raw.points
            .iter()
            .all(|p| p.heading == combined.points[0].heading)
    );

    c.input_file_paths = vec![
        put(&dir, "a.csv", format!("{HEAD}\n{FIRST}\n{NEXT}")),
        put(&dir, "b.csv", format!("{HEAD}\n{SECOND}")),
    ];
    let split = calculate(&c);
    assert!(!split.is_empty());
    assert!(
        split
            .iter()
            .flat_map(|l| &l.points)
            .all(|m| m.heading.is_none())
    );
    c.input_file_paths.clear();
    c.coverage.grid_file_path.clear();
    c.coverage.radius_m = 30.;
    c.mode = Some(Mode::Points);
    assert!(
        calculate(&c)
            .iter()
            .flat_map(|l| &l.points)
            .all(|m| m.heading.is_none())
    );
}

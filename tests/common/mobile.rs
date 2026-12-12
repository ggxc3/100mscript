use super::*;

fn main_source(d: &TempDir) -> Config {
    let mut c = config(
        d,
        &format!("{HEADER};UTC\n{ROW};1770000000.5\n48.14;17.10;231;2;1;50;-85;1770000000500"),
    );
    c.mobile_mode_enabled = true;
    c
}

#[test]
fn positive_wins_across_devices_on_inclusive_mixed_epoch_boundary() {
    let d = tempdir().unwrap();
    let mut c = main_source(&d);
    c.mobile_time_tolerance_ms = 500;
    c.mobile_nsa_lte_file_paths = vec![
        put(
            &d,
            "a.csv",
            "UTC;MCC;MNC;5G NR\n1770000000.5;231;1;no\n1770000000;231;2;no",
        ),
        put(
            &d,
            "b.csv",
            "prelude\nNR;MNC;MCC;UTC;Extra\nyes;01;231;1770000001000000;anything\náno;2;231;1770000001001000000;far",
        ),
    ];
    let s = process(&c);
    let rows = read(&s.zones_file);
    assert_eq!(rows[0]["5G NR"], "yes");
    assert_eq!(rows[1]["5G NR"], "no");
    assert!(s.zones_file.ends_with("_mobile_zones.csv"));
    assert!(contents(&s.stats_file).contains("a 5G NR = yes"));
    assert!(contents(&s.stats_file).ends_with("1;231;1;0\n2;231;0;1\n"));
    c.mobile_time_tolerance_ms = 499;
    assert_eq!(read(&process(&c).zones_file)[0]["5G NR"], "no");
}

#[test]
fn mobile_column_can_be_overridden_and_legacy_yes_only_does_not_remove_operators() {
    let d = tempdir().unwrap();
    let mut c = main_source(&d);
    c.mobile_nsa_lte_file_path = put(&d, "a.csv", "UTC;MCC;MNC;5GNR\n1770000000;231;1;t");
    c.mobile_nr_column_name = "Dostupnosť".into();
    c.mobile_require_nr_yes = true;
    let rows = read(&process(&c).zones_file);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["Dostupnosť"], "yes");
    assert_eq!(rows[1]["Dostupnosť"], "no");
}

#[test]
fn every_nsa_source_needs_a_usable_row() {
    let d = tempdir().unwrap();
    let mut c = main_source(&d);
    let ok = put(&d, "good.csv", "UTC;MCC;MNC;5GNR\n1770000000;231;1;1");
    for invalid in [
        "UTC;MCC;MNC;5GNR\n1770000000;231;1;unknown",
        "Date;Time;MCC;MNC;NR\n;bad;231;1;yes",
        "UTC;MCC;MNC\n1770000000;231;1",
    ] {
        let path = put(&d, "broken.csv", invalid);
        c.mobile_nsa_lte_file_paths = vec![ok.clone(), path];
        failure(&c, "broken.csv");
    }
}
#[test]
fn no_yes_across_entire_collection_is_a_clear_error() {
    let d = tempdir().unwrap();
    let mut c = main_source(&d);
    c.mobile_nsa_lte_file_path = put(&d, "n.csv", "UTC;MCC;MNC;NR\n1770000000;231;1;no");
    failure(&c, "5G NR = yes");
}
#[test]
fn unmatched_main_csv_reports_its_path_even_when_other_sources_match() {
    let d = tempdir().unwrap();
    let mut c = main_source(&d);
    c.mobile_nsa_lte_file_path = put(&d, "good.csv", "UTC;MCC;MNC;5GNR\n1770000000;231;1;1");
    for timestamp in ["", "not a time", "1770000100"] {
        let path = put(&d, "lost.csv", format!("{HEADER};UTC\n{ROW};{timestamp}"));
        c.input_file_paths = vec![c.file_path.clone(), path];
        failure(&c, "lost.csv");
    }
}

#[test]
fn common_rules_remap_both_mobile_data_sets() {
    let d = tempdir().unwrap();
    let mut c = main_source(&d);
    c.mobile_nsa_lte_file_path = put(&d, "other.csv", "UTC;MCC;MNC;5GNR\n1770000000;231;1;yes");
    c.filter_paths = Some(vec![put(&d, "shared.txt", r#""MNC"=6; "MNC"=1"#)]);
    let rows = read(&process(&c).zones_file);
    assert!(rows.iter().any(|r| r["MNC"] == "6" && r["5G NR"] == "yes"));
}

#[test]
fn synchronization_keeps_the_source_flag_but_scores_the_new_value() {
    let dir = tempdir().unwrap();
    let nsa = put(
        &dir,
        "nsa.csv",
        "UTC;MCC;MNC;5G NR\n1770000000;231;1;yes\n1770000000;231;2;no",
    );
    for (original, target) in [
        ("5G_NR", "5G NR"),
        ("5GNR", "5G NR"),
        ("5g nr", "5G NR"),
        ("5G NR", "5G NR"),
        ("NR", "5G NR"),
        ("Dostupnost", "Dostupnost"),
        ("Stav_NR", "Stav NR"),
    ] {
        let mut c = config(
            &dir,
            &format!(
                "{HEADER};UTC;{original}\n{ROW};1770000000;no\n48.14;17.10;231;2;1;50;-85;1770000000;yes"
            ),
        );
        c.mobile_mode_enabled = true;
        c.mobile_nsa_lte_file_path = nsa.clone();
        c.mobile_nr_column_name = format!("  {target}  ");
        let result = process(&c);
        let rows = read(&result.zones_file);
        assert_eq!(rows[0][target], "yes", "{original}");
        assert_eq!(rows[1][target], "no", "{original}");
        if original != target {
            assert_eq!(rows[0][original], "no");
            assert_eq!(rows[1][original], "yes");
        }
        assert!(contents(&result.stats_file).ends_with("1;231;1;0\n2;231;0;1\n"));
    }
}

use super::*;

#[test]
fn selects_individual_maximum_corrects_mnc_and_sorts_unique_alternative_pcis() {
    let d = tempdir().unwrap();
    let mut text = format!("preamble\n{LTE};PLMN;Note\n");
    for (pci, rsrp) in [(7, -130), (2, -78), (11, -79), (7, -71), (2, -85)] {
        text.push_str(&format!(
            "48.14;17.10;231;03;{pci};50;{rsrp};790000000;231/01;\"a;b\"\n"
        ));
    }
    let s = process(&frequency(&d, &text));
    assert_eq!(s.corrected_mnc, 5);
    assert_eq!(s.total_zone_rows, 1);
    let r = &read(&s.frequency_lte_file)[0];
    assert_eq!(r["MNC"], "1");
    assert_eq!(r["PCI"], "7");
    assert_eq!(r["RSRP"], "-71");
    assert_eq!(r["Pocet_merani"], "5");
    assert_eq!(r["Ostatne_PCI"], "2, 11");
    assert_eq!(r["original_excel_row"], "6");
    assert_eq!(r["Note"], "a;b");
    assert_eq!(r["Operator_sedi"], "yes");
    assert_eq!(r["Operator_sedi_BW"], "yes");
    assert!(read(&s.frequency_5g_file).is_empty());
}
#[test]
fn technology_specific_schema_and_source_are_preserved_after_merge() {
    let d = tempdir().unwrap();
    let mut c = frequency(
        &d,
        &format!("{LTE};LTE_metadata;UTC\n{ROW};790000000;old;2"),
    );
    let nr = put(
        &d,
        "5G NR.csv",
        format!("{NR};Brand;UTC\n{ROW};790000000;first;1"),
    );
    let other = put(
        &d,
        "other.csv",
        "UTC;EARFCN;Frequency;Latitude;Longitude;PCI;MCC;MNC;RSRP;Extra\n1;50;790000000;48.14;17.10;6;231;1;-90;second",
    );
    c.frequency_inputs.push(source(&nr, "5g"));
    c.frequency_inputs.push(source(&other, "lte"));
    let s = process(&c);
    assert_eq!(
        (s.unique_zones, s.unique_operators, s.total_zone_rows),
        (1, 1, 2)
    );
    let g = &read(&s.frequency_5g_file)[0];
    let l = &read(&s.frequency_lte_file)[0];
    assert_eq!(g["Zdrojovy_subor"], nr);
    assert_eq!(g["Brand"], "first");
    assert!(!g.contains_key("LTE_metadata"));
    assert_eq!(l["Zdrojovy_subor"], other);
    assert_eq!(l["Pocet_merani"], "2");
    assert_eq!(l["Extra"], "second");
    assert_eq!(l["LTE_metadata"], "");
    assert!(!l.contains_key("Brand"));
    assert!(!l.contains_key("SSRef"));
    assert_eq!(l["Ostatne_PCI"], "10");
}

#[test]
fn separate_bandwidth_for_each_technology_checks_both_edges() {
    let d = tempdir().unwrap();
    let mut c = frequency(&d, &format!("{LTE}\n{ROW};790000000"));
    let nr = put(&d, "5G.csv", format!("{NR}\n{ROW};790000000"));
    c.frequency_inputs.push(source(&nr, "5g"));
    c.filter_paths = Some(vec![put(
        &d,
        "match.txt",
        r#""MNC" = 1; ("Frequency" = 785000000-795000000)"#,
    )]);
    c.frequency_lte_bv_mhz = 5.;
    c.frequency_5g_bv_mhz = 4.999;
    let s = process(&c);
    let l = &read(&s.frequency_lte_file)[0];
    assert_eq!(l["Operator_sedi"], "yes");
    assert_eq!(l["Operator_sedi_BW"], "no");
    assert_eq!(read(&s.frequency_5g_file)[0]["Operator_sedi_BW"], "yes");
    c.filter_paths = Some(vec![put(
        &d,
        "low.txt",
        r#""MNC" = 1; ("SSRef" = 785000001-800000000)"#,
    )]);
    assert_eq!(
        read(&process(&c).frequency_lte_file)[0]["Operator_sedi_BW"],
        "no"
    );
}

#[test]
fn rule_checks_use_corrected_operator_and_never_mutate_measurements() {
    let d = tempdir().unwrap();
    let mut c = frequency(&d, &format!("{LTE};PLMN\n{ROW};790000000;231/6"));
    let rule = put(
        &d,
        "a.txt",
        r#""MNC"=6 AND "PCI"=42; ("Frequency"=790000000 AND "MNC"=6)"#,
    );
    c.filter_paths = Some(vec![rule.clone()]);
    let row = &read(&process(&c).frequency_lte_file)[0];
    assert_eq!(row["Operator_sedi"], "yes");
    assert_eq!(row["PCI"], "10");
    fs::write(&rule, r#""MNC"=6 AND "MNC"=2; ("Frequency"=790000000)"#).unwrap();
    let row = &read(&process(&c).frequency_lte_file)[0];
    assert_eq!(row["Operator_sedi"], "no");
    assert_eq!(row["MNC"], "6");
    assert_eq!(row["Operator_sedi_BW"], "no");
}

#[test]
fn earfcn_conditions_are_not_hz_probes_and_do_not_leak_into_5g() {
    let d = tempdir().unwrap();
    let mut c = frequency(&d, &format!("{LTE}\n{ROW};790000000"));
    let nr = put(&d, "nr.csv", format!("{NR}\n{ROW};790000000"));
    c.frequency_inputs.push(source(&nr, "5g"));
    let rule = put(&d, "channel.txt", r#""MNC"=1; ("EARFCN"=50)"#);
    c.filter_paths = Some(vec![rule]);
    c.frequency_lte_bv_mhz = 10.;
    let s = process(&c);
    assert_eq!(read(&s.frequency_lte_file)[0]["Operator_sedi_BW"], "yes");
    assert_eq!(read(&s.frequency_5g_file)[0]["Operator_sedi"], "no");
    c.frequency_inputs.remove(0);
    failure(&c, "EARFCN");
}
#[test]
fn plmn_ambiguity_can_be_resolved_per_source() {
    let d = tempdir().unwrap();
    let mut c = frequency(
        &d,
        &format!("{LTE};PLMN;Other PLMN\n{ROW};790000000;231/2;231/3"),
    );
    failure(&c, "Rôzne PLMN");
    c.frequency_inputs[0].plmn_column = "Other PLMN".into();
    assert_eq!(read(&process(&c).frequency_lte_file)[0]["MNC"], "3");
    c.frequency_inputs[0].plmn_column = "Unknown".into();
    failure(&c, "PLMN");
    c.frequency_inputs[0].plmn_column = "MCC".into();
    failure(&c, "Neplatná hodnota PLMN");
}
#[test]
fn invalid_options_and_channel_numbers_are_rejected() {
    let d = tempdir().unwrap();
    let c = frequency(&d, &format!("{LTE}\n{ROW};790000000"));
    for col in ["EARFCN", "NR-ARFCN", "", "invalid"] {
        let mut cfg = c.clone();
        cfg.frequency_inputs[0].frequency_column = col.to_owned();
        failure(&cfg, "Hz");
    }
    for width in [-1., f64::NAN, f64::INFINITY, f64::MAX] {
        let mut cfg = c.clone();
        cfg.frequency_lte_bv_mhz = width;
        failure(&cfg, "BW");
    }
    for (empty, custom, mobile) in [
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ] {
        let mut cfg = c.clone();
        cfg.include_empty_zones = empty;
        cfg.add_custom_operators = custom;
        cfg.mobile_mode_enabled = mobile;
        failure(&cfg, "Nezlučiteľné");
    }
    let mut cfg = c.clone();
    cfg.frequency_inputs.push(cfg.frequency_inputs[0].clone());
    failure(&cfg, "dvakrát");
    let mut cfg = c.clone();
    cfg.frequency_inputs[0].technology.clear();
    failure(&cfg, "LTE alebo 5G");
}
#[test]
fn a_source_without_a_valid_hz_value_cannot_hide_behind_good_files() {
    let d = tempdir().unwrap();
    let mut c = frequency(&d, &format!("{LTE}\n{ROW};790000000"));
    let invalid = put(
        &d,
        "invalid.csv",
        format!("{NR}\n{ROW};NaN\n{ROW};0\n{ROW};-123"),
    );
    c.frequency_inputs.push(source(&invalid, "5g"));
    failure(&c, "invalid.csv");
}
#[test]
fn reserved_headers_do_not_clobber_input_metadata() {
    let d = tempdir().unwrap();
    for col in [
        "original_excel_row",
        "Zdrojovy_subor",
        "Frekvencia_Hz",
        "__frequency_mnc",
        "Usek",
        "Pocet_merani",
    ] {
        let c = frequency(
            &d,
            &format!("{LTE};{col}\n{ROW};790000000;should-not-be-overwritten"),
        );
        failure(&c, "Rezervovaný");
    }
}
#[test]
fn optional_sinr_and_independent_mappings_allow_dissimilar_sources() {
    let d = tempdir().unwrap();
    let mut c = frequency(
        &d,
        &format!(
            "{LTE};SSS-RSRP\n{ROW};790000000;-120\n48.14;17.10;231;1;20;50;-105;790000000;-70"
        ),
    );
    let nr = put(
        &d,
        "nr.csv",
        "x;y;country;network;channel;id;power;hz\n17.10;48.14;231;2;1234;12;-89;885000000",
    );
    c.frequency_inputs.push(FrequencyInput {
        frequency_column: "hz".into(),
        ..source(&nr, "5g")
    });
    c.frequency_column_mappings.insert(
        "5g".into(),
        ["latitude", "longitude", "mcc", "mnc", "pci", "rsrp"]
            .into_iter()
            .zip(["y", "x", "country", "network", "id", "power"])
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
    );
    failure(&c, "mapovanie pre lte");
    let mut names = suggest(&preview(&c.file_path).unwrap().columns);
    names.insert("rsrp".into(), "RSRP".into());
    c.frequency_column_mappings.insert("lte".into(), names);
    let s = process(&c);
    assert_eq!(read(&s.frequency_lte_file)[0]["PCI"], "10");
    assert_eq!(read(&s.frequency_5g_file)[0]["power"], "-89");
}

#[test]
fn blank_lines_do_not_shift_the_source_number_in_frequency_exports() {
    let d = tempdir().unwrap();
    let c = frequency(&d, &format!("metadata\n{LTE}\n\n \n{ROW};806000000"));
    let rows = read(&process(&c).frequency_lte_file);
    assert_eq!(rows[0]["original_excel_row"], "5");
}

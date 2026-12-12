use super::*;

#[test]
fn preview_discards_preamble_bom_and_handles_duplicate_quoted_columns() {
    let d = tempdir().unwrap();
    let c = config(
        &d,
        &format!(
            "\u{feff}Metadata;Fake;Columns;Are;Not;Headers\r\n\r\n{HEADER};\"City;code\";Note;Note;;Next;;\r\n{ROW};\"Košice;3\";ok;two;;X;additional;;\r\n"
        ),
    );
    let s = preview(&c.file_path).unwrap();
    assert_eq!(s.header_line, 2);
    assert_eq!(s.technology, "lte");
    assert_eq!(
        &s.columns[7..],
        [
            "City;code",
            "Note",
            "Note_2",
            "column_11",
            "Next",
            "extra_col_1"
        ]
    );
    let rows = read(&process(&c).zones_file);
    assert_eq!(rows[0]["City;code"], "Košice;3");
    assert_eq!(rows[0]["Note_2"], "two");
}

#[test]
fn preview_is_bounded_and_full_run_still_reads_late_plmn() {
    let d = tempdir().unwrap();
    let text = format!(
        "{LTE}\n{ROW};790000000\n{}\n{ROW};810000000;231/06\n",
        " ".repeat(1 << 20)
    );
    let c = frequency(&d, &text);
    assert_eq!(preview(&c.file_path).unwrap().columns.len(), 8);
    let summary = process(&c);
    assert_eq!(summary.corrected_mnc, 1);
    let rows = read(&summary.frequency_lte_file);
    assert_eq!(rows[1]["MNC"], "6");
    assert_eq!(rows[1]["extra_col_1"], "231/06");
    assert_eq!(rows[1]["original_excel_row"], "4");
}

#[test]
fn empty_and_overlong_headers_fail_with_readable_error() {
    let d = tempdir().unwrap();
    for csv in ["".to_string(), "   \n".into(), "x".repeat(1_048_577)] {
        let c = config(&d, &csv);
        assert!(preview(&c.file_path).is_err());
    }
}

#[test]
fn central_european_encoding_round_trips_including_quoted_text() {
    let d = tempdir().unwrap();
    let c = config(&d, "");
    for codec in [encoding_rs::WINDOWS_1250, encoding_rs::ISO_8859_2] {
        let text = format!("{HEADER};Poznámka\n{ROW};\"Čadca; Žilina a Šaľa\"\n");
        fs::write(&c.file_path, codec.encode(&text).0).unwrap();
        assert!(preview_as(&c.file_path, Encoding::Utf8).is_err());
        assert_eq!(
            read(&process(&c).zones_file)[0]["Poznámka"],
            "Čadca; Žilina a Šaľa"
        );
    }
}
#[test]
fn manual_charset_overrides_ambiguous_input() {
    let d = tempdir().unwrap();
    let mut c = config(&d, "");
    let mut bytes = format!("{HEADER};Text\n{ROW};").into_bytes();
    bytes.push(0xe8);
    fs::write(&c.file_path, bytes).unwrap();
    for (encoding, expected) in [(Encoding::Latin1, "è"), (Encoding::Windows1250, "č")] {
        c.encoding_overrides.insert(c.file_path.clone(), encoding);
        assert_eq!(read(&process(&c).zones_file)[0]["Text"], expected);
    }
}

#[test]
fn union_aligns_aliases_in_different_order_and_preserves_earliest_record() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{HEADER};UTC;A\n{ROW};2;later"));
    let other = put(
        &d,
        "sever.csv",
        "UTC;SS-RSRP;MNC;MCC;PCI;Lat;Lng;EARFCN;B\n1;-80;1;231;10;48.14;17.10;50;first",
    );
    c.input_file_paths = vec![c.file_path.clone(), other];
    let rows = read(&process(&c).zones_file);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["B"], "first");
    assert_eq!(rows[0]["A"], "");
    assert_eq!(rows[0]["Riadky_v_zone"], "1,2");
    assert_eq!(
        rows[0].get("RSRP").or(rows[0].get("SS-RSRP")).unwrap(),
        "-85.00"
    );
}
#[test]
fn mapping_is_validated_for_every_source() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("{HEADER}\n{ROW}"));
    let s = preview(&c.file_path).unwrap();
    let names = suggest(&s.columns);
    validate_mapping(&s, &names, None).unwrap();
    let broken = put(
        &d,
        "chyba.csv",
        format!("{}\n{ROW}", HEADER.replace("PCI", "missing")),
    );
    c.input_file_paths = vec![c.file_path.clone(), broken];
    failure(&c, "chyba.csv");
    failure(&c, "pci");
}
#[test]
fn explicit_index_mapping_works_for_unfamiliar_headers() {
    let d = tempdir().unwrap();
    let mut c = config(&d, &format!("A;B;C;D;E;F;G\n{ROW}"));
    for (i, key) in [
        "latitude",
        "longitude",
        "mcc",
        "mnc",
        "pci",
        "frequency",
        "rsrp",
    ]
    .iter()
    .enumerate()
    {
        c.column_mapping.insert((*key).into(), i);
    }
    assert_eq!(read(&process(&c).zones_file)[0]["G"], "-90.00");
    c.column_mapping.insert("pci".into(), 800);
    failure(&c, "mimo rozsahu");
}

#[test]
fn very_wide_line_does_not_silently_truncate_the_rest_of_a_file() {
    let dir = tempdir().unwrap();
    let text = format!(
        "{LTE}\n{ROW};790000000\n{}\n{ROW};800000000\n",
        " ".repeat(16 * 1024 * 1024 + 1)
    );
    let c = frequency(&dir, &text);
    let result = read(&process(&c).frequency_lte_file);
    assert_eq!(result.len(), 2);
    assert_eq!(result[1]["original_excel_row"], "4");
}

#[test]
fn streamed_records_preserve_multibyte_text_and_crlf_across_block_boundaries() {
    for tail in ["žltý", "\r\n"] {
        let dir = tempdir().unwrap();
        let mut text = format!("{LTE};Text\r\n{ROW};790000000;sample\r\n{ROW};810000000;");
        text.push_str(&"a".repeat((1 << 20) - 1 - text.len()));
        text.push_str(tail);
        if !text.ends_with('\n') {
            text.push_str("\r\n");
        }
        text.push_str(&format!("{ROW};850000000;end"));
        let c = frequency(&dir, &text);
        let rows = read(&process(&c).frequency_lte_file);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2]["original_excel_row"], "4");
        assert_eq!(rows[2]["Text"], "end");
        assert!(rows[1]["Text"].ends_with(tail.trim()));
    }
}

#[test]
fn a_legacy_character_beyond_the_preview_uses_the_same_encoding_for_the_entire_file() {
    let dir = tempdir().unwrap();
    let mut raw = format!("{HEADER};Text\n{}\n{ROW};", " \n".repeat(530_000)).into_bytes();
    raw.extend_from_slice(&encoding_rs::WINDOWS_1250.encode("Žilina").0);
    let mut c = config(&dir, "");
    fs::write(&c.file_path, raw).unwrap();
    assert_eq!(preview(&c.file_path).unwrap().encoding, "utf-8");
    assert_eq!(read(&process(&c).zones_file)[0]["Text"], "Žilina");
    c.encoding_overrides
        .insert(c.file_path.clone(), Encoding::Utf8);
    assert!(run(&c, &|_, _| {}).is_err());
    assert_eq!(read(&outputs(&c)[0])[0]["Text"], "Žilina");
}

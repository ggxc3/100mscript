use super::*;
use std::fmt::Write as _;

// Krilla writes the page dictionaries outside the compressed content streams.
// Check the saved file too, so a correct preview alone cannot pass this test.
fn pdf_pages(bytes: &[u8]) -> usize {
    regex::bytes::Regex::new(r"/Type\s*/Page\b")
        .unwrap()
        .find_iter(bytes)
        .count()
}

fn map_count(w: &Window, n: usize) {
    let node = w.find("pdf-map-count");
    let summary = node.label().unwrap();
    assert!(summary.starts_with(&format!("{n} ")), "{summary}");
}

// Synthesise a small two-dimensional trip. All measurements, population
// counts and network results are artificial. The map is the built-in atlas.
fn area_view(cx: &mut TestAppContext) -> View {
    let v = View::open(cx, (1370., 938.), &[]);
    let grid = v.files.path().join("mriezka.csv");
    let csv = v.files.path().join("ukazka.csv");
    let mut definition = "ID,POCET_OBYV,KOD_OBEC,X_UTM,Y_UTM\n".to_owned();
    let mut id = 0;
    for x in -9i32..=9 {
        let y = if x < 0 { x / 2 + 1 } else { x / 3 + 1 };
        let offsets = if x.abs() < 3 {
            vec![y - 2, y - 1, y, y + 1, y + 2]
        } else {
            vec![y, y + 1]
        };
        for offset in offsets {
            id += 1;
            writeln!(
                definition,
                "{id},{},000001,{},{}",
                (id * 17) % 47,
                226300 + 100 * x,
                5360000 + 100 * offset
            )
            .unwrap();
        }
    }
    std::fs::write(&grid, &definition).unwrap();
    let reference =
        engine::ReferenceGrid::read(grid.to_str().unwrap(), "", &Default::default()).unwrap();
    let [a, _, b, _] = reference.corners();
    let mut cells = Vec::new();
    reference.visit(a, b, |c| cells.push(c));
    cells.sort_by_key(|c| c.id);
    assert_eq!(cells.len(), id);
    let mut input =
        "Date;Time;Latitude;Longitude;MCC;MNC;PCI;Frequency;RSRP;SINR;5G NR;Speed\n".to_owned();
    for cell in cells {
        let (lat, lon) = cell.coordinates();
        let k = cell.id;
        for mnc in [1, 2, 3, 6] {
            if k % 11 == mnc {
                continue;
            }
            let power = if k % 7 == 0 || k == 3 {
                -115
            } else {
                -83 - ((k * 17 + mnc * 11) % 37) as i32
            };
            writeln!(
                input,
                "10.9.2026;14:{k:02}:00;{lat:.7};{lon:.7};231;{mnc};{};806000000;{power};5;yes;18",
                10 * mnc
            )
            .unwrap();
        }
    }
    std::fs::write(&csv, input).unwrap();
    v.frame(cx, |w, cx| {
        v.desktop.update(cx, |app, cx| {
            theme(false, cx);
            app.choose(Mode::Area, w, cx);
            app.filters[Mode::Area as usize].disable_auto = true;
            app.add(List::Main, vec![csv], w, cx);
            app.set_grid(grid.to_str().unwrap().into(), w, cx);
        })
    });
    v.settings(cx);
    v.frame(cx, |w, cx| replace(w, cx, "Útlm budovy", "17"));
    v.calculate(cx);
    v
}

fn save_sample(dir: &Path) {
    // Opt-in local PDF inspection. Never write into a fixture or overwrite a file.
    if let Some(target) = std::env::var_os("MEASURE_PDF_SAMPLE_DIR") {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let copy = Path::new(&target).join(entry.file_name());
            if !copy.exists() {
                std::fs::copy(entry.path(), copy).unwrap();
            }
        }
    }
}

#[gpui_kit::test]
fn editable_combined_view_is_captured_in_a_separate_pdf_and_can_be_reopened(
    cx: &mut TestAppContext,
) {
    let v = area_view(cx);
    v.frame(cx, |w, cx| {
        let done = v.desktop.read(cx).result.as_ref().unwrap();
        assert_eq!(done.summary.overall_coverage[0].zones, 53);
        w.click(("overall-map", 0usize), cx);
        w.click("map-style", cx);
        w.click(("style-shape", 2usize), cx);
        w.click(("style-more", 0usize), cx);
        w.click(("style-more", 1usize), cx);
        w.click("style-direction", cx);
        w.click("style-across", cx);
        w.click(("style-swatch", 0usize), cx);
        w.click("style-highlight", cx);
        w.click("style-done", cx);
        w.click("map-pdf", cx);
    });
    let pdf = v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Pdf);
        let done = app.result.as_ref().unwrap();
        let snapshot = done.snapshot.as_ref().unwrap();
        map_count(w, 5);
        assert!(snapshot.description().contains("Aspoň jedna sieť"));
        assert!(snapshot.counts().contains("53 / 53"));
        let path = PathBuf::from(value(&done.pdf.as_ref().unwrap().path, cx));
        replace(w, cx, "Organizácia", "Ukážka  ·  Syntetické údaje");
        replace(w, cx, "Miesto merania", "Modra (modelový príklad)");
        replace(w, cx, "Termín merania", "10.09.2026");
        replace(w, cx, "Číslo protokolu", "VZOR-2026-01");
        w.click("pdf-edit-map", cx);
        w.click("map-to-pdf", cx);
        w.click("pdf-export", cx);
        path
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Results, "{:?}", app.error);
        assert!(w.try_find("pdf-open").is_some());
        assert!(
            app.unsaved(),
            "saving a PDF must not mark the CSVs as saved"
        );
        let bytes = std::fs::read(&pdf).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert_eq!(pdf_pages(&bytes), 6);
        assert!(bytes.len() > 10_000);
        assert!(!bytes.windows(4).any(|s| s == b"/tmp"));
        save_sample(v.files.path());
        w.click("results-pdf", cx);
        w.click("pdf-export", cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        assert_eq!(v.desktop.read(cx).collisions, [pdf.to_str().unwrap()]);
        w.click("pdf-keep", cx);
        w.click("pdf-map", cx);
        assert!(w.try_find("pdf-map-count").is_none());
        w.click(("pdf-scope", 1usize), cx);
        w.click("pdf-export", cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| w.click("pdf-confirm", cx));
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Results, "{:?}", app.error);
        assert_eq!(pdf_pages(&std::fs::read(&pdf).unwrap()), 1);
        w.click("paths", cx);
    });
    let s = v.export(cx);
    assert_eq!(s.exported_rows, 53);
    assert_eq!(
        std::fs::read_to_string(&s.stats_file)
            .unwrap()
            .lines()
            .count(),
        2
    );
}

#[gpui_kit::test]
fn pdf_maps_follow_the_tables_even_when_opened_from_one_indoor_operator(cx: &mut TestAppContext) {
    let v = area_view(cx);
    v.frame(cx, |w, cx| {
        w.click(("coverage-row", 1usize), cx);
        w.click(("location", 1usize), cx);
        w.click("map-pdf", cx);
        map_count(w, 5);
        let app = v.desktop.read(cx);
        let maps = app
            .protocol_maps(Palette::new(cx), Some(engine::CoverageExport::Both))
            .unwrap();
        for (i, label) in [
            "Orange (231/1)",
            "Telekom (231/2)",
            "4ka (231/3)",
            "O2 (231/6)",
            "Aspoň jedna sieť",
        ]
        .iter()
        .enumerate()
        {
            let page = maps.page(i);
            assert_eq!(page.description(), format!("LTE  ·  {label}  ·  interiér"));
            assert!(page.counts().contains("53 / 53"));
        }
        assert!(
            app.result
                .as_ref()
                .unwrap()
                .snapshot
                .as_ref()
                .unwrap()
                .description()
                .contains("Telekom")
        );
    });
    for (scope, mode, n, name) in [
        (2, "pdf-all-maps", 4, "operatori"),
        (1, "pdf-all-maps", 1, "spolocna"),
        (0, "pdf-current-map", 1, "aktualna"),
    ] {
        let path = v.files.path().join(format!("{name}.pdf"));
        v.frame(cx, |w, cx| {
            if v.desktop.read(cx).page == Page::Results {
                w.click("results-pdf", cx);
            }
            w.click(("pdf-scope", scope as usize), cx);
            w.click(mode, cx);
            map_count(w, n);
            let summary = w.find("pdf-map-count");
            let text = summary.label().unwrap();
            assert!(text.contains("interiér"), "{text}");
            if mode == "pdf-current-map" {
                assert!(text.contains("Telekom (231/2)"), "{text}");
            }
            replace(w, cx, "pdf-path", path.to_str().unwrap());
            w.click("pdf-export", cx);
        });
        v.settle(cx);
        assert_eq!(pdf_pages(&std::fs::read(&path).unwrap()), 1 + n);
        if let Some(dir) = std::env::var_os("MEASURE_PDF_AUX_DIR") {
            let target = Path::new(&dir).join(format!("{name}.pdf"));
            if !target.exists() {
                std::fs::copy(&path, target).unwrap();
            }
        }
    }
}

#[gpui_kit::test]
fn compact_pdf_keeps_a_raw_only_view_once_after_the_result_maps(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        w.click("results-map", cx);
        w.click("map-raw", cx);
    });
    v.frame(cx, |w, cx| {
        w.click("map-pdf", cx);
        for id in [
            "pdf-all-maps",
            "pdf-current-map",
            "pdf-map",
            "pdf-map-count",
            "pdf-edit-map",
        ] {
            let control = w.find(id);
            assert!(
                control.visible() && control.bounds().right() <= px(990.),
                "{id}"
            );
            assert!(
                control.bounds().bottom() <= w.find("pdf-export").bounds().top(),
                "{id}"
            );
        }
        map_count(w, 6);
        let maps = v
            .desktop
            .read(cx)
            .protocol_maps(Palette::new(cx), Some(engine::CoverageExport::Both))
            .unwrap();
        for i in 0..5 {
            assert_eq!(maps.page(i).title(), "Mapa výsledkov");
        }
        assert_eq!(maps.page(5).title(), "Mapa pôvodných meraní");
        w.click("pdf-current-map", cx);
        map_count(w, 1);
        assert!(
            w.find("pdf-map-count")
                .label()
                .unwrap()
                .contains("Pôvodné merania")
        );
        w.click("pdf-map", cx);
        assert!(w.try_find("pdf-map-count").is_none());
        w.click("pdf-all-maps", cx);
        map_count(w, 6);
        w.click("pdf-export", cx);
    });
    v.settle(cx);
    v.frame(cx, |_, cx| {
        let done = v.desktop.read(cx).result.as_ref().unwrap();
        let file = done.pdf.as_ref().unwrap().saved.as_ref().unwrap();
        assert_eq!(pdf_pages(&std::fs::read(file).unwrap()), 7);
    });
}

#[gpui_kit::test]
fn compact_route_export_keeps_the_result_layer_when_opening_the_raw_overlay(
    cx: &mut TestAppContext,
) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        w.click(("overall-map", 0usize), cx);
        w.click("map-style", cx);
        w.click(("style-shape", 2usize), cx);
        assert!(w.find("style-direction").visible());
        assert!(w.find("style-across").visible());
        w.click("style-direction", cx);
        w.click("style-fixed", cx);
        w.click("style-across", cx);
        w.click("style-done", cx);
        w.click("map-both", cx);
        w.click("map-export", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Output);
        assert_eq!(
            w.find("export").label(),
            Some("Uložiť CSV s najlepšou sieťou")
        );
        for i in [0usize, 1, 2] {
            let button = w.find(("csv-scope", i));
            assert!(button.visible() && button.bounds().right() <= px(990.));
        }
        let last = w.find(("csv-columns", 1usize));
        assert!(last.visible() && last.bounds().bottom() <= w.find("export").bounds().top());
        w.click(("csv-columns", 0usize), cx);
        w.click(("csv-quick", 1usize), cx);
        let app = v.desktop.read(cx);
        let basic = app
            .export_config(app.result.as_ref().unwrap(), cx)
            .output_columns
            .zones
            .unwrap();
        for field in ["MCC", "MNC", "SSS-RSRP", "SSS-SINR", "Generated"] {
            assert!(basic.iter().any(|k| k == field), "{field}");
        }
        for field in ["RSRP", "SINR", "SS_PBCH-RSRP", "SS_PBCH-SINR"] {
            assert!(!basic.iter().any(|k| k == field), "{field}");
        }
        w.click(("csv-quick", 0usize), cx);
        w.click(("csv-columns", 0usize), cx);
    });
    let s = v.export(cx);
    assert_eq!(s.exported_rows, s.unique_zones);
    assert_eq!(s.exported_rows, 5);
    let mut csv = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(&s.zones_file)
        .unwrap();
    let rows = csv
        .deserialize::<HashMap<String, String>>()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(rows[0]["MNC"], "1");
    assert_eq!(rows[0]["SSS-RSRP"], "-91.00");
    assert_eq!(rows[1]["SSS-RSRP"], "-117.00");
    assert_eq!(rows[1]["Outside"], "no");
    for r in &rows[2..4] {
        assert_eq!(r["MNC"], "");
        assert_eq!(r["Generated"], "yes");
        assert_eq!(r["SSS-RSRP"], "-175.00");
        assert_eq!(r["SSS-SINR"], "-20.00");
        assert_eq!(r["RSRP"], "");
        assert_eq!(r["SINR"], "");
    }
}

#[gpui_kit::test]
fn csv_from_combined_map_matches_all_zones_even_after_zooming(cx: &mut TestAppContext) {
    let v = area_view(cx);
    v.frame(cx, |w, cx| {
        w.click(("overall-map", 0usize), cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Najlepší operátor · Telekom (231/2)")
        );
        w.click("map-zoom-in", cx);
        w.click(("location", 1usize), cx);
        w.click("map-export", cx);
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Output);
        let cfg = app.export_config(app.result.as_ref().unwrap(), cx);
        assert_eq!(cfg.coverage_export, engine::CoverageExport::AnyNetwork);
        assert_eq!(
            w.find("export").label(),
            Some("Uložiť CSV s najlepšou sieťou")
        );
    });
    let s = v.export(cx);
    assert_eq!(s.exported_rows, 53);
    let mut csv = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(&s.zones_file)
        .unwrap();
    let header = csv.headers().unwrap().clone();
    let column = |name| header.iter().position(|k| k == name).unwrap();
    let rows = csv.records().collect::<Result<Vec<_>, _>>().unwrap();
    let ids = rows
        .iter()
        .map(|row| &row[column("ID")])
        .collect::<HashSet<_>>();
    assert_eq!(ids.len(), 53);
    assert_eq!(ids.len(), rows.len());
    assert!(rows.iter().all(|row| &row[column("Scope")] == "any_network"
        && &row[column("MCC")] == "231"
        && !row[column("MNC")].is_empty()
        && row[column("PCI")].parse::<u16>().unwrap()
            == row[column("MNC")].parse::<u16>().unwrap() * 10
        && &row[column("SINR")] == "5.00"));
    for (field, n) in [
        ("Outside", s.overall_coverage[0].outside),
        ("Inside", s.overall_coverage[0].inside),
    ] {
        assert_eq!(
            rows.iter()
                .filter(|row| &row[column(field)] == "yes")
                .count(),
            n
        );
    }
    let stats = std::fs::read_to_string(s.stats_file).unwrap();
    assert_eq!(stats.lines().count(), 2);
    assert!(stats.trim_end().ends_with(";000001;any_network"));
}

#[gpui_kit::test]
fn csv_from_operator_map_keeps_the_original_four_networks(cx: &mut TestAppContext) {
    let v = area_view(cx);
    v.frame(cx, |w, cx| {
        w.click(("overall-map", 0usize), cx);
        w.click(("map-layer", 1usize), cx);
        w.click("map-back", cx);
        w.click("paths", cx);
        let app = v.desktop.read(cx);
        let cfg = app.export_config(app.result.as_ref().unwrap(), cx);
        assert_eq!(cfg.coverage_export, engine::CoverageExport::Operators);
    });
    let s = v.export(cx);
    assert_eq!(s.exported_rows, 212);
    let list = std::fs::read_to_string(s.zones_file).unwrap();
    assert!(!list.contains("Scope"));
    assert_eq!(list.lines().count(), 213);
    let stats = std::fs::read_to_string(s.stats_file).unwrap();
    assert!(!stats.contains("any_network"));
    assert_eq!(stats.lines().count(), 5);
}

#[gpui_kit::test]
fn map_suggestions_and_explicit_csv_choices_are_separate_from_pdf(cx: &mut TestAppContext) {
    use engine::CoverageExport::{AnyNetwork, Both, Operators};
    let v = area_view(cx);
    let scope = |cx: &App| {
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Output);
        app.export_config(app.result.as_ref().unwrap(), cx)
            .coverage_export
    };
    v.frame(cx, |w, cx| {
        w.click("results-pdf", cx);
        w.click(("pdf-scope", 1usize), cx);
        w.click("back", cx);
        w.click("paths", cx);
        assert_eq!(scope(cx), Operators);
        w.click("back", cx);
        w.click(("overall-map", 0usize), cx);
        w.click("map-export", cx);
        assert_eq!(scope(cx), AnyNetwork);
        w.click(("csv-scope", 2usize), cx);
        assert_eq!(scope(cx), Both);
        w.click("back", cx);
        w.click(("coverage-row", 0usize), cx);
        w.click("map-export", cx);
        assert_eq!(scope(cx), Both);
        w.click("csv-auto", cx);
        assert_eq!(scope(cx), Operators);
        w.click("back", cx);
        w.click(("overall-map", 0usize), cx);
        w.click("map-back", cx);
        w.click("paths", cx);
        assert_eq!(scope(cx), AnyNetwork);
    });
}

#[gpui_kit::test]
fn export_combined_area_only_projects_the_visible_fields_without_recalculation(
    cx: &mut TestAppContext,
) {
    let v = area_view(cx);
    v.frame(cx, |w, cx| {
        w.click("paths", cx);
        w.click(("csv-scope", 1usize), cx);
        w.click(("csv-columns", 0usize), cx);
        w.click(("csv-quick", 1usize), cx);
        let app = v.desktop.read(cx);
        let cfg = app.export_config(app.result.as_ref().unwrap(), cx);
        let basic = cfg.output_columns.zones.unwrap();
        assert!(basic.iter().any(|k| k == "Networks_outside"));
        for field in ["MNC", "MCC", "RSRP", "SINR", "Frequency", "Generated"] {
            assert!(basic.iter().any(|k| k == field), "{field}");
        }
        w.click(("csv-quick", 2usize), cx);
        assert_eq!(w.find("export").disabled(), Some(true));
        w.click(("csv-field", 0usize), cx);
        replace(w, cx, "csv-search", "pokryte vonku");
        w.click(("csv-field", 16usize), cx);
        let app = v.desktop.read(cx);
        let config = app.export_config(app.result.as_ref().unwrap(), cx);
        assert_eq!(config.output_columns.zones.unwrap(), ["ID", "Outside"]);
        assert_eq!(config.coverage_export, engine::CoverageExport::AnyNetwork);
        assert!(config.output_columns.stats.is_none());
        assert_ne!(w.find("export").disabled(), Some(true));
        w.click(("csv-columns", 0usize), cx);
    });
    let summary = v.export(cx);
    assert_eq!(summary.exported_rows, 53);
    assert_eq!(summary.generated_rows, 0);
    let list = std::fs::read_to_string(summary.zones_file).unwrap();
    assert_eq!(list.lines().next(), Some("ID;Outside"));
    assert_eq!(list.lines().count(), 54);
    assert_eq!(list.lines().filter(|l| l.ends_with(";yes")).count(), 45);
    let stats = std::fs::read_to_string(summary.stats_file).unwrap();
    assert_eq!(stats.lines().count(), 2);
    assert!(
        stats
            .lines()
            .nth(1)
            .unwrap()
            .ends_with(";000001;any_network")
    );
    v.frame(cx, |w, cx| {
        w.click("results-map", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Map);
        assert!(w.try_find("map-reading").is_some());
    });
}

#[gpui_kit::test]
fn sqc_two_csv_pickers_stay_independent_and_pdf_uses_complete_inputs(cx: &mut TestAppContext) {
    let v = sqc_view(cx, Mode::Frequencies);
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        w.click("paths", cx);
        for i in [0usize, 1] {
            w.click(("csv-columns", i), cx);
            w.click(("csv-quick", 2usize), cx);
            w.click(("csv-field", i), cx);
            w.click(("csv-columns", i), cx);
        }
        let app = v.desktop.read(cx);
        let config = app.export_config(app.result.as_ref().unwrap(), cx);
        assert_eq!(config.output_columns.frequencies_5g.unwrap().len(), 1);
        assert_eq!(config.output_columns.frequencies_lte.unwrap().len(), 1);
    });
    let s = v.export(cx);
    for path in [&s.frequency_5g_file, &s.frequency_lte_file] {
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.starts_with('\n'));
        assert!(text.lines().count() > 2 && !text.contains(';'));
    }
    v.frame(cx, |w, cx| {
        w.click("results-pdf", cx);
        let maps = v
            .desktop
            .read(cx)
            .protocol_maps(Palette::new(cx), Some(engine::CoverageExport::Both))
            .unwrap();
        map_count(w, maps.len());
        assert!(maps.summary().contains("5G, LTE"));
        assert!(maps.len() >= 2);
        w.click("pdf-export", cx);
    });
    v.settle(cx);
    v.frame(cx, |_, cx| {
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Results, "{:?}", app.error);
        let done = app.result.as_ref().unwrap();
        assert_eq!(done.summary.frequency_stats.len(), 2);
        let file = done.pdf.as_ref().unwrap().saved.as_ref().unwrap();
        assert!(std::fs::read(file).unwrap().starts_with(b"%PDF-"));
    });
}

#[gpui_kit::test]
fn compact_pdf_validates_path_and_does_not_replace_an_input(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
    });
    v.settings(cx);
    v.calculate(cx);
    let path = v.files.path().join("meranie_5g.csv");
    let source = std::fs::read(&path).unwrap();
    v.frame(cx, |w, cx| {
        assert!(w.find("results-pdf").visible());
        w.click("results-pdf", cx);
        replace(w, cx, "pdf-path", path.to_str().unwrap());
        w.click("pdf-export", cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Pdf);
        assert!(
            app.error.as_ref().is_some_and(|s| s.contains(".pdf")),
            "{:?}",
            app.error
        );
        assert!(app.collisions.is_empty());
        replace(
            w,
            cx,
            "pdf-path",
            path.with_extension("pdf").to_str().unwrap(),
        );
        w.click("pdf-export", cx);
    });
    v.settle(cx);
    assert_eq!(std::fs::read(&path).unwrap(), source);
    assert!(
        std::fs::read(path.with_extension("pdf"))
            .unwrap()
            .starts_with(b"%PDF-")
    );
}

/// A worksheet-only job has the same full map and printable tables as a CSV
/// calculation. Adding its PDF must leave the saved workbook untouched.
pub(super) fn check_workbook_pdf(v: &View, cx: &mut TestAppContext, path: &str, count: usize) {
    let workbook = std::fs::read(path).unwrap();
    let pdf = v.frame(cx, |w, cx| {
        let done = v.desktop.read(cx).result.as_ref().unwrap();
        assert_eq!(done.summary.overall_coverage.len(), count);
        assert!(done.map.is_some() && done.summary.zones_file.is_empty());
        w.click("results-pdf", cx);
        let app = v.desktop.read(cx);
        let done = app.result.as_ref().unwrap();
        let expected = done.summary.coverage_stats.len() + count;
        map_count(w, expected);
        let maps = app
            .protocol_maps(Palette::new(cx), Some(engine::CoverageExport::Both))
            .unwrap();
        let names = (0..maps.len())
            .map(|i| maps.page(i).description())
            .collect::<HashSet<_>>();
        assert_eq!(
            names.len(),
            expected,
            "each operator and technology appears once"
        );
        for s in &done.summary.coverage_stats {
            let code = format!("{}/{}", s.mcc, s.mnc);
            assert!(
                names
                    .iter()
                    .any(|name| name.starts_with(&s.technology) && name.contains(&code)),
                "{s:?}"
            );
        }
        w.click(("pdf-scope", 1usize), cx);
        map_count(w, count);
        w.click(("pdf-scope", 2usize), cx);
        map_count(w, expected - count);
        w.click(("pdf-scope", 0usize), cx);
        map_count(w, expected);
        let done = v.desktop.read(cx).result.as_ref().unwrap();
        let target = PathBuf::from(value(&done.pdf.as_ref().unwrap().path, cx));
        w.click("pdf-sources", cx);
        replace(w, cx, "Organizácia", "Ukážka · Syntetické údaje");
        replace(w, cx, "Vyhotovil / vyhotovila", "Skúšobné pracovisko");
        w.click("pdf-export", cx);
        target
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Results, "{:?}", app.error);
        assert!(!app.unsaved() && w.try_find("pdf-open").is_some());
        assert_eq!(std::fs::read(path).unwrap(), workbook);
        let bytes = std::fs::read(&pdf).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(
            pdf_pages(&bytes) > app.result.as_ref().unwrap().summary.coverage_stats.len() + count
        );
        assert!(!bytes.windows(4).any(|s| s == b"/tmp"));
        if let Some(target) = std::env::var_os("MEASURE_PDF_AUX_DIR") {
            let copy = Path::new(&target).join(pdf.file_name().unwrap());
            if !copy.exists() {
                std::fs::copy(pdf, copy).unwrap();
            }
        }
    });
}

#[gpui_kit::test]
fn print_and_return_keep_both_layers_zoom_and_independent_marker_styles(cx: &mut TestAppContext) {
    let v = area_view(cx);
    v.frame(cx, |w, cx| {
        w.click(("overall-map", 0usize), cx);
        w.click("map-both", cx);
    });
    let position = v.frame(cx, |w, cx| {
        w.click("map-zoom-in", cx);
        w.click("map-zoom-in", cx);
        w.click("map-style", cx);
        w.click(("style-shape", 2usize), cx);
        w.click("style-raw-layer", cx);
        w.click(("style-shape", 5usize), cx);
        w.click("style-across", cx);
        w.click(("style-less", 0usize), cx);
        replace(w, cx, "style-hex", "#12XX00");
        assert_eq!(w.find("style-custom").disabled(), Some(true));
        replace(w, cx, "style-hex", "2C6FD1");
        w.click("style-custom", cx);
        assert_eq!(w.find("style-hex").value(), Some("#2C6FD1"));
        w.click("style-done", cx);
        let point = v.desktop.read(cx).map_position(0);
        w.click("map-pdf", cx);
        point
    });
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        let view = app.result.as_ref().unwrap().snapshot.as_ref().unwrap();
        assert!(view.description().contains("Aspoň jedna sieť"));
        assert!(view.description().contains("Pôvodné merania"));
        assert!(view.counts().contains("/ 192"), "{}", view.counts());
        assert!(!view.counts().contains("53 / 53"), "{}", view.counts());
        let maps = app
            .protocol_maps(Palette::new(cx), Some(engine::CoverageExport::Both))
            .unwrap();
        let visible = view.counts();
        for (i, mnc) in [1, 2, 3, 6].iter().enumerate() {
            let page = maps.page(i);
            assert!(page.description().contains(&format!("Merania 231/{mnc}")));
            let counts = page.counts();
            assert!(counts.ends_with("/ 48"), "{counts}");
            assert_eq!(counts.split('·').next(), visible.split('·').next());
        }
        assert_eq!(maps.page(4).counts(), visible);
        w.click("pdf-edit-map", cx);
        assert_eq!(v.desktop.read(cx).map_position(0), position);
        w.click("map-style", cx);
        w.click("style-raw-layer", cx);
        assert_ne!(w.find(("style-less", 0usize)).disabled(), Some(true));
        assert_eq!(w.find("style-hex").value(), Some("#2C6FD1"));
        w.click("style-done", cx);
        w.click("map-to-pdf", cx);
        w.click("pdf-export", cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Results, "{:?}", app.error);
        assert!(w.try_find("pdf-open").is_some());
        if let Some(target) = std::env::var_os("MEASURE_PDF_AUX_DIR") {
            let copy = Path::new(&target).join("spolu.pdf");
            if !copy.exists() {
                let file = app
                    .result
                    .as_ref()
                    .unwrap()
                    .pdf
                    .as_ref()
                    .unwrap()
                    .saved
                    .as_ref()
                    .unwrap();
                std::fs::copy(file, copy).unwrap();
            }
        }
    });
}

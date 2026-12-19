//! Exercise actual GPUI components and pointer events on a virtual display.
//! These tests never open a native file picker or touch the system clipboard.
use super::*;
use gpui_kit::{
    AnyWindowHandle, AppContext, TestAppContext, base::Root, size, test::TestWindowExt,
};

struct View {
    window: AnyWindowHandle,
    desktop: Entity<Desktop>,
    files: tempfile::TempDir,
}

impl View {
    fn open(cx: &mut TestAppContext, size_px: (f32, f32), inputs: &[&str]) -> Self {
        let files = tempfile::tempdir().unwrap();
        let paths = inputs
            .iter()
            .map(|name| {
                let path = files.path().join(name);
                std::fs::copy(
                    Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("examples")
                        .join(name),
                    &path,
                )
                .unwrap();
                path
            })
            .collect();
        cx.update(|cx| {
            gpui_kit::init(cx);
            setup(cx);
        });
        let mut content = None;
        let window = cx
            .open_window(size(px(size_px.0), px(size_px.1)), |w, cx| {
                let view = cx.new(|cx| Desktop::new(paths, w, cx));
                content = Some(view.clone());
                Root::new(view, w, cx)
            })
            .into();
        let desktop = content.unwrap();
        cx.run_until_parked();
        let view = Self {
            window,
            desktop,
            files,
        };
        view.frame(cx, |_, _| {});
        view
    }

    fn frame<R>(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let value = cx
            .update_window(self.window, |_, w, cx| {
                w.render_frame(cx);
                f(w, cx)
            })
            .unwrap();
        cx.run_until_parked();
        value
    }

    fn finished(&self, cx: &mut TestAppContext) -> Summary {
        cx.dispatcher.advance_clock(Duration::from_secs(1));
        self.frame(cx, |w, cx| {
            let app = self.desktop.read(cx);
            assert!(
                app.page == Page::Results,
                "not on results: {:?} {:?}",
                app.error,
                app.logs
            );
            assert!(!app.locked());
            assert!(w.find(("copy-result", 0usize)).visible());
            app.result.as_ref().unwrap().summary.clone()
        })
    }
}

#[gpui_kit::test]
fn compact_layout_and_standard_export(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("mode", 0usize), cx);
        let run = w.find("process");
        assert!(run.visible() && run.bounds().bottom() <= px(640.));
        assert_ne!(run.disabled(), Some(true));
        v.desktop.read(cx).config(cx).unwrap();
        assert!(v.desktop.read(cx).compact);
        w.click(("geometry", 1usize), cx);
        assert_eq!(v.desktop.read(cx).mode(), "center");
        w.click(("geometry", 0usize), cx);
        w.click("Doplniť prázdne zóny a úseky", cx);
        assert!(v.desktop.read(cx).empty);
        w.click("process", cx);
    });
    let summary = v.finished(cx);
    assert_eq!(summary.exported_rows, 5);
    v.frame(cx, |w, _| {
        assert_eq!(w.find("Riadky v CSV").label(), Some("Riadky v CSV · 5"));
        let row = w.find(("breakdown", 0usize));
        assert_eq!(
            row.label(),
            Some("231 / 1 · Spolu 5 · Vyhovuje 2 · Nevyhovuje 3")
        );
        assert!(row.bounds().size.width > px(500.));
        assert!(row.bounds().right() <= px(666.));
    });
    assert_eq!(summary.generated_rows, 2);
    assert_eq!(
        (
            summary.operator_stats[0].good,
            summary.operator_stats[0].bad
        ),
        (2, 3)
    );
    assert!(v.files.path().join("meranie_5g_zones.csv").is_file());
}

fn replace(w: &mut Window, cx: &mut App, id: impl Into<gpui_kit::ElementId>, value: &str) {
    w.click(id, cx);
    w.press(
        if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        },
        cx,
    );
    w.input(value, cx);
}

#[gpui_kit::test]
fn frequency_mode_requires_technology_and_keeps_settings_separate(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &["meranie_lte.csv", "meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("mode", 0usize), cx);
        w.click(("page", Page::Filters as usize), cx);
        w.click("Použiť automatické filtre", cx);
        assert!(v.desktop.read(cx).current_filters().disable_auto);
        w.click(("mode", 1usize), cx);
        assert!(!v.desktop.read(cx).current_filters().disable_auto);
        assert_eq!(w.find("process").disabled(), Some(true));
        w.click(("radio", 0usize), cx);
        assert_eq!(w.find("process").disabled(), Some(true));
        w.click(("radio", 3usize), cx);
        replace(w, cx, "BW pre LTE", "2,5");
        replace(w, cx, "BW pre 5G", "5");
        let cfg = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(
            (cfg.frequency_lte_bv_mhz, cfg.frequency_5g_bv_mhz),
            (2.5, 5.)
        );
        assert_eq!(cfg.frequency_inputs[0].frequency_column, "Frequency");
        assert_eq!(cfg.frequency_inputs[1].frequency_column, "SSRef");
        assert_eq!(cfg.frequency_column_mappings["5g"]["rsrp"], "SSS-RSRP");
        assert_eq!(cfg.frequency_column_mappings["lte"]["rsrp"], "RSRP");
        assert_eq!(cfg.filter_paths.unwrap().len(), 8);
        w.click("process", cx);
    });
    let summary = v.finished(cx);
    assert_eq!(summary.corrected_mnc, 1);
    assert_eq!(summary.exported_rows, 6);
    assert_eq!(summary.frequency_stats.len(), 2);
    v.frame(cx, |w, _| {
        for (i, key) in ["5G", "LTE"].iter().enumerate() {
            let row = w.find(("breakdown", i));
            assert!(row.visible());
            assert_eq!(
                row.label().unwrap(),
                format!("{key} · Riadky 3 · Stred 3 · Aj okraje 3")
            );
        }
    });
    for numbers in summary.frequency_stats {
        assert_eq!(
            (numbers.rows, numbers.matching, numbers.matching_bw),
            (3, 3, 3)
        );
    }
    v.frame(cx, |w, cx| {
        w.click(("mode", 0usize), cx);
        assert!(v.desktop.read(cx).current_filters().disable_auto);
        w.click(("mode", 1usize), cx);
        assert_eq!(
            v.desktop.read(cx).config(cx).unwrap().frequency_lte_bv_mhz,
            2.5
        );
    });
}

#[gpui_kit::test]
fn calendar_edits_invalidate_confirmation_and_pausing_preserves_the_draft(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &["meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("mode", 0usize), cx);
        w.click(("page", Page::Time as usize), cx);
        w.click("add-time", cx);
        assert_eq!(w.find(("date-input", 0usize)).value(), Some("10.09.2026"));
        assert_eq!(w.find("process").disabled(), Some(true));
        replace(w, cx, ("time-input", 0usize), "14:00:12");
        replace(w, cx, ("time-input", 1usize), "14:00:12");
        w.click(("confirm-time", 0usize), cx);
        assert_eq!(v.desktop.read(cx).config(cx).unwrap().time_windows.len(), 1);
        w.click(("pick-date", 1usize), cx);
    });
    v.frame(cx, |w, cx| {
        w.click(("day", 11usize), cx);
        assert_eq!(w.find(("date-input", 1usize)).value(), Some("11.09.2026"));
        assert_eq!(w.find("process").disabled(), Some(true));
        w.click("Zohľadniť časové výrezy", cx);
        assert!(
            v.desktop
                .read(cx)
                .config(cx)
                .unwrap()
                .time_windows
                .is_empty()
        );
        assert_ne!(w.find("process").disabled(), Some(true));
        w.click("Zohľadniť časové výrezy", cx);
        assert_eq!(w.find("process").disabled(), Some(true));
        assert_eq!(w.find(("date-input", 1usize)).value(), Some("11.09.2026"));
        replace(w, cx, ("date-input", 1usize), "10.09.2026");
        w.click(("confirm-time", 0usize), cx);
        w.click("process", cx);
    });
    let summary = v.finished(cx);
    assert_eq!(
        (summary.excluded_zones, summary.excluded_measurements),
        (1, 1)
    );
    assert_eq!(summary.exported_zones, 2);
}

#[gpui_kit::test]
fn nsa_input_toggle_and_missing_synchronization_guard(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &["meranie_5g.csv"]);
    let path = v.files.path().join("meranie_lte.csv");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/meranie_lte.csv"),
        &path,
    )
    .unwrap();
    v.frame(cx, |w, cx| {
        w.click(("mode", 0usize), cx);
        w.click("Synchronizovať 5G NR s NSA LTE", cx);
        assert_eq!(w.find("process").disabled(), Some(true));
        v.desktop.update(cx, |a, cx| {
            a.add(List::Nsa, vec![path.clone(), path], w, cx)
        });
        w.render_frame(cx);
        replace(w, cx, "Tolerancia času", "-1");
        assert_eq!(w.find("process").disabled(), Some(true));
        replace(w, cx, "Tolerancia času", "1000");
        assert_eq!(
            v.desktop
                .read(cx)
                .config(cx)
                .unwrap()
                .mobile_nsa_lte_file_paths
                .len(),
            1
        );
        w.click("Doplniť prázdne zóny a úseky", cx);
        w.click(("page", Page::Filters as usize), cx);
        w.click("Použiť automatické filtre", cx);
        w.click("process", cx);
    });
    let s = v.finished(cx);
    assert!(s.zones_file.ends_with("_mobile_zones.csv"));
    assert_eq!((s.operator_stats[0].good, s.operator_stats[0].bad), (2, 3));
    assert_eq!(s.generated_rows, 2);
}

#[gpui_kit::test]
fn an_output_collision_is_reported_without_opening_a_replace_dialog(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    let path = v.files.path().join("meranie_5g.csv");
    let original = std::fs::read(&path).unwrap();
    v.frame(cx, |w, cx| {
        w.click("edit-files", cx);
        replace(w, cx, ("output-path", 0usize), path.to_str().unwrap());
        w.click("process", cx);
    });
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(!app.locked() && app.result.is_none());
        assert!(
            app.error
                .as_ref()
                .unwrap()
                .contains("nesmie prepísať vstupný súbor")
        );
        assert_eq!(std::fs::read(&path).unwrap(), original);
        w.click("reset-paths", cx);
        assert!(
            w.find(("output-path", 0usize))
                .value()
                .unwrap_or("")
                .is_empty()
        );
        w.click("paths-done", cx);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-l"
            } else {
                "ctrl-l"
            },
            cx,
        );
        assert!(v.desktop.read(cx).page == Page::Log);
        w.click("erase-log", cx);
        assert!(v.desktop.read(cx).logs.is_empty());
        w.press("escape", cx);
        assert!(v.desktop.read(cx).page == Page::Files);
    });
}

#[gpui_kit::test]
fn removing_bad_previews_and_changing_theme_does_not_reset_sources(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &[]);
    let bad = v.files.path().join("empty.csv");
    let good = v.files.path().join("ok.csv");
    std::fs::write(&bad, []).unwrap();
    std::fs::write(&good, include_bytes!("../../examples/meranie_lte.csv")).unwrap();
    v.frame(cx, |w, cx| {
        assert_eq!(w.find("process").disabled(), Some(true));
        v.desktop.update(cx, |a, cx| {
            a.add(List::Main, vec![bad], w, cx);
            a.add(List::Main, vec![good.clone(), good.clone()], w, cx);
        });
    });
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert_eq!(a.sources.len(), 2);
        assert!(a.sources[0].error.is_some());
        assert!(a.sources[1].schema.is_some());
        assert_eq!(w.find("process").disabled(), Some(true));
        w.click(("select", 0usize), cx);
        w.click(("remove-selected", List::Main as usize), cx);
    });
    v.frame(cx, |w, cx| {
        assert_eq!(
            v.desktop.read(cx).config(cx).unwrap().input_file_paths,
            [good.to_str().unwrap()]
        );
        let dark = Palette::new(cx).dark;
        w.click("color-mode", cx);
        assert_ne!(Palette::new(cx).dark, dark);
        w.click("about", cx);
        assert!(v.desktop.read(cx).page == Page::About);
        w.click("back", cx);
        assert!(v.desktop.read(cx).page == Page::Files);
        w.click(("remove", 0usize), cx);
        assert_eq!(w.find("process").disabled(), Some(true));
        assert!(v.desktop.read(cx).sources.is_empty());
    });
}

#[gpui_kit::test]
fn cancel_button_unlocks_the_editor_and_preserves_destinations(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    let paths = v.frame(cx, |w, cx| {
        let config = v.desktop.read(cx).config(cx).unwrap();
        let dest = engine::outputs(&config);
        for path in &dest {
            std::fs::write(path, "prior").unwrap();
        }
        // Start after the native overwrite confirmation would have run.
        v.desktop.update(cx, |a, cx| a.process(config, cx));
        w.render_frame(cx);
        assert!(w.find("cancel-job").visible());
        w.click("cancel-job", cx);
        assert!(v.desktop.read(cx).job.as_ref().unwrap().stop.is_cancelled());
        dest
    });
    cx.dispatcher.advance_clock(Duration::from_secs(1));
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(!app.locked() && app.error.is_none());
        assert!(app.logs.last().unwrap().contains("zrušené"));
        assert_ne!(w.find("process").disabled(), Some(true));
    });
    for path in paths {
        assert_eq!(std::fs::read_to_string(path).unwrap(), "prior");
    }
}

#[gpui_kit::test]
fn preview_timeout_allows_retry_and_ignores_outdated_requests(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    let prepare = |cx: &mut TestAppContext| {
        v.frame(cx, |_, cx| {
            v.desktop.update(cx, |app, cx| {
                app.loading = true;
                let id = app.generation.fetch_add(1, Ordering::SeqCst) + 1;
                Desktop::preview_timeout(id, cx)
            })
        })
    };
    let stale = prepare(cx);
    cx.dispatcher.advance_clock(Duration::from_secs(299));
    let current = prepare(cx);
    cx.dispatcher.advance_clock(Duration::from_secs(2));
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(app.loading && app.error.is_none());
        assert_eq!(w.find("process").disabled(), Some(true));
    });
    cx.dispatcher.advance_clock(Duration::from_secs(298));
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(!app.loading);
        assert!(app.error.as_ref().unwrap().contains("päť minút"));
        assert!(app.sources[0].schema.is_none());
        assert_eq!(w.find("process").disabled(), Some(true));
        w.click("reload", cx);
    });
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(app.error.is_none() && !app.loading);
        assert!(app.sources[0].schema.is_some());
        assert_ne!(w.find("process").disabled(), Some(true));
    });
    drop((stale, current));
}

#[gpui_kit::test]
fn preview_reuses_only_unchanged_sources_and_preserves_user_choices(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &["meranie_lte.csv"]);
    let extra = v.files.path().join("meranie_5g.csv");
    std::fs::write(&extra, include_bytes!("../../examples/meranie_5g.csv")).unwrap();
    let original = v.frame(cx, |w, cx| {
        v.desktop.update(cx, |app, cx| {
            let choice = app.sources[0].frequency.clone().unwrap();
            app.sources[0].technology = "lte".into();
            app.add(List::Main, vec![extra], w, cx);
            choice
        })
    });
    v.frame(cx, |w, cx| {
        let first = &v.desktop.read(cx).sources[0];
        assert_eq!(first.frequency.as_ref(), Some(&original));
        assert_eq!(first.technology, "lte");
        let text = std::fs::read_to_string(&first.path).unwrap();
        std::fs::write(&first.path, text.replace(";PLMN", ";PLMN;Note")).unwrap();
        v.desktop.update(cx, |app, cx| app.reload(false, w, cx));
    });
    let refreshed = v.frame(cx, |w, cx| {
        let first = &v.desktop.read(cx).sources[0];
        assert_ne!(first.frequency.as_ref(), Some(&original));
        assert_eq!(first.input(cx).frequency_column, "Frequency");
        assert!(
            first
                .schema
                .as_ref()
                .unwrap()
                .columns
                .iter()
                .any(|s| s == "Note")
        );
        assert_eq!(first.technology, "lte");
        let refreshed = first.frequency.clone();
        w.click("reload", cx);
        refreshed
    });
    v.frame(cx, |_, cx| {
        let first = &v.desktop.read(cx).sources[0];
        assert_ne!(first.frequency, refreshed);
        assert_eq!(first.input(cx).frequency_column, "Frequency");
        assert_eq!(first.technology, "lte");
    });
}

#[gpui_kit::test]
fn offline_map_selects_generated_and_measured_segments_and_can_pan(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("mode", 0usize), cx);
        w.click("Doplniť prázdne zóny a úseky", cx);
        w.click("process", cx);
    });
    v.finished(cx);
    v.frame(cx, |w, cx| {
        assert!(w.find("view-map").visible());
        w.click("view-map", cx);
        assert!(v.desktop.read(cx).page == Page::Map);
        let surface = w.find("map-surface");
        assert_eq!(surface.label(), Some("Mapa meraní · 5 bodov"));
        assert!(surface.bounds().size.width > px(550.));
        assert!(surface.bounds().size.height >= px(220.));
        assert!(w.find("map-reading").bounds().bottom() <= px(640.));
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("-91.00 dBm")
        );
        w.click("map-next", cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Nevyhovuje")
        );
        w.click("map-surface", cx);
        assert!(w.find("map-reading").label().unwrap().contains("Úsek 2"));
        assert!(w.find("map-reading").label().unwrap().contains("Doplnené"));
        w.press("right", cx);
        assert!(w.find("map-reading").label().unwrap().contains("Úsek 3"));
        w.press("left", cx);
        w.click("map-zoom-in", cx);
        assert_ne!(w.find("map-zoom-out").disabled(), Some(true));
        let center = surface.bounds().center();
        // Move the previous point exactly to the centre. Dragging alone
        // must not select it, but a subsequent click on that spot must.
        let previous_position = |cx: &App| v.desktop.read(cx).map_position(1);
        let before = previous_position(cx);
        assert!(before.x < center.x - px(100.));
        w.drag(before, center, cx);
        assert!(w.find("map-reading").label().unwrap().contains("Úsek 2"));
        let after = previous_position(cx);
        assert!((after.x - center.x).abs() < px(2.));
        assert!((after.y - center.y).abs() < px(2.));
        w.click("map-surface", cx);
        assert!(w.find("map-reading").label().unwrap().contains("Úsek 1"));
        w.click("map-fit", cx);
        let fitted = previous_position(cx);
        assert_ne!(w.find("map-zoom-out").disabled(), Some(true));
        w.click("map-zoom-out", cx);
        assert!(previous_position(cx).x > fitted.x);
        w.click("map-country", cx);
        assert_eq!(w.find("map-zoom-out").disabled(), Some(true));
        w.click("map-fit", cx);
        assert_eq!(previous_position(cx), fitted);
        w.click("map-prev", cx);
        w.click("map-surface", cx);
        assert!(w.find("map-reading").label().unwrap().contains("Úsek 2"));
        w.press("escape", cx);
        assert!(v.desktop.read(cx).page == Page::Results);
    });
}

#[gpui_kit::test]
fn frequency_map_switches_networks_and_preserves_selection(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &["meranie_lte.csv", "meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("mode", 1usize), cx);
        w.click(("radio", 0usize), cx);
        w.click(("radio", 3usize), cx);
        w.click("process", cx);
    });
    v.finished(cx);
    v.frame(cx, |w, cx| {
        w.click("view-map", cx);
        assert_eq!(
            w.find(("map-layer", 0usize)).label(),
            Some("5G  ·  231 / 1")
        );
        assert_eq!(
            w.find(("map-layer", 1usize)).label(),
            Some("LTE  ·  231 / 1")
        );
        assert!(w.find("map-reading").label().unwrap().contains("Zhoda BW"));
        w.click("map-next", cx);
        let nr = w.find("map-reading").label().unwrap().to_owned();
        w.click(("map-layer", 1usize), cx);
        let lte = w.find("map-reading").label().unwrap().to_owned();
        assert_eq!(nr.split(" · ").next(), lte.split(" · ").next());
        assert_ne!(nr, lte);
        w.click(("map-layer", 0usize), cx);
        assert_eq!(nr, w.find("map-reading").label().unwrap());
        w.click("map-back", cx);
        assert!(v.desktop.read(cx).page == Page::Results);
    });
}

#[gpui_kit::test]
fn new_coverage_runs_from_compact_home_and_keeps_old_export_separate(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.task(), Mode::Coverage);
        assert_eq!(c.coverage.technology, Technology::Sa);
        assert_eq!(c.column_mapping_names["frequency"], "SSRef");
        assert!(w.find(("coverage-mode", 2usize)).bounds().right() <= px(666.));
        assert!(w.find("process").bounds().bottom() <= px(640.));
        assert!(w.find("Zohľadniť SINR").visible());
        w.click("Zohľadniť SINR", cx);
        assert!(!v.desktop.read(cx).config(cx).unwrap().coverage.use_sinr);
        w.click("Zohľadniť SINR", cx);
        w.click("process", cx);
    });
    let summary = v.finished(cx);
    assert_eq!(
        (
            summary.unique_zones,
            summary.exported_rows,
            summary.generated_rows
        ),
        (5, 20, 17)
    );
    assert!(summary.zones_file.ends_with("_coverage_5g_sa_zones.csv"));
    assert_eq!(summary.coverage_stats[0].outside, 2);
    v.frame(cx, |w, cx| {
        let first = w.find(("coverage-row", 0usize));
        assert!(first.label().unwrap().contains("2 / 5"));
        assert!(first.bounds().right() <= px(666.));
        w.click("view-map", cx);
        assert!(w.find("map-reading").label().unwrap().contains("Úsek 0"));
        w.click("map-next", cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Nevyhovuje")
        );
        w.click("map-surface", cx);
        assert!(w.find("map-reading").label().unwrap().contains("Doplnené"));
        w.click(("mode", 0usize), cx);
        let old = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(old.task(), Mode::Zones);
        assert_ne!(engine::outputs(&old)[0], summary.zones_file);
    });
}

#[gpui_kit::test]
fn map_selects_segments_and_fills_an_interval_for_confirmation(cx: &mut TestAppContext) {
    let v = View::open(cx, (1290., 1110.), &["meranie_5g.csv"]);
    v.frame(cx, |w, cx| w.click("process", cx));
    v.finished(cx);
    v.frame(cx, |w, cx| {
        w.click("view-map", cx);
        w.click("map-next", cx);
        w.click(("range", 0usize), cx);
        w.click("map-surface", cx);
        w.click(("range", 1usize), cx);
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(
            (c.coverage.start_segment, c.coverage.end_segment),
            (Some(1), Some(2))
        );
        w.click("map-range-reset", cx);
        w.click("map-prev", cx);
        w.click(("map-cut", 0usize), cx);
        w.click(("map-cut", 0usize), cx);
        assert_eq!(v.desktop.read(cx).page, Page::Time);
        assert_eq!(w.find(("time-input", 0usize)).value(), Some("14:00:12.000"));
        assert_eq!(w.find("process").disabled(), Some(true));
        w.click(("confirm-time", 0usize), cx);
        w.click("edit-files", cx);
        let a = v.files.path().join("cut.csv");
        let b = v.files.path().join("cut_stats.csv");
        replace(w, cx, ("output-path", 0usize), a.to_str().unwrap());
        replace(w, cx, ("output-path", 1usize), b.to_str().unwrap());
        w.click("process", cx);
    });
    let s = v.finished(cx);
    assert_eq!(
        (s.excluded_zones, s.exported_zones, s.exported_rows),
        (1, 4, 16)
    );
    assert!(
        !std::fs::read_to_string(s.zones_file)
            .unwrap()
            .contains("segment_1;")
    );
}

#[gpui_kit::test]
fn area_form_runs_through_qgis_results_and_switches_environment(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &["meranie_lte.csv"]);
    let grid = v.files.path().join("grid.csv");
    std::fs::write(
        &grid,
        "ID,POCET_OBYV,X_UTM,Y_UTM\n41,90,209900,5339200\n42,10,210000,5339200\n43,500,210100,5339200",
    )
    .unwrap();
    v.frame(cx, |w, cx| {
        w.click(("coverage-mode", 1usize), cx);
        assert_eq!(w.find("process").disabled(), Some(true));
        replace(w, cx, "Mriežka UTM 34N · 100 m", grid.to_str().unwrap());
        replace(w, cx, "Budova", "30");
        w.click(("page", Page::Mapping as usize), cx);
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.task(), Mode::Area);
        assert_eq!(c.coverage.building_db, 30.);
        assert_eq!(c.column_mapping_names["frequency"], "Frequency");
        w.click(("page", Page::Map as usize), cx);
    });
    v.frame(cx, |w, cx| w.click("map-reference", cx));
    v.frame(cx, |w, cx| {
        assert_eq!(
            w.find("map-reference-info").label(),
            Some("Zóny v mriežke · 3")
        );
        assert!(w.find("map-reading").label().unwrap().contains("Zóna 41"));
        w.click("map-grid-fit", cx);
        let definition =
            engine::ReferenceGrid::read(grid.to_str().unwrap(), "", &Default::default()).unwrap();
        let mut missing = None;
        let [a, _, b, _] = definition.corners();
        definition.visit(a, b, |cell| {
            if cell.id == 43 {
                missing = Some(cell.projected())
            }
        });
        let at = v.desktop.read(cx).screen_at(missing.unwrap());
        w.click_at(
            "map-surface",
            at - w.find("map-surface").bounds().origin,
            cx,
        );
        assert_eq!(
            w.find("map-reference-cell").label(),
            Some("Zóna 43 · 500 obyv.")
        );
        w.click("map-reference-close", cx);
        w.click("map-back", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Mapping);
        w.click("process", cx);
    });
    let s = v.finished(cx);
    assert_eq!(s.coverage_stats[0].residents, 100);
    assert_eq!(s.coverage_stats[0].inside, 0);
    assert_eq!(s.diagnostics.unwrap().outside_grid, 1);
    v.frame(cx, |w, cx| {
        assert!(
            w.find(("coverage-row", 0usize))
                .label()
                .unwrap()
                .contains("Obyvatelia")
        );
        w.click("view-map", cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Zóna ID 41 · Vyhovuje")
        );
        w.click("map-environment", cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Nevyhovuje")
        );
        w.click("map-both", cx);
    });
    v.frame(cx, |w, cx| {
        assert_eq!(w.find("map-surface").label(), Some("Mapa meraní · 6 bodov"));
        w.click("map-reference", cx);
    });
    v.frame(cx, |w, cx| {
        assert_eq!(
            w.find("map-reference-info").label(),
            Some("Zóny v mriežke · 3")
        );
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Obyvatelia zóny · 90")
        );
        w.click("map-grid-fit", cx);
        w.click("map-surface", cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Zóna ID 42")
        );
        w.click("map-results", cx);
        assert_eq!(w.find("map-surface").label(), Some("Mapa meraní · 2 body"));
    });
}

#[gpui_kit::test]
fn nsa_station_pair_writes_csv_workbook_and_map_from_the_same_run(cx: &mut TestAppContext) {
    let v = View::open(cx, (1320., 1480.), &["meranie_5g.csv"]);
    let aux = v.files.path().join("lte.csv");
    std::fs::write(&aux, include_str!("../../examples/meranie_lte.csv")).unwrap();
    let template = v.files.path().join("stations.xlsx");
    let mut book = umya_spreadsheet::new_file();
    let sheet = book.sheet_mut(0).unwrap();
    sheet.cell_mut("A2").set_value("Dátum");
    sheet.cell_mut("E1").set_value("231");
    sheet.cell_mut("F1").set_value("1");
    umya_spreadsheet::writer::xlsx::write(&book, &template).unwrap();
    v.frame(cx, |w, cx| {
        w.click(("coverage-mode", 2usize), cx);
        w.click(("technology", Technology::Nsa as usize), cx);
        replace(w, cx, "Polomer stanovišťa", "600");
        v.desktop
            .update(cx, |a, cx| a.add(List::Lte, vec![aux], w, cx));
        w.render_frame(cx);
        w.click("Vyplniť šablónu Excelu", cx);
        assert_eq!(w.find("process").disabled(), Some(true));
        replace(w, cx, "Šablóna XLSX", template.to_str().unwrap());
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.coverage.lte.input_file_paths.len(), 1);
        assert_eq!(engine::destinations(&c).len(), 3);
        w.click("process", cx);
    });
    let s = v.finished(cx);
    assert_eq!((s.exported_zones, s.generated_rows), (1, 3));
    assert_eq!(s.operator_stats[0].good, 1);
    let wb = umya_spreadsheet::reader::xlsx::read(s.workbook_file).unwrap();
    assert_eq!(wb.sheet(0).unwrap().cell("H3").unwrap().value(), "yes");
    v.frame(cx, |w, cx| {
        assert!(w.find(("copy-result", 2usize)).visible());
        w.click("view-map", cx);
        let info = w.find("map-reading");
        let text = info.label().unwrap();
        assert!(text.contains("Stanovište 1") && text.contains("LTE áno"));
    });
}

#[gpui_kit::test]
fn map_keeps_global_ids_but_restarts_distance_for_separate_drives(cx: &mut TestAppContext) {
    let v = View::open(cx, (1290., 1110.), &["meranie_5g.csv"]);
    let second = v.files.path().join("east.csv");
    let data = include_str!("../../examples/meranie_5g.csv")
        .replace("17.10", "20.40")
        .replace(";14:", ";15:");
    std::fs::write(&second, data).unwrap();
    v.frame(cx, |w, cx| {
        v.desktop
            .update(cx, |a, cx| a.add(List::Main, vec![second], w, cx));
    });
    v.frame(cx, |w, cx| w.click("process", cx));
    let s = v.finished(cx);
    assert_eq!((s.unique_zones, s.exported_rows), (10, 40));
    assert_eq!(s.diagnostics.unwrap().route_starts, [0, 5]);
    v.frame(cx, |w, cx| {
        w.click("view-map", cx);
        assert!(w.find("map-reading").label().unwrap().contains("Trasa 1"));
        for _ in 0..5 {
            w.click("map-next", cx);
        }
        let info = w.find("map-reading");
        let caption = info.label().unwrap();
        assert!(caption.contains("Trasa 2") && caption.contains("Úsek 5"));
        assert!(caption.contains("0,0 m") && !caption.contains("500,0 m"));
        w.click(("range", 0usize), cx);
        assert_eq!(
            v.desktop
                .read(cx)
                .config(cx)
                .unwrap()
                .coverage
                .start_segment,
            Some(5)
        );
    });
}

#[gpui_kit::test]
fn continuous_drive_order_and_map_selection_follow_the_active_inputs(cx: &mut TestAppContext) {
    let v = View::open(cx, (1290., 1300.), &[]);
    let lines: Vec<_> = include_str!("../../examples/meranie_5g.csv")
        .lines()
        .collect();
    let part1 = v.files.path().join("start.csv");
    let part2 = v.files.path().join("finish.csv");
    std::fs::write(&part1, lines[..4].join("\n")).unwrap();
    std::fs::write(&part2, format!("{}\n{}", lines[0], lines[4])).unwrap();
    v.frame(cx, |w, cx| {
        v.desktop.update(cx, |a, cx| {
            a.add(List::Main, vec![part2, part1.clone()], w, cx)
        });
    });
    v.frame(cx, |w, cx| {
        assert!(
            !v.desktop
                .read(cx)
                .config(cx)
                .unwrap()
                .coverage
                .contiguous_files
        );
        w.click("Časti jednej jazdy", cx);
        w.click(("part-up", 1usize), cx);
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.input_file_paths[0], part1.to_str().unwrap());
        assert!(c.coverage.contiguous_files);
        w.click("process", cx);
    });
    let s = v.finished(cx);
    assert_eq!(s.unique_zones, 5);
    v.frame(cx, |w, cx| {
        w.click("view-map", cx);
        w.click("map-next", cx);
        w.click(("range", 0usize), cx);
        w.click(("map-cut", 0usize), cx);
        for _ in 0..3 {
            w.click("map-next", cx);
        }
        w.click(("map-cut", 1usize), cx);
        assert_eq!(v.desktop.read(cx).page, Page::Time);
        assert_eq!(w.find(("time-input", 0usize)).value(), Some("14:00:12.000"));
        w.click(("confirm-time", 0usize), cx);
        w.click("edit-files", cx);
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.coverage.start_segment, Some(1));
        assert_eq!(c.time_windows[0].end, "10.09.2026 14:00:36.000");
        replace(w, cx, "Dĺžka úseku", "50");
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.zone_size_m, 50.);
        assert_eq!(c.coverage.start_segment, None);
    });
}

#[gpui_kit::test]
fn area_nsa_protocol_from_three_technologies_and_companion_gsm_selection(cx: &mut TestAppContext) {
    let v = View::open(cx, (1350., 2060.), &["meranie_5g.csv"]);
    let input = |name: &str, data: &str| {
        let path = v.files.path().join(name);
        std::fs::write(&path, data).unwrap();
        path
    };
    let grid = input(
        "grid.csv",
        "ID,POCET_OBYV,X_UTM,Y_UTM\n41,90,209900,5339200\n42,10,210000,5339200",
    );
    let lte = input("lte.csv", include_str!("../../examples/meranie_lte.csv"));
    let gsm = input(
        "gsm.csv",
        "Latitude;Longitude;MCC;MNC;Frequency;TotalPower;SCHPower\n48.14;17.10000;231;1;950000000;-92;-115\n48.14;17.102;231;1;950000000;-99;-110",
    );
    let template = v.files.path().join("area.xlsx");
    let mut book = umya_spreadsheet::new_file();
    let sheet = book.sheet_mut(0).unwrap();
    for (i, key) in [
        "Meraná obec",
        "Dátum merania",
        "Korekcia výšky antény (dB)",
        "Korekcia vnútorného prostredia (dB)",
    ]
    .iter()
    .enumerate()
    {
        sheet.cell_mut((1u32, i as u32 + 1)).set_value_string(*key);
    }
    for (i, tech) in [(6u32, "GSM"), (12, "LTE"), (18, "5G NR")] {
        sheet.cell_mut((1u32, i)).set_value_string(tech);
        sheet.cell_mut((1u32, i + 1)).set_value_string("231/1");
        sheet
            .cell_mut((1u32, i + 2))
            .set_value_string("Celkový počet zón 100x100m/obyvateľov");
    }
    umya_spreadsheet::writer::xlsx::write(&book, &template).unwrap();
    v.frame(cx, |w, cx| {
        w.click(("coverage-mode", 1usize), cx);
        w.click(("technology", Technology::Nsa as usize), cx);
        replace(w, cx, "Mriežka UTM 34N · 100 m", grid.to_str().unwrap());
        w.click("Vyplniť šablónu Excelu", cx);
        assert_eq!(w.find("process").disabled(), Some(true));
        v.desktop.update(cx, |a, cx| {
            a.add(List::Lte, vec![lte], w, cx);
            a.add(List::Gsm, vec![gsm], w, cx);
        });
        w.render_frame(cx);
        replace(w, cx, "Meraná obec", "Test");
        replace(w, cx, "Šablóna XLSX", template.to_str().unwrap());
        w.click("Použiť SCHPower pre GSM", cx);
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.coverage.gsm.column_mapping_names["rsrp"], "SCHPower");
        assert_eq!(c.coverage.lte.input_file_paths.len(), 1);
        assert_eq!(c.coverage.municipality, "Test");
        w.click("process", cx);
    });
    let s = v.finished(cx);
    assert_eq!(s.coverage_stats.len(), 12);
    assert_eq!(s.exported_rows, 24);
    let wb = umya_spreadsheet::reader::xlsx::read(s.workbook_file).unwrap();
    let sh = wb.sheet(0).unwrap();
    assert_eq!(sh.cell("B1").unwrap().value(), "Test");
    assert_eq!(sh.cell("B7").unwrap().value_number(), Some(0.5));
    assert_eq!(sh.cell("F7").unwrap().value_number(), Some(0.1));
    assert_eq!(sh.cell("F19").unwrap().value_number(), Some(0.9));
    assert_eq!(sh.cell("B20").unwrap().value(), "2/100");
}

#[gpui_kit::test]
fn map_shows_every_fix_before_export_and_cycles_matching_locations(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_lte.csv", "meranie_5g.csv"]);
    let path = v.files.path().join("meranie_lte.csv");
    let row = engine::read_observations(
        &engine::MapInput {
            path: path.to_str().unwrap().into(),
            ..Default::default()
        },
        &Default::default(),
    )
    .unwrap()
    .points[0];
    v.frame(cx, |w, cx| {
        w.click(("mode", 0usize), cx);
        w.click(("geometry", 1usize), cx);
        w.click(("page", Page::Map as usize), cx);
    });
    v.frame(cx, |w, cx| {
        assert_eq!(w.find("map-surface").label(), Some("Mapa meraní · 8 bodov"));
        assert_eq!(
            w.find("map-count").label(),
            Some("Body s GPS · 8   /   Preskočené GPS · 0")
        );
        assert_eq!(w.find("map-both").disabled(), Some(true));
        assert_eq!(w.find("map-results").disabled(), Some(true));
        assert!(w.find("map-file").visible());
        assert!(w.find("map-network").visible());
        let info = w.find("map-reading");
        let text = info.label().unwrap();
        assert!(
            text.contains("231 / 3") && text.contains("PCI 31") && text.contains("-96.00 dBm"),
            "{text}"
        );
        let at = |w: &Window, cx: &App| {
            v.desktop.read(cx).screen_at((row.east, row.north))
                - w.find("map-surface").bounds().origin
        };
        let offset = at(w, cx);
        w.click_at("map-surface", offset, cx);
        let info = w.find("map-reading");
        let text = info.label().unwrap();
        assert!(
            text.contains("meranie_5g.csv") && text.contains("-92.00 dBm"),
            "{text}"
        );
        w.click_at("map-surface", offset, cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("meranie_lte.csv")
        );
        w.press("right", cx);
        assert!(w.find("map-reading").label().unwrap().contains("riadok 3"));
        w.click("map-reference", cx);
        assert!(
            w.find("map-reference-info")
                .label()
                .unwrap()
                .contains("100 m")
        );
        assert!(w.find("map-reading").label().unwrap().contains("Štvorec"));
        let (x, y) = row.outline(100.)[0];
        let inside = v.desktop.read(cx).screen_at((x + 7., y + 7.));
        assert!((inside.y - w.find("map-surface").bounds().origin.y - at(w, cx).y).abs() > px(16.));
        w.click_at(
            "map-surface",
            inside - w.find("map-surface").bounds().origin,
            cx,
        );
        assert!(w.find("map-reading").label().unwrap().contains("riadok 2"));
        w.click("map-base", cx);
        w.click("map-grid", cx);
        w.click("map-power", cx);
        let before = at(w, cx);
        w.scroll(
            "map-surface",
            gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., 3.)),
            cx,
        );
        assert_ne!(before, at(w, cx));
        w.press("0", cx);
        assert_eq!(before, at(w, cx));
        w.press("escape", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Files);
    });
    assert_eq!(std::fs::read_dir(v.files.path()).unwrap().count(), 2);
}

#[gpui_kit::test]
fn imported_and_processed_layers_share_a_view_only_for_matching_inputs(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &["meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("mode", 0usize), cx);
        w.click("Doplniť prázdne zóny a úseky", cx);
        w.click("process", cx);
    });
    v.finished(cx);
    v.frame(cx, |w, cx| {
        w.click("view-map", cx);
        assert_ne!(w.find("map-both").disabled(), Some(true));
        w.click("map-both", cx);
    });
    v.frame(cx, |w, cx| {
        assert_eq!(w.find("map-surface").label(), Some("Mapa meraní · 9 bodov"));
        w.click("map-zoom-in", cx);
        let first = v.desktop.read(cx).map_position(0);
        w.click("map-raw", cx);
        assert_eq!(v.desktop.read(cx).map_position(0), first);
        assert_eq!(w.find("map-surface").label(), Some("Mapa meraní · 4 body"));
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("-92.00 dBm")
        );
        w.click("map-results", cx);
        assert_eq!(v.desktop.read(cx).map_position(0), first);
        assert_eq!(w.find("map-surface").label(), Some("Mapa meraní · 5 bodov"));
        w.click("map-raw", cx);
        let file = v.files.path().join("meranie_5g.csv");
        let mut data = std::fs::read_to_string(&file).unwrap();
        data.push_str("\n10.9.2026;14:00:38;48.14;17.107;231;1;54;424000;2120000000;-82;12\n");
        std::fs::write(file, data).unwrap();
        w.click("map-refresh", cx);
    });
    v.frame(cx, |w, cx| {
        assert_eq!(w.find("map-surface").label(), Some("Mapa meraní · 5 bodov"));
        assert_eq!(w.find("map-both").disabled(), Some(true));
        w.click("map-results", cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("-91.00 dBm")
        );
        w.click("map-back", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Results);
    });
}

#[gpui_kit::test]
fn map_accepts_gps_only_and_a_broken_source_does_not_hide_valid_points(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &[]);
    v.frame(cx, |w, cx| {
        w.click(("page", Page::Map as usize), cx);
        assert!(w.find("map-add").visible());
        let paths = ["gps.csv", "broken.csv", "gps2.csv"].map(|name| v.files.path().join(name));
        std::fs::write(&paths[0], "Lat;Lng\n48.14;17.10\n0;0\n48.14;17.102\n").unwrap();
        std::fs::write(&paths[1], "Time;Noise\n12;13\n").unwrap();
        std::fs::write(&paths[2], "Latitude;Longitude\n48.142;17.10\n").unwrap();
        v.desktop
            .update(cx, |a, cx| a.add(List::Main, paths.to_vec(), w, cx));
    });
    v.frame(cx, |w, cx| {
        assert_eq!(
            w.find("map-count").label(),
            Some("Body s GPS · 3   /   Preskočené GPS · 1")
        );
        assert_eq!(w.find("process").disabled(), Some(true));
        w.click("map-next", cx);
        w.click("map-next", cx);
        assert!(w.find("map-reading").label().unwrap().contains("gps2.csv"));
    });
}

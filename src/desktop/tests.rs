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

    fn settle(&self, cx: &mut TestAppContext) {
        for _ in 0..15 {
            cx.dispatcher.advance_clock(Duration::from_millis(100));
            cx.run_until_parked();
            if cx.read(|cx| !self.desktop.read(cx).locked()) {
                return;
            }
        }
        panic!("job did not finish");
    }
    fn check(&self, cx: &mut TestAppContext) {
        self.frame(cx, |w, cx| {
            let app = self.desktop.read(cx);
            let name = if app.page == Page::Files {
                "inspect"
            } else {
                "recheck"
            };
            assert!(
                w.try_find(name).is_some(),
                "missing {name} on {:?} · {:?} · {:?}",
                app.page,
                app.file_hint(cx),
                app.error
            );
            w.click(name, cx);
        });
        self.settle(cx);
        self.frame(cx, |_, cx| {
            let app = self.desktop.read(cx);
            assert!(
                app.page == Page::Review && app.checked_now(cx).is_some(),
                "{:?} · {:?} · {:?}",
                app.page,
                app.error,
                app.logs
            );
        });
    }
    fn settings(&self, cx: &mut TestAppContext) {
        self.check(cx);
        self.frame(cx, |w, cx| {
            let check = self.desktop.read(cx).checked_now(cx).unwrap();
            assert!(check.report.blocked.is_none(), "{:?}", check.report);
            w.click("continue", cx);
            assert_eq!(self.desktop.read(cx).page, Page::Settings);
        });
    }
    fn calculate(&self, cx: &mut TestAppContext) {
        self.frame(cx, |w, cx| w.click("process", cx));
        self.settle(cx);
        self.frame(cx, |w, cx| {
            if self.desktop.read(cx).page == Page::Review && w.try_find("continue").is_some() {
                w.click("continue", cx);
                w.click("process", cx);
            }
        });
        self.settle(cx);
        self.frame(cx, |_, cx| {
            let app = self.desktop.read(cx);
            assert!(
                app.page == Page::Results && app.unsaved() && !app.locked(),
                "{:?} · {:?} · {:?}",
                app.page,
                app.error,
                app.logs
            );
        });
    }
    fn export(&self, cx: &mut TestAppContext) -> Summary {
        self.frame(cx, |w, cx| w.click("export", cx));
        self.settle(cx);
        self.frame(cx, |w, cx| {
            let app = self.desktop.read(cx);
            assert_eq!(app.page, Page::Results, "{:?} · {:?}", app.error, app.logs);
            assert!(!app.locked() && !app.unsaved());
            let done = app.result.as_ref().unwrap();
            for path in &done.saved {
                assert!(Path::new(path).is_file());
            }
            assert!(w.try_find(("copy-result", 0usize)).is_some());
            done.summary.clone()
        })
    }
    fn finished(&self, cx: &mut TestAppContext) -> Summary {
        if cx.read(|cx| self.desktop.read(cx).page != Page::Settings) {
            self.settings(cx);
        }
        self.calculate(cx);
        self.frame(cx, |w, cx| {
            let app = self.desktop.read(cx);
            let done = app.result.as_ref().unwrap();
            assert!(
                done.draft
                    .existing_outputs(&app.export_config(done, cx), &app.protected_inputs(cx))
                    .unwrap()
                    .is_empty()
            );
            w.click("paths", cx);
        });
        self.export(cx)
    }
}

#[gpui_kit::test]
fn compact_layout_and_standard_export(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
    });
    v.settings(cx);
    v.frame(cx, |w, cx| {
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
        assert!(row.bounds().right() <= px(990.));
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

fn scroll_down(w: &mut Window, page: Page, cx: &mut App) {
    w.scroll(
        ("page-scroll", page as usize),
        gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-480.))),
        cx,
    );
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
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        w.click("open-filters", cx);
        assert!(v.desktop.read(cx).filter_paths().is_empty());
        assert!(w.find(("browse", List::Rules as usize)).visible());
        let custom = v.files.path().join("vlastny.txt");
        std::fs::write(&custom, r#""MNC"=1; ("Frequency"=806000000)"#).unwrap();
        v.desktop.update(cx, |a, cx| {
            a.add(List::Rules, vec![custom.clone(), custom], w, cx)
        });
        w.render_frame(cx);
        assert_eq!(v.desktop.read(cx).filter_paths().len(), 1);
        w.click(("active-rule", 0usize), cx);
        assert!(v.desktop.read(cx).filter_paths().is_empty());
        w.click(("step", 0usize), cx);
        w.click(("mode", 1usize), cx);
        assert!(v.desktop.read(cx).current_filters().files.is_empty());
        assert_eq!(v.desktop.read(cx).sources[0].technology, "lte");
        assert_eq!(v.desktop.read(cx).sources[1].technology, "5g");
        w.click(("radio", 0usize), cx);
        w.click(("radio", 3usize), cx);
    });
    v.settings(cx);
    v.frame(cx, |w, cx| {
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
        assert!(cfg.filter_paths.unwrap().is_empty());
    });
    let summary = v.finished(cx);
    assert_eq!(summary.corrected_mnc, 1);
    assert_eq!(summary.exported_rows, 6);
    assert_eq!(summary.frequency_stats.len(), 2);
    v.frame(cx, |w, _| {
        // An unfiltered pass is not a measured match rate.
        assert!(w.try_find(("breakdown", 0usize)).is_none());
    });
    for numbers in summary.frequency_stats {
        assert_eq!(
            (numbers.rows, numbers.matching, numbers.matching_bw),
            (3, 3, 3)
        );
    }
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        assert_eq!(v.desktop.read(cx).current_filters().files.len(), 1);
        assert!(v.desktop.read(cx).filter_paths().is_empty());
        w.click(("step", 0usize), cx);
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
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        w.click("time", cx);
        w.click("add-time", cx);
        assert_eq!(w.find(("date-input", 0usize)).value(), Some("10.09.2026"));
        assert!(v.desktop.read(cx).config(cx).is_err());
        replace(w, cx, ("time-input", 0usize), "14:00:12");
        replace(w, cx, ("time-input", 1usize), "14:00:12");
        w.click(("confirm-time", 0usize), cx);
        assert_eq!(v.desktop.read(cx).config(cx).unwrap().time_windows.len(), 1);
        w.click(("pick-date", 1usize), cx);
    });
    v.frame(cx, |w, cx| {
        w.click(("day", 11usize), cx);
        assert_eq!(w.find(("date-input", 1usize)).value(), Some("11.09.2026"));
        assert!(v.desktop.read(cx).config(cx).is_err());
        w.click("Zohľadniť časové výrezy", cx);
        assert!(
            v.desktop
                .read(cx)
                .config(cx)
                .unwrap()
                .time_windows
                .is_empty()
        );
        assert!(v.desktop.read(cx).config(cx).is_ok());
        w.click("Zohľadniť časové výrezy", cx);
        assert!(v.desktop.read(cx).config(cx).is_err());
        assert_eq!(w.find(("date-input", 1usize)).value(), Some("11.09.2026"));
        replace(w, cx, ("date-input", 1usize), "10.09.2026");
        w.click(("confirm-time", 0usize), cx);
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
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        w.click("Synchronizovať 5G NR s NSA LTE", cx);
        assert!(v.desktop.read(cx).config(cx).is_err());
        v.desktop.update(cx, |a, cx| {
            a.add(List::Nsa, vec![path.clone(), path], w, cx)
        });
        w.render_frame(cx);
        w.click("open-filters", cx);
        assert!(v.desktop.read(cx).filter_paths().is_empty());
    });
    v.settings(cx);
    v.frame(cx, |w, cx| {
        replace(w, cx, "Tolerancia času", "-1");
        assert!(v.desktop.read(cx).config(cx).is_err());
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
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        w.click("paths", cx);
        replace(w, cx, ("output-path", 0usize), path.to_str().unwrap());
        w.click("export", cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(!app.locked() && app.unsaved());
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
        w.click("back", cx);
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
        assert!(v.desktop.read(cx).page == Page::Results);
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
        assert_eq!(v.desktop.read(cx).page, Page::Welcome);
        w.click(("coverage-mode", 0usize), cx);
        assert!(v.desktop.read(cx).config(cx).is_err());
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
        assert!(v.desktop.read(cx).config(cx).is_err());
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
        w.click("help", cx);
        // Help has task-specific instructions. Scroll to its footer even
        // when the additional PDF section wraps across several lines.
        for _ in 0..3 {
            if w.find("about").visible() {
                break;
            }
            scroll_down(w, Page::Help, cx);
        }
        w.click("about", cx);
        assert!(v.desktop.read(cx).page == Page::About);
        w.click("back", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Help);
        w.click("back", cx);
        assert!(v.desktop.read(cx).page == Page::Files);
        w.click(("remove", 0usize), cx);
        assert!(v.desktop.read(cx).config(cx).is_err());
        assert!(v.desktop.read(cx).sources.is_empty());
    });
}

#[gpui_kit::test]
fn cancel_button_unlocks_the_editor_and_preserves_destinations(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    v.settings(cx);
    let paths = v.frame(cx, |w, cx| {
        let config = v.desktop.read(cx).config(cx).unwrap();
        let dest = engine::outputs(&config);
        for path in &dest {
            std::fs::write(path, "prior").unwrap();
        }
        w.click("process", cx);
        w.render_frame(cx);
        assert!(w.find("cancel-job").visible());
        w.click("cancel-job", cx);
        assert!(v.desktop.read(cx).job.as_ref().unwrap().stop.is_cancelled());
        dest
    });
    cx.dispatcher.advance_clock(Duration::from_secs(1));
    v.frame(cx, |_, cx| {
        let app = v.desktop.read(cx);
        assert!(!app.locked() && app.error.is_none());
        assert!(app.logs.last().unwrap().contains("zrušená"));
        assert!(v.desktop.read(cx).config(cx).is_ok());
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
    v.frame(cx, |_, cx| {
        let app = v.desktop.read(cx);
        assert!(app.loading && app.error.is_none());
        assert!(v.desktop.read(cx).config(cx).is_err());
    });
    cx.dispatcher.advance_clock(Duration::from_secs(298));
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(!app.loading);
        assert!(app.error.as_ref().unwrap().contains("päť minút"));
        assert!(app.sources[0].schema.is_none());
        assert!(v.desktop.read(cx).config(cx).is_err());
        w.click("reload", cx);
    });
    v.frame(cx, |_, cx| {
        let app = v.desktop.read(cx);
        assert!(app.error.is_none() && !app.loading);
        assert!(app.sources[0].schema.is_some());
        assert!(v.desktop.read(cx).config(cx).is_ok());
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
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
    });
    v.settings(cx);
    v.frame(cx, |w, cx| {
        w.click("Doplniť prázdne zóny a úseky", cx);
    });
    v.finished(cx);
    v.frame(cx, |w, cx| {
        assert!(w.find("results-map").visible());
        w.click("results-map", cx);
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
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Bez meraní")
        );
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
fn filters_only_use_selected_txt_files_and_forget_removed_rules(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &["meranie_5g.csv"]);
    let a = v.files.path().join("first.txt");
    let b = v.files.path().join("second.TXT");
    for path in [&a, &b] {
        std::fs::write(path, r#""MNC"=2; ("Frequency"=2120000000)"#).unwrap();
    }
    v.frame(cx, |w, cx| {
        w.click("open-filters", cx);
        assert!(v.desktop.read(cx).current_filters().files.is_empty());
        assert!(w.try_find("reload-rules").is_none());
        v.desktop.update(cx, |app, cx| {
            app.add(List::Rules, vec![a.clone(), a.clone(), b.clone()], w, cx)
        });
        w.render_frame(cx);
        assert_eq!(v.desktop.read(cx).filter_paths().len(), 2);
        w.click("switch-all-rules", cx);
        assert!(v.desktop.read(cx).filter_paths().is_empty());
        w.click(("active-rule", 1usize), cx);
        assert_eq!(v.desktop.read(cx).filter_paths(), [b.to_string_lossy()]);
        w.click(("rule-preview", 1usize), cx);
        assert!(v.desktop.read(cx).rule_preview.is_some());
        w.click(("remove", List::Rules as usize * 1_000_000 + 1), cx);
        assert!(v.desktop.read(cx).rule_preview.is_none());
        assert!(v.desktop.read(cx).filter_paths().is_empty());
        assert!(
            v.desktop
                .read(cx)
                .protected_inputs(cx)
                .contains(&a.to_string_lossy().into_owned())
        );
        v.desktop
            .update(cx, |app, cx| app.add(List::Rules, vec![b.clone()], w, cx));
        w.render_frame(cx);
        assert_eq!(v.desktop.read(cx).filter_paths(), [b.to_string_lossy()]);
        w.click("switch-all-rules", cx);
        assert_eq!(v.desktop.read(cx).filter_paths().len(), 2);
        w.click(("clear", List::Rules as usize), cx);
        assert!(v.desktop.read(cx).current_filters().files.is_empty());
        assert!(v.desktop.read(cx).filter_paths().is_empty());
        assert!(a.exists() && b.exists());
        assert!(w.find(("browse", List::Rules as usize)).visible());
    });
}

#[gpui_kit::test]
fn frequency_map_switches_networks_and_preserves_selection(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &["meranie_lte.csv", "meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("mode", 1usize), cx);
        w.click(("radio", 0usize), cx);
        w.click(("radio", 3usize), cx);
        let txt = v.files.path().join("test.txt");
        std::fs::write(
            &txt,
            r#""MNC"=1; ("Frequency"=806000000) OR ("Frequency"=2120000000)"#,
        )
        .unwrap();
        v.desktop
            .update(cx, |a, cx| a.add(List::Rules, vec![txt], w, cx));
    });
    v.finished(cx);
    v.frame(cx, |w, cx| {
        for (i, key) in ["5G", "LTE"].iter().enumerate() {
            let row = w.find(("breakdown", i));
            assert!(row.visible());
            assert_eq!(
                row.label().unwrap(),
                format!("{key} · Riadky 3 · Stred 3 · Aj okraje 3")
            );
        }
        w.click("results-map", cx);
        assert_eq!(
            w.find(("map-layer", 0usize)).label(),
            Some("Orange · 5G · 231/1")
        );
        assert_eq!(
            w.find(("map-layer", 1usize)).label(),
            Some("Orange · LTE · 231/1")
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
        w.click(("step", 0usize), cx);
        assert!(w.find(("coverage-mode", 2usize)).bounds().right() <= px(990.));
        w.click(("coverage-mode", 0usize), cx);
        assert!(w.find("inspect").bounds().bottom() <= px(640.));
    });
    v.settings(cx);
    v.frame(cx, |w, cx| {
        scroll_down(w, Page::Settings, cx);
        w.click("advanced", cx);
        scroll_down(w, Page::Settings, cx);
        assert!(w.find("Zohľadniť SINR").visible());
        w.click("Zohľadniť SINR", cx);
        assert!(!v.desktop.read(cx).config(cx).unwrap().coverage.use_sinr);
        w.click("Zohľadniť SINR", cx);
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
        assert!(first.label().unwrap().contains("pokryté 2"));
        assert!(first.bounds().right() <= px(990.));
        w.click("results-map", cx);
        assert!(w.find("map-reading").label().unwrap().contains("Úsek 0"));
        w.click("map-next", cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Nevyhovuje")
        );
        w.click("map-surface", cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Bez meraní")
        );
        w.click("map-back", cx);
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        let old = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(old.task(), Mode::Zones);
        assert_ne!(engine::outputs(&old)[0], summary.zones_file);
    });
}

#[gpui_kit::test]
fn map_selects_segments_and_fills_an_interval_for_confirmation(cx: &mut TestAppContext) {
    let v = View::open(cx, (1290., 1110.), &["meranie_5g.csv"]);
    v.finished(cx);
    v.frame(cx, |w, cx| {
        w.click("results-map", cx);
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
        assert!(v.desktop.read(cx).config(cx).is_err());
        w.click(("confirm-time", 0usize), cx);
    });
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        w.click("paths", cx);
        let a = v.files.path().join("cut.csv");
        let b = v.files.path().join("cut_stats.csv");
        replace(w, cx, ("output-path", 0usize), a.to_str().unwrap());
        replace(w, cx, ("output-path", 1usize), b.to_str().unwrap());
    });
    let s = v.export(cx);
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
        w.click(("step", 0usize), cx);
        w.click(("coverage-mode", 1usize), cx);
        assert!(v.desktop.read(cx).config(cx).is_err());
        v.desktop
            .update(cx, |a, cx| a.set_grid(grid.to_str().unwrap().into(), w, cx));
        w.render_frame(cx);
        w.click("mapping", cx);
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.task(), Mode::Area);
        assert_eq!(c.column_mapping_names["frequency"], "Frequency");
        w.click("back", cx);
        w.click("raw-map", cx);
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
        assert_eq!(v.desktop.read(cx).page, Page::Files);
    });
    v.settings(cx);
    v.frame(cx, |w, cx| {
        replace(w, cx, "Útlm budovy", "30");
        assert_eq!(
            v.desktop.read(cx).config(cx).unwrap().coverage.building_db,
            30.
        );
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
                .contains("pokryté")
        );
        w.click("results-map", cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Zóna ID 41 · Vyhovuje")
        );
        w.click(("location", 1usize), cx);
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
fn nsa_station_csv_and_map_work_without_a_template(cx: &mut TestAppContext) {
    let v = View::open(cx, (1320., 1480.), &["meranie_5g.csv"]);
    let aux = v.files.path().join("lte.csv");
    std::fs::write(&aux, include_str!("../../examples/meranie_lte.csv")).unwrap();
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("coverage-mode", 2usize), cx);
        w.click(("technology", Technology::Nsa as usize), cx);
        replace(w, cx, "Polomer stanovišťa", "600");
        v.desktop
            .update(cx, |a, cx| a.add(List::Lte, vec![aux], w, cx));
        w.render_frame(cx);
        assert!(w.try_find("Vyplniť šablónu Excelu").is_none());
        assert!(w.try_find("Šablóna XLSX").is_none());
        assert!(
            v.desktop
                .read(cx)
                .config(cx)
                .unwrap()
                .coverage
                .template_path
                .is_empty()
        );
    });
    let s = v.finished(cx);
    assert_eq!((s.exported_zones, s.generated_rows), (1, 3));
    assert_eq!(s.operator_stats[0].good, 1);
    assert!(s.workbook_file.is_empty());
    v.frame(cx, |w, cx| {
        assert!(w.try_find(("copy-result", 2usize)).is_none());
        w.click("results-map", cx);
        let info = w.find("map-reading");
        let text = info.label().unwrap();
        assert!(text.contains("Stanovište 1") && text.contains("LTE áno"));
    });
}

fn station_template(dir: &Path) -> PathBuf {
    let template = dir.join("stations.xlsx");
    let mut book = umya_spreadsheet::new_file();
    let sheet = book.sheet_mut(0).unwrap();
    sheet.cell_mut("A2").set_value("Dátum");
    sheet.cell_mut("E1").set_value("231");
    sheet.cell_mut("F1").set_value("1");
    umya_spreadsheet::writer::xlsx::write(&book, &template).unwrap();
    template
}

#[gpui_kit::test]
fn nsa_station_protocol_requires_pairs_and_saves_only_an_xlsx(cx: &mut TestAppContext) {
    use protocol::Part;
    let v = View::open(cx, (1320., 1480.), &["meranie_5g.csv"]);
    let aux = v.files.path().join("lte.csv");
    std::fs::write(&aux, include_str!("../../examples/meranie_lte.csv")).unwrap();
    let template = station_template(v.files.path());
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("protocol", 1usize), cx);
        w.click(("technology", Technology::Nsa as usize), cx);
        assert!(v.desktop.read(cx).sources.is_empty());
        w.click("reuse-sources", cx);
    });
    v.frame(cx, |w, cx| {
        replace(w, cx, "Polomer stanovišťa", "600");
        w.click(("part-detail", Part::Template as usize), cx);
        replace(w, cx, "Šablóna XLSX", template.to_str().unwrap());
        assert!(w.try_find("inspect").is_none());
        assert!(v.desktop.read(cx).config(cx).is_err());
        v.desktop
            .update(cx, |a, cx| a.add_part(Part::Lte, &[aux], w, cx));
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.coverage.lte.input_file_paths.len(), 1);
        w.click(("technology", Technology::Sa as usize), cx);
        assert_eq!(w.find("Šablóna XLSX").value(), Some(""));
        assert!(w.find("template-reselect").visible());
        assert_eq!(
            v.desktop.read(cx).file_hint(cx),
            Some("Pridajte šablónu protokolu v XLSX.")
        );
        replace(w, cx, "Šablóna XLSX", template.to_str().unwrap());
        assert!(w.try_find("template-reselect").is_none());
        w.click(("technology", Technology::Nsa as usize), cx);
        assert_eq!(w.find("Šablóna XLSX").value(), Some(""));
        replace(w, cx, "Šablóna XLSX", template.to_str().unwrap());
        assert_eq!(v.desktop.read(cx).config(cx).unwrap(), c);
    });
    let s = v.finished(cx);
    assert_eq!(
        (s.exported_zones, s.generated_rows, s.exported_rows),
        (1, 0, 0)
    );
    assert!(s.zones_file.is_empty() && s.stats_file.is_empty());
    assert!(matches!(
        s.workbook_rows.as_slice(),
        [engine::WorkbookRow::Station {
            row: 3,
            station: 1,
            nr: Some(true),
            ..
        }]
    ));
    assert!(
        s.workbook_file
            .ends_with("_protokol_stanovistia_5g_nsa.xlsx")
    );
    let wb = umya_spreadsheet::reader::xlsx::read(s.workbook_file).unwrap();
    assert_eq!(wb.sheet(0).unwrap().cell("H3").unwrap().value(), "yes");
    v.frame(cx, |w, cx| {
        assert_eq!(v.desktop.read(cx).result.as_ref().unwrap().saved.len(), 1);
        assert!(w.try_find(("copy-result", 1usize)).is_none());
        assert!(w.find("results-map").visible());
        assert!(w.try_find("Riadky v CSV").is_none());
        w.click("paths", cx);
        assert!(w.try_find(("output-path", 0usize)).is_none());
        assert!(w.find("Výsledný zošit XLSX").visible());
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
    let s = v.finished(cx);
    assert_eq!((s.unique_zones, s.exported_rows), (10, 40));
    assert_eq!(s.diagnostics.unwrap().route_starts, [0, 5]);
    v.frame(cx, |w, cx| {
        w.click("results-map", cx);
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
        w.click(("coverage-mode", 0usize), cx);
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
    });
    let s = v.finished(cx);
    assert_eq!(s.unique_zones, 5);
    v.frame(cx, |w, cx| {
        w.click("results-map", cx);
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
    });
    v.frame(cx, |w, cx| {
        w.click(("step", 1usize), cx);
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.coverage.start_segment, Some(1));
        assert_eq!(c.time_windows[0].end, "10.09.2026 14:00:36.000");
        replace(w, cx, "Dĺžka úseku", "50");
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.zone_size_m, 50.);
        assert_eq!(c.coverage.start_segment, None);
    });
}

fn load_area_protocol(v: &View, cx: &mut TestAppContext) -> PathBuf {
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
        sheet
            .cell_mut((1u32, i))
            .set_value_string(format!("Vyhodnotenie pokrytia {tech}"));
        sheet.cell_mut((1u32, i + 1)).set_value_string("231/1");
        // The middle table uses the v7 layout. The outer two keep
        // their total below the operators.
        let total = if i == 12 {
            sheet.add_merge_cells("A12:D12");
            sheet.add_merge_cells("E12:H12");
            (5u32, i)
        } else {
            (1u32, i + 2)
        };
        sheet
            .cell_mut(total)
            .set_value_string("Celkový počet zón 100x100m/obyvateľov");
    }
    umya_spreadsheet::writer::xlsx::write(&book, &template).unwrap();
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("protocol", 0usize), cx);
        w.click(("technology", Technology::Nsa as usize), cx);
        v.desktop
            .update(cx, |a, cx| a.set_grid(grid.to_str().unwrap().into(), w, cx));
        w.render_frame(cx);
        w.click("reuse-sources", cx);
    });
    v.frame(cx, |w, cx| {
        assert!(v.desktop.read(cx).config(cx).is_err());
        v.desktop.update(cx, |a, cx| {
            a.add(List::Lte, vec![lte], w, cx);
            a.add(List::Gsm, vec![gsm], w, cx);
        });
        w.render_frame(cx);
        replace(w, cx, "Meraná obec", "Test");
        v.desktop.update(cx, |a, cx| {
            a.add_part(
                protocol::Part::Template,
                std::slice::from_ref(&template),
                w,
                cx,
            )
        });
    });
    template
}

#[gpui_kit::test]
fn area_protocol_switch_requires_a_new_template_and_keeps_measurements(cx: &mut TestAppContext) {
    use protocol::Part;
    let v = View::open(cx, (1280., 1080.), &["meranie_5g.csv"]);
    let template = load_area_protocol(&v, cx);
    let original = std::fs::read(&template).unwrap();
    v.check(cx);
    v.frame(cx, |w, cx| {
        w.click(("step", 1usize), cx);
        w.click(("technology", Technology::Nsa as usize), cx);
        let before = v.desktop.read(cx).checked_now(cx).unwrap().config.clone();
        assert!(w.try_find("template-reselect").is_none());
        let reselect = |w: &mut Window, cx: &mut App| {
            let app = v.desktop.read(cx);
            assert_eq!(
                app.file_hint(cx),
                Some("Pridajte šablónu protokolu v XLSX.")
            );
            assert!(app.checked.is_none() && app.error.is_none());
            assert!(
                w.try_find(("remove-part", Part::Template as usize))
                    .is_none()
            );
            assert!(w.try_find("inspect").is_none());
            assert!(w.find("template-reselect").visible());
            v.desktop.update(cx, |a, cx| {
                a.add_part(Part::Template, std::slice::from_ref(&template), w, cx)
            });
            w.render_frame(cx);
            assert!(w.try_find("template-reselect").is_none());
        };
        w.click(("technology", Technology::Sa as usize), cx);
        reselect(w, cx);
        w.click("Protokol DB", cx);
        reselect(w, cx);
        w.click("Protokol DB", cx);
        reselect(w, cx);
        w.click(("technology", Technology::Nsa as usize), cx);
        reselect(w, cx);
        assert_eq!(v.desktop.read(cx).config(cx).unwrap(), before);
    });
    v.check(cx);
    assert_eq!(std::fs::read(template).unwrap(), original);
}

#[gpui_kit::test]
fn switching_to_lte_preserves_the_prepared_nsa_workbook(cx: &mut TestAppContext) {
    let v = View::open(cx, (1280., 1080.), &["meranie_5g.csv"]);
    load_area_protocol(&v, cx);
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        w.click(("step", 1usize), cx);
        w.click(("technology", Technology::Lte as usize), cx);
        let app = v.desktop.read(cx);
        assert!(value(app.coverage_field(coverage::File::Template), cx).is_empty());
        assert!(app.unsaved() && !app.current_result(cx));
        w.click(("step", 4usize), cx);
        w.click("paths", cx);
    });
    let summary = v.export(cx);
    assert!(
        summary
            .workbook_file
            .ends_with("_protokol_obec_5g_nsa.xlsx")
    );
}

#[gpui_kit::test]
fn area_nsa_protocol_from_three_technologies_and_companion_gsm_selection(cx: &mut TestAppContext) {
    let v = View::open(cx, (1350., 2060.), &["meranie_5g.csv"]);
    load_area_protocol(&v, cx);
    // The protocol can use its own measurements to choose a cut, without
    // switching workspaces or depending on an earlier map of the results.
    v.frame(cx, |w, cx| {
        w.click("time", cx);
        w.click("time-map", cx);
    });
    v.frame(cx, |w, cx| {
        assert!(w.find("map-file").visible());
        v.click_fix("meranie_5g.csv", 0, w, cx);
        v.click_fix("meranie_5g.csv", 2, w, cx);
        w.click("cut-apply", cx);
        assert!(v.desktop.read(cx).reporting());
        assert_eq!(v.desktop.read(cx).config(cx).unwrap().time_windows.len(), 1);
        w.click(("delete-time", 0usize), cx);
    });
    v.settings(cx);
    v.frame(cx, |w, cx| {
        w.click("Použiť SCHPower pre GSM", cx);
        let c = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(c.coverage.gsm.column_mapping_names["rsrp"], "SCHPower");
        assert_eq!(c.coverage.lte.input_file_paths.len(), 1);
        assert_eq!(c.coverage.municipality, "Test");
    });
    let s = v.finished(cx);
    assert_eq!(s.coverage_stats.len(), 12);
    exports::check_workbook_pdf(&v, cx, &s.workbook_file, 3);
    assert_eq!(s.exported_rows, 0);
    assert!(s.stats_file.is_empty() && s.zones_file.is_empty());
    assert_eq!(s.workbook_rows.len(), 3);
    assert!(
        matches!(s.workbook_rows.first(),Some(engine::WorkbookRow::Area{row:7,stats}) if stats.technology=="GSM" && stats.outside==1)
    );
    assert!(s.workbook_file.ends_with("_protokol_obec_5g_nsa.xlsx"));
    let wb = umya_spreadsheet::reader::xlsx::read(s.workbook_file).unwrap();
    let sh = wb.sheet(0).unwrap();
    assert_eq!(sh.cell("B1").unwrap().value(), "Test");
    assert_eq!(sh.cell("B7").unwrap().value_number(), Some(0.5));
    assert_eq!(sh.cell("F7").unwrap().value_number(), Some(0.1));
    assert_eq!(sh.cell("F19").unwrap().value_number(), Some(0.9));
    assert_eq!(sh.cell("I12").unwrap().value(), "2/100");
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
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        w.click(("geometry", 1usize), cx);
        w.click("raw-map", cx);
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
        w.click("map-names", cx);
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
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
    });
    v.settings(cx);
    v.frame(cx, |w, cx| {
        w.click("Doplniť prázdne zóny a úseky", cx);
    });
    v.finished(cx);
    v.frame(cx, |w, cx| {
        w.click("results-map", cx);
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
        w.click(("coverage-mode", 0usize), cx);
        w.click("raw-map", cx);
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
        assert!(v.desktop.read(cx).config(cx).is_err());
        w.click("map-next", cx);
        w.click("map-next", cx);
        assert!(w.find("map-reading").label().unwrap().contains("gps2.csv"));
        w.click("map-time", cx);
        assert_eq!(w.find("cut-apply").disabled(), Some(true));
        assert!(w.try_find("cut-count").is_none());
        w.click("map-back", cx);
        assert!(w.find("map-reading").label().unwrap().contains("gps2.csv"));
    });
}

/// Two adjacent cells, one identified normally and one only by a rule.
fn fixture_area(v: &View, cx: &mut TestAppContext, swap: bool) -> (PathBuf, PathBuf) {
    let write = |name: &str, text: &str| {
        let p = v.files.path().join(name);
        std::fs::write(&p, text).unwrap();
        p
    };
    let grid = write(
        "grid.csv",
        "ID,POCET_OBYV,KOD_OBEC,X_UTM,Y_UTM\n41,35,003,209900,5339200\n42,15,003,210000,5339200",
    );
    let primary = write(
        "signal.csv",
        "Date;Time;Latitude;Longitude;MCC;MNC;PCI;NR-ARFCN;SSRef;SSS-RSRP;SSS-SINR;SS_PBCH-RSRP;SS_PBCH-SINR\n\
        10.9.2026;14:00:00;48.14;17.10075;;;42;424000;2120000000;-110.76;3.53;-95;5\n\
        10.9.2026;14:00:01;48.14;17.10095;231;2;43;424001;2110000000;-80;12;-85;9",
    );
    let rule = write(
        "one.txt",
        r#"("MCC" = 231 AND "MNC" = 1);("Frequency" = 2120000000)"#,
    );
    let unrelated = write(
        "two.txt",
        r#"("MCC" = 231 AND "MNC" = 3);("Frequency" = 950000000)"#,
    );
    v.frame(cx, |w, cx| {
        assert_eq!(v.desktop.read(cx).page, Page::Welcome);
        for i in 0..3 {
            assert!(w.find(("coverage-mode", i as usize)).visible());
        }
        w.click(("coverage-mode", 1usize), cx);
        assert!(w.try_find("inspect").is_none());
        let (a, b) = if swap {
            (&grid, &primary)
        } else {
            (&primary, &grid)
        };
        v.desktop.update(cx, |app, cx| {
            app.add(List::Rules, vec![rule, unrelated], w, cx);
            app.switch_all_rules(cx);
            app.add(List::Main, vec![a.clone()], w, cx);
            app.set_grid(b.to_string_lossy().into_owned(), w, cx);
        });
    });
    (primary, grid)
}

#[gpui_kit::test]
fn first_run_repairs_file_roles_and_one_network_then_explains_and_saves(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &[]);
    let (main, grid) = fixture_area(&v, cx, true);
    let before = std::fs::read(&main).unwrap();
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(
            app.grid_error
                .as_deref()
                .is_some_and(|s| s.contains("polohy meraní"))
        );
        assert!(w.try_find("inspect").is_none());
        w.click("swap-grid", cx);
    });
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(app.grid_error.is_none());
        let cfg = app.config(cx).unwrap();
        assert_eq!(cfg.file_path, main.to_str().unwrap());
        assert_eq!(cfg.coverage.grid_file_path, grid.to_str().unwrap());
        assert_eq!(cfg.coverage.technology, Technology::Sa);
        assert_eq!(cfg.column_mapping_names["rsrp"], "SS_PBCH-RSRP");
        assert!(w.find("inspect").visible());
    });
    v.check(cx);
    v.frame(cx, |w, cx| {
        let r = &v.desktop.read(cx).checked_now(cx).unwrap().report;
        assert_eq!((r.read, r.unassigned, r.suggestions.len()), (2, 1, 1));
        assert!(r.examples.is_empty());
        assert_eq!(r.suggestions[0].examples[0].row, 2);
        assert!(!r.networks.contains_key(&(231, 1)));
        w.click(("rule-info", 0usize), cx);
    });
    v.frame(cx, |w, cx| {
        let preview = v.desktop.read(cx).rule_preview.as_ref().unwrap();
        let rule = preview.data.as_ref().unwrap().as_ref().unwrap();
        assert!(rule.groups[0][0].physical_frequency());
        assert_eq!(rule.groups[0][0].lo, 2_120_000_000.);
        w.click(("rule-info", 0usize), cx);
        assert!(v.desktop.read(cx).rule_preview.is_none());
    });
    v.frame(cx, |w, cx| {
        w.click(("row-map", 0usize), cx);
    });
    v.frame(cx, |w, cx| {
        assert!(w.find("map-reading").label().unwrap().contains("riadok 2"));
        w.click("map-back", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Review);
        w.click(("apply-rule", 0usize), cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert_eq!(a.filter_paths().len(), 1);
        assert!(a.filter_paths()[0].ends_with("one.txt"));
        assert_eq!(a.checked_now(cx).unwrap().report.unassigned, 0);
        w.click("undo-rule", cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        assert_eq!(
            v.desktop
                .read(cx)
                .checked_now(cx)
                .unwrap()
                .report
                .unassigned,
            1
        );
        w.click(("apply-rule", 0usize), cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        w.click("continue", cx);
        replace(w, cx, "Útlm budovy", "chyba");
        w.click("process", cx);
        let a = v.desktop.read(cx);
        assert!(a.error.is_some() && a.job.is_none());
        assert_eq!(value(&a.coverage.building, cx), "chyba");
        replace(w, cx, "Útlm budovy", "8,0");
        replace(w, cx, "Minimálna sila signálu", "−110");
        w.click(("pair", 1usize), cx);
        let a = v.desktop.read(cx);
        let cfg = a.config(cx).unwrap();
        assert_eq!((cfg.rsrp_threshold, cfg.coverage.building_db), (-110., 8.));
        assert_eq!(cfg.column_mapping_names["rsrp"], "SSS-RSRP");
        assert_eq!(cfg.column_mapping_names["sinr"], "SSS-SINR");
        assert!(a.checked_now(cx).is_none());
    });
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        let r = a.result.as_ref().unwrap();
        assert!(r.saved.is_empty());
        assert!(!Path::new(&r.summary.zones_file).exists());
        let orange = &r.summary.coverage_stats[0];
        assert_eq!((orange.outside, orange.missing, orange.zones), (0, 1, 2));
        assert!(
            w.find(("coverage-row", 0usize))
                .label()
                .unwrap()
                .contains("nevyhoveli 1 · bez meraní 1")
        );
        w.click(("coverage-row", 0usize), cx);
        replace(w, cx, "map-id", "999");
        w.click("map-search", cx);
        assert_eq!(value(&v.desktop.read(cx).zone_search, cx), "999");
        replace(w, cx, "map-id", "42");
        w.click("map-search", cx);
        assert!(value(&v.desktop.read(cx).zone_search, cx).is_empty());
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Zóna ID 42 · Bez meraní")
        );
        replace(w, cx, "map-id", "41");
        w.press("enter", cx);
    });
    v.frame(cx, |w, cx| {
        let caption = w.find("map-reading");
        assert!(
            caption.label().unwrap().contains("Zóna ID 41 · Nevyhovuje"),
            "{:?} · {:?}",
            caption.label(),
            value(&v.desktop.read(cx).zone_search, cx)
        );
        assert!(value(&v.desktop.read(cx).zone_search, cx).is_empty());
        w.click("map-next", cx);
        assert!(
            w.find("map-reading")
                .label()
                .unwrap()
                .contains("Zóna ID 42")
        );
        assert!(value(&v.desktop.read(cx).zone_search, cx).is_empty());
        w.click("map-export", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Output);
    });
    let summary = v.export(cx);
    assert_eq!(std::fs::read(&main).unwrap(), before);
    assert!(Path::new(&summary.zones_file).is_file());
    let rows = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_path(&summary.zones_file)
        .unwrap()
        .deserialize::<HashMap<String, String>>()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(rows[0]["SSS-RSRP"], "-110.76");
    assert_eq!(rows[0]["Outside"], "no");
    assert_eq!(rows[0]["SS_PBCH-RSRP"], "-95.00");
    assert_eq!(rows[1]["SSS-RSRP"], "-175.00");
    assert_eq!(rows[1]["SSS-SINR"], "-20.00");
    for key in ["RSRP", "SINR", "SS_PBCH-RSRP", "SS_PBCH-SINR"] {
        assert_eq!(rows[1][key], "", "{key}");
    }
    v.frame(cx, |w, cx| {
        w.click("reset", cx);
        w.click("reset-reuse", cx);
        let a = v.desktop.read(cx);
        assert_eq!(a.page, Page::Files);
        assert_eq!(a.task, Mode::Area);
        assert!(a.sources.is_empty() && a.result.is_none() && a.checked.is_none());
        assert_eq!(value(&a.coverage.building, cx), "8,0");
        assert!(value(&a.coverage.grid, cx).is_empty());
    });
}

#[gpui_kit::test]
fn skipping_a_network_is_explicit_and_unconfirmed_overwrite_is_safe(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &[]);
    fixture_area(&v, cx, false);
    v.check(cx);
    v.frame(cx, |w, cx| {
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-enter"
            } else {
                "ctrl-enter"
            },
            cx,
        );
        assert_eq!(v.desktop.read(cx).page, Page::Review);
        assert!(!v.desktop.read(cx).checked_now(cx).unwrap().accepted);
        w.click("continue", cx);
    });
    v.calculate(cx);
    let old = v.frame(cx, |w, cx| {
        let done = v.desktop.read(cx).result.as_ref().unwrap();
        assert!(done.warnings && done.saved.is_empty());
        let path = done.summary.zones_file.clone();
        std::fs::write(&path, "old").unwrap();
        w.click("reset", cx);
        w.click("reset-review", cx);
        w.click("paths", cx);
        w.click("export", cx);
        path
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        assert_eq!(v.desktop.read(cx).collisions, std::slice::from_ref(&old));
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "old");
        w.click("keep-existing", cx);
        let out = v.files.path().join("new.csv");
        replace(w, cx, ("output-path", 0usize), out.to_str().unwrap());
        assert!(v.desktop.read(cx).current_result(cx));
    });
    let saved = v.export(cx);
    assert!(saved.zones_file.ends_with("new.csv"));
    assert_eq!(std::fs::read_to_string(old).unwrap(), "old");
}

#[gpui_kit::test]
fn older_calculation_keeps_its_own_outputs_and_protects_new_sources(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &[]);
    fixture_area(&v, cx, false);
    v.settings(cx);
    v.calculate(cx);
    let next = v.files.path().join("another.csv");
    std::fs::write(&next, "Latitude,Longitude\n48.1,17.1").unwrap();
    let original = v.frame(cx, |w, cx| {
        let saved = v
            .desktop
            .read(cx)
            .result
            .as_ref()
            .unwrap()
            .summary
            .zones_file
            .clone();
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        v.desktop
            .update(cx, |app, cx| app.add(List::Main, vec![next.clone()], w, cx));
        saved
    });
    v.frame(cx, |w, cx| {
        w.click(("step", 4usize), cx);
        assert!(!v.desktop.read(cx).current_result(cx));
        w.click("paths", cx);
        let app = v.desktop.read(cx);
        assert_eq!(app.task, Mode::Zones);
        assert_eq!(app.output_task(), Mode::Area);
        assert_eq!(app.export_paths(cx)[0], original);
        replace(w, cx, ("output-path", 0usize), next.to_str().unwrap());
        w.click("export", cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(app.collisions.is_empty() && app.unsaved());
        assert!(app.error.as_ref().unwrap().contains("another.csv"));
        assert_eq!(
            std::fs::read_to_string(&next).unwrap(),
            "Latitude,Longitude\n48.1,17.1"
        );
        w.click("reset-paths", cx);
    });
    assert_eq!(v.export(cx).zones_file, original);
}

#[gpui_kit::test]
fn changed_grid_requires_new_review_before_computing(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &[]);
    let (_, grid) = fixture_area(&v, cx, false);
    v.settings(cx);
    let mut rows = std::fs::read_to_string(&grid).unwrap();
    rows.push('\n');
    std::fs::write(&grid, rows).unwrap();
    v.frame(cx, |w, cx| w.click("process", cx));
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert!(app.checked.is_none() && app.result.is_none());
        assert!(app.error.as_ref().unwrap().contains(grid.to_str().unwrap()));
        assert_eq!(app.page, Page::Settings);
        w.click("process", cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Review);
        assert!(!app.checked_now(cx).unwrap().accepted && app.result.is_none());
        w.click("continue", cx);
    });
    v.calculate(cx);
}

#[gpui_kit::test]
fn remembered_parameters_are_opt_in_and_never_restore_measurement_files(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 1050.), &[]);
    let path = v.files.path().join("profile").join("parametre-v1.json");
    let reload = |a: &mut Desktop, _: &mut Cx| a.preset = preset::Store::load(path.clone());
    fixture_area(&v, cx, false);
    v.settings(cx);
    v.frame(cx, |w, cx| {
        v.desktop.update(cx, reload);
        replace(w, cx, "Útlm budovy", "8,125");
    });
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        assert!(!path.exists());
        w.click("result-details", cx);
        w.click("preset-save", cx);
        let text = std::fs::read_to_string(&path).unwrap();
        for word in [
            "signal.csv",
            "one.txt",
            "grid.csv",
            "paths",
            "code",
            "filter",
            "municipality",
            "column",
        ] {
            assert!(!text.contains(word));
        }
        assert!(text.contains("8.125"));
        assert!(v.desktop.read(cx).unsaved());
        w.click("reset", cx);
        w.click("reset-discard", cx);
        v.desktop.update(cx, reload);
    });
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert_eq!(a.page, Page::Welcome);
        assert_eq!(value(&a.coverage.building, cx), "0");
        assert!(w.find("preset-apply").visible());
        w.click("preset-apply", cx);
        let a = v.desktop.read(cx);
        assert!(a.page == Page::Files && a.task == Mode::Area);
        assert!(a.coverage.manual_tech && a.coverage.technology == Technology::Sa);
        assert_eq!(value(&a.coverage.building, cx), "8,125");
        assert!(a.sources.is_empty() && value(&a.coverage.grid, cx).is_empty());
        assert!(a.current_filters().enabled.is_empty());
        assert!(a.current_filters().files.is_empty() && a.timings.is_empty());
        w.click("reset", cx);
        w.click("reset-discard", cx);
        w.click("preset-clear", cx);
        assert!(!path.exists());
    });
    v.frame(cx, |w, cx| {
        assert!(w.try_find("preset-apply").is_none());
        std::fs::write(&path, "broken preferences").unwrap();
        v.desktop.update(cx, reload);
    });
    v.frame(cx, |w, _| {
        assert!(w.try_find("preset-apply").is_none());
        assert!(w.find(("coverage-mode", 1usize)).visible());
    });
}

#[gpui_kit::test]
fn compact_home_exposes_both_workflows_and_lists_required_inputs_before_import(
    cx: &mut TestAppContext,
) {
    use protocol::Part::*;
    let v = View::open(cx, (990., 640.), &[]);
    v.frame(cx, |w, cx| {
        for id in [
            ("mode", 0usize),
            ("mode", 1),
            ("coverage-mode", 0),
            ("coverage-mode", 1),
            ("coverage-mode", 2),
            ("protocol", 0),
            ("protocol", 1),
        ] {
            let bounds = w.find(id).bounds();
            assert!(
                bounds.top() >= px(0.) && bounds.bottom() <= px(640.) && bounds.right() <= px(990.),
                "{id:?} · {bounds:?}"
            );
        }
        w.click(("protocol", 0usize), cx);
        assert!(
            w.try_find(("technology", Technology::Gsm as usize))
                .is_none()
        );
        assert_eq!(
            v.desktop.read(cx).report_parts(),
            [Main, Gsm, Grid, Template]
        );
        assert!(w.try_find(("part-pick", Lte as usize)).is_none());
        assert!(w.try_find("inspect").is_none());
        for tech in [Technology::Sa, Technology::Nsa] {
            w.click(("technology", tech as usize), cx);
            assert_eq!(
                v.desktop.read(cx).report_parts(),
                [Main, Lte, Gsm, Grid, Template]
            );
            for part in [Main, Lte, Gsm, Grid, Template] {
                let b = w.find(("part-pick", part as usize)).bounds();
                assert!(
                    b.right() <= px(990.) && b.bottom() <= px(589.),
                    "{part:?} · {b:?}"
                );
            }
            assert!(w.find("Protokol DB").visible());
        }
        w.click("Protokol DB", cx);
        w.click("back", cx);
        w.click(("protocol", 1usize), cx);
        assert_eq!(v.desktop.read(cx).report_parts(), [Main, Template]);
        assert!(w.try_find("Protokol DB").is_none());
        assert!(w.try_find("Meraná obec").is_none());
        w.click(("technology", Technology::Sa as usize), cx);
        assert_eq!(v.desktop.read(cx).report_parts(), [Main, Template]);
        w.click(("technology", Technology::Nsa as usize), cx);
        assert_eq!(v.desktop.read(cx).report_parts(), [Main, Lte, Template]);
        w.click("back", cx);
        w.click(("protocol", 0usize), cx);
        let app = v.desktop.read(cx);
        assert_eq!(app.coverage.technology, Technology::Nsa);
        assert!(app.coverage.db);
        w.click("back", cx);
        w.click(("coverage-mode", 1usize), cx);
        assert!(w.try_find(("part-pick", Template as usize)).is_none());
        assert!(w.try_find("Meraná obec").is_none());
        assert!(
            w.find(("coverage-file", coverage::File::Grid as usize))
                .visible()
        );
    });
}

#[gpui_kit::test]
fn wrong_template_returns_to_correct_row_and_retains_the_other_files(cx: &mut TestAppContext) {
    use protocol::Part;
    let v = View::open(cx, (1240., 1050.), &["meranie_lte.csv"]);
    let template = station_template(v.files.path());
    let wrong = v.files.path().join("obec.xlsx");
    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0)
        .unwrap()
        .cell_mut("A1")
        .set_value("Meraná obec");
    umya_spreadsheet::writer::xlsx::write(&book, &wrong).unwrap();
    let main = v.files.path().join("meranie_lte.csv");
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("protocol", 1usize), cx);
        v.desktop.update(cx, |a, cx| {
            a.add_part(Part::Template, std::slice::from_ref(&main), w, cx);
            assert!(a.error.as_ref().unwrap().contains("XLSX"));
            a.add_part(Part::Template, &[wrong], w, cx);
            a.add_part(Part::Main, &[main], w, cx);
        });
    });
    v.frame(cx, |w, cx| {
        replace(w, cx, "Polomer stanovišťa", "600");
        w.click("inspect", cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert_eq!(a.page, Page::Files);
        assert_eq!(a.error_part, Some(Part::Template));
        assert!(a.error.as_ref().unwrap().contains("šablónu obce"));
        assert!(a.result.is_none());
        assert!(w.try_find("copy-error").is_some());
        assert_eq!(a.sources.len(), 1);
        w.click(("technology", Technology::Sa as usize), cx);
        let a = v.desktop.read(cx);
        assert!(a.error.is_none() && a.error_part.is_none());
        assert!(
            w.try_find(("remove-part", Part::Template as usize))
                .is_none()
        );
        w.click(("technology", Technology::Lte as usize), cx);
        assert_eq!(
            v.desktop.read(cx).file_hint(cx),
            Some("Pridajte šablónu protokolu v XLSX.")
        );
        v.desktop
            .update(cx, |a, cx| a.add_part(Part::Template, &[template], w, cx));
        assert!(v.desktop.read(cx).error.is_none());
    });
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        assert!(w.find("results-map").visible());
        w.click("paths", cx);
        let input = v.files.path().join("stations.xlsx");
        replace(w, cx, "Výsledný zošit XLSX", input.to_str().unwrap());
        w.click("export", cx);
    });
    v.settle(cx);
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert_eq!(a.page, Page::Output);
        assert!(a.unsaved() && a.error.is_some() && a.collisions.is_empty());
        w.click("reset-paths", cx);
        let paths = v.desktop.read(cx).export_paths(cx);
        assert_eq!(paths.len(), 1);
        assert!(paths[0].ends_with("_protokol_stanovistia_lte.xlsx"));
    });
    let summary = v.export(cx);
    assert!(Path::new(&summary.workbook_file).exists());
    let orig = umya_spreadsheet::reader::xlsx::read(v.files.path().join("stations.xlsx")).unwrap();
    assert!(orig.sheet(0).unwrap().cell("E3").is_none());
}

#[gpui_kit::test]
fn parked_csv_and_protocol_drafts_survive_switching_closing_and_independent_save(
    cx: &mut TestAppContext,
) {
    use protocol::Part;
    let v = View::open(cx, (1300., 1300.), &["meranie_lte.csv"]);
    let template = station_template(v.files.path());
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("protocol", 1usize), cx);
        let a = v.desktop.read(cx);
        assert!(a.sources.is_empty() && a.checked.is_none() && a.result.is_none());
        assert!(a.any_unsaved());
        w.click("reuse-sources", cx);
        v.desktop.update(cx, |a, cx| {
            a.add_part(Part::Template, std::slice::from_ref(&template), w, cx)
        });
    });
    v.frame(cx, |w, cx| replace(w, cx, "Polomer stanovišťa", "600"));
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        v.desktop.update(cx, |a, cx| a.ask_reset(true, cx));
        w.render_frame(cx);
        assert!(w.find(("resume", Flow::StationReport as usize)).visible());
        w.click(("resume", Flow::Measurements as usize), cx);
    });
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert!(a.current_result(cx) && a.unsaved() && a.any_unsaved());
        assert_eq!(a.flow, Flow::Measurements);
        assert_eq!(a.export_paths(cx).len(), 2);
        assert!(
            a.protected_inputs(cx)
                .contains(&template.to_string_lossy().to_string())
        );
        assert!(w.find("results-map").visible());
        w.click("paths", cx);
    });
    let zone = v.export(cx);
    assert!(!zone.zones_file.is_empty() && zone.workbook_file.is_empty());
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert!(!a.unsaved() && a.any_unsaved());
        w.click(("step", 0usize), cx);
        assert!(
            w.try_find(("resume", Flow::Measurements as usize))
                .is_none()
        );
        w.click(("resume", Flow::StationReport as usize), cx);
    });
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert_eq!(a.flow, Flow::StationReport);
        assert_eq!(a.export_paths(cx).len(), 1);
        assert!(a.current_result(cx) && a.unsaved());
        assert!(w.find("results-map").visible());
        w.click("paths", cx);
    });
    let xlsx = v.export(cx);
    assert!(xlsx.zones_file.is_empty() && !xlsx.workbook_file.is_empty());
    assert!(Path::new(&zone.zones_file).is_file());
    v.frame(cx, |_, cx| assert!(!v.desktop.read(cx).any_unsaved()));
}

#[gpui_kit::test]
fn report_profile_restores_only_the_form_and_loads_legacy_profiles_as_measurements(
    cx: &mut TestAppContext,
) {
    use protocol::Part;
    let v = View::open(cx, (1240., 1050.), &[]);
    let path = v.files.path().join("parametre-v1.json");
    let mut profile = serde_json::json!({
        "flow": "area_report", "db": true, "task": "area", "technology": "5g_sa",
        "zone": 0, "size_m": 100.0, "radius_m": 1.5, "power": -104.0, "quality": -4.0,
        "antenna": 1.0, "building": 8.0, "bandwidth": [0.0,0.0]
    });
    let load = |profile: &serde_json::Value, cx: &mut TestAppContext| {
        std::fs::write(&path, profile.to_string()).unwrap();
        v.frame(cx, |_, cx| {
            v.desktop
                .update(cx, |a, _| a.preset = preset::Store::load(path.clone()));
        });
        v.frame(cx, |w, cx| w.click("preset-apply", cx));
    };
    load(&profile, cx);
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert_eq!(a.flow, Flow::AreaReport);
        assert_eq!(a.task, Mode::Area);
        assert_eq!(a.coverage.technology, Technology::Sa);
        assert!(a.coverage.db && a.sources.is_empty());
        assert_eq!(value(&a.coverage.building, cx), "8");
        assert!(a.coverage.protected(cx).is_empty());
        assert!(w.find(("part-pick", Part::Template as usize)).visible());
        w.click("back", cx);
    });
    for key in ["flow", "db"] {
        profile.as_object_mut().unwrap().remove(key);
    }
    load(&profile, cx);
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert_eq!(a.flow, Flow::Measurements);
        assert_eq!(a.task, Mode::Area);
        assert!(!a.coverage.db);
        assert!(w.try_find(("part-pick", Part::Template as usize)).is_none());
    });
}

#[gpui_kit::test]
fn changing_protocol_technology_detects_wrong_files_and_keeps_other_inputs(
    cx: &mut TestAppContext,
) {
    use protocol::Part;
    let v = View::open(cx, (1240., 1050.), &[]);
    let input = |name: &str, data: &str| {
        let path = v.files.path().join(name);
        std::fs::write(&path, data).unwrap();
        path
    };
    let nr = input("nr.csv", include_str!("../../examples/meranie_5g.csv"));
    let lte = input("lte.csv", include_str!("../../examples/meranie_lte.csv"));
    let gsm = input(
        "gsm.csv",
        "Latitude;Longitude;Frequency;TotalPower;SCHPower\n48.14;17.10;950000000;-90;-93",
    );
    let mixed = input(
        "mixed.csv",
        "Latitude;Longitude;MCC;MNC;PCI;EARFCN;Frequency;RSRP;SINR;SSRef;SSS-RSRP;SSS-SINR\n48.14;17.10;231;1;12;6300;806000000;-102;10;783000000;-90;8",
    );
    v.frame(cx, |w, cx| {
        w.click(("protocol", 0usize), cx);
        v.desktop
            .update(cx, |a, cx| a.add_part(Part::Main, &[nr], w, cx));
    });
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert_eq!(a.coverage.technology, Technology::Lte);
        assert_eq!(a.file_hint(cx), Some("Opravte označené hlavné meranie."));
        w.click(("technology", Technology::Nsa as usize), cx);
        assert_eq!(
            v.desktop.read(cx).file_hint(cx),
            Some("Pridajte doplnkové meranie LTE v CSV alebo SQC.")
        );
        v.desktop.update(cx, |a, cx| {
            a.add_part(Part::Lte, std::slice::from_ref(&lte), w, cx);
            a.add_part(Part::Gsm, std::slice::from_ref(&lte), w, cx);
            assert_eq!(a.file_hint(cx), Some("Opravte výber merania GSM."));
            a.remove(List::Gsm, true, w, cx);
            a.add_part(Part::Gsm, &[gsm], w, cx);
            a.remove(List::Main, true, w, cx);
            assert!(a.sources.is_empty());
            assert_eq!(a.coverage.lte.len(), 1);
            assert_eq!(a.coverage.gsm.len(), 1);
            a.add_part(Part::Main, &[mixed], w, cx);
        });
    });
    v.frame(cx, |w, cx| {
        w.click(("technology", Technology::Lte as usize), cx);
        let a = v.desktop.read(cx);
        assert_eq!(a.file_hint(cx), Some("Pridajte mriežku územia v CSV."));
        assert_eq!(a.columns[3].names(cx)["rsrp"], "RSRP");
        assert!(w.try_find(("part-pick", Part::Lte as usize)).is_none());
        w.click(("technology", Technology::Nsa as usize), cx);
        let a = v.desktop.read(cx);
        assert_eq!(a.file_hint(cx), Some("Pridajte mriežku územia v CSV."));
        assert_eq!(a.columns[3].names(cx)["rsrp"], "SSS-RSRP");
        assert_eq!(a.coverage.lte, [lte.to_string_lossy()]);
    });
}

impl View {
    fn click_fix(&self, name: &str, index: usize, w: &mut Window, cx: &mut App) {
        let path = self.files.path().join(name);
        let fix = engine::read_observations(
            &engine::MapInput {
                path: path.to_str().unwrap().into(),
                ..Default::default()
            },
            &Default::default(),
        )
        .unwrap()
        .points[index];
        let at = self.desktop.read(cx).screen_at((fix.east, fix.north));
        let surface = w.find("map-surface").bounds();
        assert!(surface.contains(&at));
        w.click_at("map-surface", at - surface.origin, cx);
    }
}

#[gpui_kit::test]
fn time_picker_excludes_the_exact_fixes_in_reverse_order_and_preserves_a_cancelled_edit(
    cx: &mut TestAppContext,
) {
    let name = "meranie_5g.csv";
    let v = View::open(cx, (990., 640.), &[name]);
    let file = v.files.path().join(name);
    let csv = std::fs::read_to_string(&file)
        .unwrap()
        .replace("14:00:01;", "14:00:01.123;")
        .replace("14:00:12;", "14:00:12.040;")
        .replace("14:00:36;", "14:00:12.041;");
    std::fs::write(&file, &csv).unwrap();
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        w.click(("geometry", 1usize), cx);
        w.click("time", cx);
        w.click("time-map", cx);
    });
    v.frame(cx, |w, cx| {
        assert_eq!(w.find("cut-apply").disabled(), Some(true));
        assert!(w.try_find("map-results").is_none());
        v.click_fix(name, 2, w, cx);
        assert_eq!(w.find("cut-apply").disabled(), Some(true));
        v.click_fix(name, 1, w, cx);
        assert!(w.find("cut-apply").visible());
        assert_eq!(w.find("cut-count").label(), Some("2 z 4"));
        w.click("map-names", cx);
        assert_eq!(w.find("cut-count").label(), Some("2 z 4"));
        w.click("cut-apply", cx);
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Time);
        let windows = app.config(cx).unwrap().time_windows;
        assert_eq!(
            windows,
            [TimeWindow {
                start: "10.09.2026 14:00:01.123".into(),
                end: "10.09.2026 14:00:12.040".into()
            }]
        );
        w.click(("time-edit-map", 0usize), cx);
    });
    v.frame(cx, |w, cx| {
        v.click_fix(name, 3, w, cx);
        w.click("map-back", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Time);
        assert_eq!(w.find(("time-input", 0usize)).value(), Some("14:00:01.123"));
        assert_eq!(w.find(("time-input", 1usize)).value(), Some("14:00:12.040"));
    });
    let summary = v.finished(cx);
    assert_eq!(summary.excluded_measurements, 2);
    assert_eq!(std::fs::read_to_string(file).unwrap(), csv);
}

#[gpui_kit::test]
fn time_picker_from_results_restores_view_and_recalculates_whole_segments(cx: &mut TestAppContext) {
    let name = "meranie_5g.csv";
    let v = View::open(cx, (1240., 828.), &[name]);
    v.settings(cx);
    v.calculate(cx);
    let pos = v.frame(cx, |w, cx| {
        w.click("results-map", cx);
        w.click("map-next", cx);
        w.click("map-zoom-in", cx);
        let pos = v.desktop.read(cx).map_position(1);
        w.click("map-time", cx);
        pos
    });
    v.frame(cx, |w, cx| {
        w.click("map-fit", cx);
        v.click_fix(name, 2, w, cx);
        w.click("map-back", cx);
        assert!(w.find("map-results").visible());
        assert_eq!(v.desktop.read(cx).map_position(1), pos);
        assert!(v.desktop.read(cx).current_result(cx));
        w.click("map-time", cx);
        w.click("map-fit", cx);
        v.click_fix(name, 2, w, cx);
        v.click_fix(name, 2, w, cx);
        w.click("cut-apply", cx);
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Time);
        assert!(!app.current_result(cx));
        assert_eq!(app.result.as_ref().unwrap().summary.excluded_zones, 0);
    });
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |_, cx| {
        let app = v.desktop.read(cx);
        let s = &app.result.as_ref().unwrap().summary;
        assert_eq!((s.excluded_zones, s.excluded_measurements), (1, 1));
    });
}

#[gpui_kit::test]
fn time_picker_handles_repeated_visits_missing_times_and_changed_csv(cx: &mut TestAppContext) {
    let v = View::open(cx, (990., 640.), &[]);
    let name = "visits.csv";
    let file = v.files.path().join(name);
    let csv = "Lat;Lon;UTC\n48.14;17.100;2026-09-10T12:00:02.321Z\n48.14;17.100;2026-09-10T12:00:01.000Z\n48.14;17.102;\n48.14;17.104;2026-09-10T12:00:04.007Z\n";
    std::fs::write(&file, csv).unwrap();
    v.frame(cx, |w, cx| {
        w.click(("coverage-mode", 0usize), cx);
        v.desktop
            .update(cx, |a, cx| a.add(List::Main, vec![file.clone()], w, cx));
    });
    v.frame(cx, |w, cx| {
        w.click("raw-map", cx);
        w.click("map-time", cx);
    });
    v.frame(cx, |w, cx| {
        v.click_fix(name, 2, w, cx);
        v.click_fix(name, 0, w, cx);
        assert_eq!(w.find("cut-apply").disabled(), Some(true));
        w.click(("cut-next", 0usize), cx);
        v.click_fix(name, 3, w, cx);
        w.click("cut-reset", cx);
        assert_eq!(w.find("cut-apply").disabled(), Some(true));
        v.click_fix(name, 0, w, cx);
        v.click_fix(name, 3, w, cx);
        std::fs::write(&file, format!("{csv}\n")).unwrap();
        w.click("cut-apply", cx);
        assert!(v.desktop.read(cx).timings.is_empty());
        assert_eq!(w.find("cut-apply").disabled(), Some(true));
        w.click("cut-refresh", cx);
    });
    v.frame(cx, |w, cx| {
        v.click_fix(name, 0, w, cx);
        w.click(("cut-next", 0usize), cx);
        v.click_fix(name, 3, w, cx);
        w.click("cut-apply", cx);
        let app = v.desktop.read(cx);
        assert_eq!(
            app.timings[0].applied(cx).unwrap(),
            &TimeWindow {
                start: "10.09.2026 14:00:02.321".to_owned(),
                end: "10.09.2026 14:00:04.007".to_owned()
            }
        );
        w.click(("time-edit-map", 0usize), cx);
    });
    v.frame(cx, |w, cx| {
        v.click_fix(name, 0, w, cx);
        v.click_fix(name, 0, w, cx);
        assert_eq!(w.find("cut-count").label(), Some("2 z 4"));
        w.click("cut-apply", cx);
        let app = v.desktop.read(cx);
        assert_eq!(app.timings.len(), 1);
        let t = app.timings[0].applied(cx).unwrap();
        assert_eq!(t.start, "10.09.2026 14:00:01.000");
        assert_eq!(t.end, "10.09.2026 14:00:02.321");
    });
}

#[gpui_kit::test]
fn time_picker_counts_coincident_networks_and_applies_to_both_frequency_inputs(
    cx: &mut TestAppContext,
) {
    let v = View::open(cx, (1240., 828.), &["meranie_lte.csv", "meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("mode", 1usize), cx);
        w.click(("radio", 0usize), cx);
        w.click(("radio", 3usize), cx);
        w.click(("geometry", 1usize), cx);
        w.click("time", cx);
        w.click("time-map", cx);
    });
    v.frame(cx, |w, cx| {
        v.click_fix("meranie_lte.csv", 1, w, cx);
        v.click_fix("meranie_5g.csv", 2, w, cx);
        assert_eq!(w.find("cut-count").label(), Some("4 z 8"));
        w.click(("cut-edit", 0usize), cx);
        v.click_fix("meranie_lte.csv", 2, w, cx);
        assert_eq!(w.find("cut-count").label(), Some("2 z 8"));
        w.click("cut-apply", cx);
        assert_eq!(v.desktop.read(cx).config(cx).unwrap().time_windows.len(), 1);
    });
    let summary = v.finished(cx);
    assert_eq!(summary.frequency_stats.len(), 2);
    assert_eq!(summary.excluded_measurements, 2);
}

#[gpui_kit::test]
fn freemap_is_ready_on_first_open_and_preserves_a_time_selection(cx: &mut TestAppContext) {
    let name = "meranie_5g.csv";
    let v = View::open(cx, (990., 640.), &[name]);
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        w.click("time", cx);
        w.click("time-map", cx);
    });
    v.frame(cx, |w, cx| {
        assert!(w.find("map-freemap-credit").visible());
        assert!(w.find("map-credit").visible());
        for id in [
            "map-freemap",
            "map-offline",
            "map-base",
            "freemap-enable",
            "freemap-retry",
        ] {
            assert!(w.try_find(id).is_none());
        }
        v.click_fix(name, 1, w, cx);
        w.click("map-names", cx);
        w.click("map-tunnels", cx);
        v.click_fix(name, 2, w, cx);
        assert_eq!(w.find("cut-count").label(), Some("2 z 4"));
        w.click("map-zoom-in", cx);
        w.click("map-tunnels", cx);
        w.click("map-names", cx);
        assert!(w.find("map-freemap-credit").visible());
        assert_eq!(w.find("cut-count").label(), Some("2 z 4"));
        w.click("cut-apply", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Time);
        assert_eq!(v.desktop.read(cx).config(cx).unwrap().time_windows.len(), 1);
    });
}

#[gpui_kit::test]
fn tunnel_suggestion_keeps_opposite_passes_paired_and_requires_confirmation(
    cx: &mut TestAppContext,
) {
    // Synthetic out-and-back drive. Both ends are public portal coordinates.
    let name = "meranie_5g.csv";
    let v = View::open(cx, (990., 640.), &[name]);
    let csv = "Date;Time;Latitude;Longitude;MCC;MNC;PCI;NR-ARFCN;SSRef;SSS-RSRP;SSS-SINR
10.9.2026;14:00:00;49.0102702;20.8429934;231;1;51;424000;2120000000;-92;7
10.9.2026;14:04:36;48.9963320;20.9058052;231;1;54;424000;2120000000;-85;12
10.9.2026;14:32:10;48.9963320;20.9058052;231;1;55;424000;2120000000;-88;10
10.9.2026;14:36:20;49.0102702;20.8429934;231;1;53;424000;2120000000;-98;3\n";
    std::fs::write(v.files.path().join(name), csv).unwrap();
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        w.click("time", cx);
        w.click("time-map", cx);
    });
    v.frame(cx, |w, cx| {
        let tunnel = |w: &mut Window, cx: &mut App| {
            let at = v.desktop.read(cx).screen_at((-289769.90, -1206255.25));
            let bounds = w.find("map-surface").bounds();
            assert!(bounds.contains(&at));
            w.click_at("map-surface", at - bounds.origin, cx);
        };
        w.click("map-tunnels", cx);
        tunnel(w, cx);
        assert!(w.try_find("cut-tunnel").is_none());
        assert_eq!(w.find("cut-apply").disabled(), Some(true));
        w.click("map-tunnels", cx);
        tunnel(w, cx);
        assert_eq!(w.find("cut-tunnel").label(), Some("Tunel Branisko"));
        assert_eq!(w.find("cut-count").label(), Some("2 z 4"));
        w.click("cut-reset", cx);
        let label = v.desktop.read(cx).tunnel_label("Tunel Branisko").unwrap();
        let surface = w.find("map-surface").bounds();
        w.click_at("map-surface", label - surface.origin, cx);
        assert_eq!(w.find("cut-tunnel").label(), Some("Tunel Branisko"));
        assert!(
            v.desktop
                .read(cx)
                .config(cx)
                .unwrap()
                .time_windows
                .is_empty()
        );
        w.click(("cut-next", 0usize), cx);
        assert_eq!(w.find("cut-count").label(), Some("2 z 4"));
        w.click("cut-apply", cx);
        let app = v.desktop.read(cx);
        assert_eq!(app.page, Page::Time);
        assert_eq!(
            app.config(cx).unwrap().time_windows,
            [TimeWindow {
                start: "10.09.2026 14:32:10.000".into(),
                end: "10.09.2026 14:36:20.000".into()
            }]
        );
    });
}

#[gpui_kit::test]
fn freemap_preserves_results_and_zones_across_views(cx: &mut TestAppContext) {
    let v = View::open(cx, (1240., 828.), &["meranie_5g.csv"]);
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("mode", 0usize), cx);
        w.click(("geometry", 1usize), cx);
    });
    v.settings(cx);
    v.calculate(cx);
    v.frame(cx, |w, cx| {
        w.click("results-map", cx);
        assert!(w.find("map-freemap-credit").visible());
        let position = v.desktop.read(cx).map_position(0);
        w.click("map-names", cx);
        assert_eq!(v.desktop.read(cx).map_position(0), position);
        w.click("map-both", cx);
    });
    v.frame(cx, |w, cx| {
        assert_eq!(w.find("map-shapes").label(), Some("Hranice zón"));
        // Combined view draws the computed outlines. A separate preview
        // of the unprocessed square grid is available on the raw layer.
        w.click("map-raw", cx);
    });
    v.frame(cx, |w, cx| {
        w.click("map-reference", cx);
        assert!(
            w.find("map-reference-info")
                .label()
                .unwrap()
                .contains("100 m")
        );
        assert!(v.desktop.read(cx).current_result(cx));
        w.click("map-country", cx);
        w.click("map-back", cx);
        assert_eq!(v.desktop.read(cx).page, Page::Results);
        w.click("results-map", cx);
        assert!(w.find("map-names").visible());
        assert!(w.find("map-freemap-credit").visible());
    });
}

#[path = "../../tests/common/romes.rs"]
mod romes;

fn sqc_view(cx: &mut TestAppContext, task: Mode) -> View {
    let v = View::open(cx, (1290., 1050.), &[]);
    let path = v.files.path().join("Skúška.SQC");
    std::fs::write(&path, romes::recording()).unwrap();
    v.frame(cx, |w, cx| {
        v.desktop.update(cx, |app, cx| {
            app.choose(task, w, cx);
            app.add(List::Main, vec![path], w, cx);
        });
    });
    v.frame(cx, |_, cx| {
        let app = v.desktop.read(cx);
        assert!(app.sources[0].error.is_none(), "{:?}", app.sources[0].error);
        assert_eq!(app.sources[0].sqc.len(), 2);
    });
    v
}

#[gpui_kit::test]
fn sqc_zones_can_switch_stream_synchronize_and_export_in_place(cx: &mut TestAppContext) {
    let v = sqc_view(cx, Mode::Zones);
    v.frame(cx, |w, cx| {
        let config = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(config.sqc_technology, SqcStream::Lte);
        assert_eq!(config.column_mapping_names["frequency"], "EARFCN");
        w.click(("sqc-zone", 1usize), cx);
        let config = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(config.sqc_technology, SqcStream::Nr);
        assert_eq!(config.column_mapping_names["frequency"], "NR-ARFCN");
        w.click(("sqc-zone", 0usize), cx);
        w.click("Synchronizovať 5G NR s NSA LTE", cx);
        let config = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(config.sqc_technology, SqcStream::Nr);
        assert_eq!(config.mobile_nsa_lte_file_paths, config.input_file_paths);
    });
    let summary = v.finished(cx);
    assert!(summary.exported_rows > 0);
    assert_eq!(
        std::fs::read(v.files.path().join("Skúška.SQC")).unwrap(),
        romes::recording()
    );
}

#[gpui_kit::test]
fn sqc_frequency_selects_both_sources_and_shows_all_fixes_on_map(cx: &mut TestAppContext) {
    let v = sqc_view(cx, Mode::Frequencies);
    v.frame(cx, |w, cx| {
        let config = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(config.frequency_inputs.len(), 2);
        for (i, label) in ["LTE · Skúška.SQC", "5G NR · Skúška.SQC"]
            .iter()
            .enumerate()
        {
            assert_eq!(
                measurement_name(
                    &config.frequency_inputs[i].file_path,
                    Some(config.main_technology(i))
                ),
                *label
            );
        }
        w.click(("sqc-frequency", 2usize), cx);
        let config = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(config.frequency_inputs.len(), 1);
        assert_eq!(config.frequency_inputs[0].frequency_column, "SSRef");
        w.click(("sqc-frequency", 0usize), cx);
        w.click("raw-map", cx);
    });
    v.frame(cx, |w, _| {
        assert_eq!(w.find("map-surface").label(), Some("Mapa meraní · 4 body"));
        assert!(w.find("map-file").visible());
        assert_eq!(w.find("map-file").label(), Some("Všetky merania (2)"));
    });
}

#[gpui_kit::test]
fn sqc_review_explains_why_strong_nr_alone_does_not_pass_nsa(cx: &mut TestAppContext) {
    let v = View::open(cx, (1290., 1050.), &[]);
    let path = v.files.path().join("Bez potvrdenia.sqc");
    let frames = romes::stream_with_lte_flag(255);
    std::fs::write(&path, romes::archive(&[("test.RSCMD", &frames)])).unwrap();
    v.frame(cx, |w, cx| {
        v.desktop.update(cx, |app, cx| {
            app.choose(Mode::Coverage, w, cx);
            app.add(List::Main, vec![path], w, cx);
        });
    });
    v.frame(cx, |w, cx| {
        w.click(("technology", Technology::Nsa as usize), cx)
    });
    v.check(cx);
    v.frame(cx, |w, cx| {
        let app = v.desktop.read(cx);
        let r = &app.checked_now(cx).unwrap().report;
        assert!(app.embedded_lte());
        assert!(r.blocked.is_none() && r.needs_confirmation());
        assert_eq!(r.read, 2);
        assert!(r.issues.is_empty());
        assert_eq!(r.diagnostics.invalid, 2);
        assert!(
            r.diagnostics
                .warnings
                .iter()
                .any(|w| w.contains("231/1") && w.contains("LTE"))
        );
        w.click("continue", cx);
    });
    v.calculate(cx);
    v.frame(cx, |_, cx| {
        let a = v.desktop.read(cx);
        let done = a.result.as_ref().unwrap();
        let d = done.summary.diagnostics.as_ref().unwrap();
        assert!(done.warnings && d.missing_anchor > 0);
    });
}

#[gpui_kit::test]
fn sqc_quality_warning_waits_for_the_column_preview(cx: &mut TestAppContext) {
    let v = sqc_view(cx, Mode::Coverage);
    v.frame(cx, |w, cx| {
        assert!(w.try_find("missing-sinr").is_none());
        v.desktop.update(cx, |app, cx| {
            app.loading = true;
            app.columns[3] = Columns::default();
            cx.notify();
        });
    });
    v.frame(cx, |w, cx| {
        assert!(w.try_find("missing-sinr").is_none());
        v.desktop.update(cx, |app, cx| {
            app.loading = false;
            cx.notify();
        });
    });
    v.frame(cx, |w, _| assert!(w.find("missing-sinr").visible()));
}

#[gpui_kit::test]
fn sqc_map_selects_the_actual_millisecond_bounds_without_csv(cx: &mut TestAppContext) {
    let v = sqc_view(cx, Mode::Coverage);
    v.frame(cx, |w, cx| {
        w.click("time", cx);
        w.click("time-map", cx);
    });
    v.frame(cx, |w, cx| {
        v.click_fix("Skúška.SQC", 0, w, cx);
        v.click_fix("Skúška.SQC", 1, w, cx);
        assert_eq!(w.find("cut-count").label(), Some("2 z 2"));
        w.click("cut-apply", cx);
        let config = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(
            config.time_windows,
            [TimeWindow {
                start: "16.02.2026 08:00:01.010".into(),
                end: "16.02.2026 08:00:01.060".into()
            }]
        );
    });
}

#[gpui_kit::test]
fn sqc_coverage_uses_both_streams_only_for_nsa_and_gsm_needs_csv(cx: &mut TestAppContext) {
    let v = sqc_view(cx, Mode::Points);
    v.frame(cx, |w, cx| {
        w.click(("technology", Technology::Sa as usize), cx);
        let cfg = v.desktop.read(cx).config(cx).unwrap();
        assert!(cfg.coverage.lte.input_file_paths.is_empty());
        assert_eq!(cfg.column_mapping_names["frequency"], "SSRef");
        w.click(("technology", Technology::Gsm as usize), cx);
        assert!(
            v.desktop.read(cx).sources[0]
                .error
                .as_ref()
                .unwrap()
                .contains("GSM")
        );
        w.click(("technology", Technology::Lte as usize), cx);
        assert!(v.desktop.read(cx).sources[0].error.is_none());
        assert_eq!(
            v.desktop.read(cx).config(cx).unwrap().column_mapping_names["frequency"],
            "Frequency"
        );
        w.click(("technology", Technology::Nsa as usize), cx);
        let cfg = v.desktop.read(cx).config(cx).unwrap();
        assert_eq!(cfg.coverage.lte.input_file_paths, cfg.input_file_paths);
        assert_eq!(cfg.column_mapping_names["frequency"], "SSRef");
    });
    let result = v.finished(cx);
    assert_eq!(result.exported_zones, 1);
}

#[gpui_kit::test]
fn sqc_station_protocol_uses_lte_from_the_same_file(cx: &mut TestAppContext) {
    use protocol::Part;
    let v = View::open(cx, (1320., 1480.), &[]);
    let template = station_template(v.files.path());
    let main = v.files.path().join("stanovisko.sqc");
    std::fs::write(&main, romes::recording()).unwrap();
    v.frame(cx, |w, cx| {
        w.click(("step", 0usize), cx);
        w.click(("protocol", 1usize), cx);
        w.click(("technology", Technology::Nsa as usize), cx);
        v.desktop.update(cx, |app, cx| {
            app.add_part(Part::Main, std::slice::from_ref(&main), w, cx);
            app.add_part(Part::Template, &[template], w, cx);
        });
    });
    v.frame(cx, |w, cx| {
        replace(w, cx, "Polomer stanovišťa", "100");
        let app = v.desktop.read(cx);
        assert!(app.embedded_lte());
        let job = app.config(cx).unwrap();
        assert_eq!(job.input_file_paths.len(), 1);
        assert_eq!(job.coverage.lte.input_file_paths, job.input_file_paths);
    });
    let s = v.finished(cx);
    assert_eq!(s.exported_zones, 1);
    assert!(matches!(
        s.workbook_rows.as_slice(),
        [engine::WorkbookRow::Station {
            station: 1,
            nr: Some(true),
            ..
        }]
    ));
    exports::check_workbook_pdf(&v, cx, &s.workbook_file, 1);
    let output = umya_spreadsheet::reader::xlsx::read(s.workbook_file).unwrap();
    assert_eq!(output.sheet(0).unwrap().cell("H3").unwrap().value(), "yes");
    assert_eq!(std::fs::read(main).unwrap(), romes::recording());
}

#[gpui_kit::test]
fn sqc_single_nr_scanner_requests_an_anchor_for_nsa_only(cx: &mut TestAppContext) {
    let v = View::open(cx, (1290., 1050.), &[]);
    let nr = v.files.path().join("nr.sqc");
    let lte = v.files.path().join("lte.sqc");
    std::fs::write(&nr, romes::single_scanner(true)).unwrap();
    std::fs::write(&lte, romes::single_scanner(false)).unwrap();
    v.frame(cx, |w, cx| {
        v.desktop.update(cx, |a, cx| {
            a.choose(Mode::Coverage, w, cx);
            a.add(List::Main, vec![nr], w, cx);
        });
    });
    v.frame(cx, |w, cx| {
        let a = v.desktop.read(cx);
        assert_eq!(a.coverage.technology, Technology::Sa);
        assert_eq!(a.file_hint(cx), None);
        w.click(("technology", Technology::Nsa as usize), cx);
        assert!(
            v.desktop
                .read(cx)
                .file_hint(cx)
                .unwrap()
                .contains("chýba LTE")
        );
        v.desktop
            .update(cx, |a, cx| a.add(List::Lte, vec![lte.clone()], w, cx));
        let a = v.desktop.read(cx);
        assert_eq!(a.file_hint(cx), None);
        assert_eq!(
            a.config(cx).unwrap().coverage.lte.input_file_paths,
            vec![lte.to_str().unwrap()]
        );
    });
    assert_eq!(v.finished(cx).exported_zones, 1);
    v.frame(cx, |w, cx| {
        v.desktop.update(cx, |a, cx| a.choose(Mode::Zones, w, cx));
        let a = v.desktop.read(cx);
        assert_eq!(a.zone_stream(), SqcStream::Nr);
        assert_eq!(a.file_hint(cx), None);
        assert_eq!(
            a.config(cx).unwrap().column_mapping_names["frequency"],
            "NR-ARFCN"
        );
    });
}
mod exports;

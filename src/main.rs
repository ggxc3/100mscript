#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod desktop;

use gpui_kit::{App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};

fn main() {
    let mut compact = false;
    let mut inputs = vec![];
    for arg in std::env::args_os().skip(1) {
        if arg == "--compact" {
            compact = true;
        } else {
            inputs.push(std::path::PathBuf::from(arg));
        }
    }
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            desktop::setup(cx);
            let mut minimum = size(px(990.), px(640.));
            let mut initial = if compact {
                minimum
            } else {
                size(px(1240.), px(828.))
            };
            if let Some(display) = cx.primary_display() {
                let area = display.visible_bounds().size;
                initial.width = initial.width.min(area.width);
                initial.height = initial.height.min(area.height - px(36.));
                minimum.width = minimum.width.min(initial.width);
                minimum.height = minimum.height.min(initial.height);
            }
            let bounds = Bounds::centered(None, initial, cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(minimum),
                app_id: Some("sk.100mscript.desktop".to_owned()),
                ..Default::default()
            };
            let result = gpui_kit::open_window(options, cx, move |window, cx| {
                window.set_window_title("100mscript");
                cx.new(|cx| desktop::Desktop::new(inputs, window, cx))
            });
            cx.spawn(async move |cx| {
                if let Err(e) = result.await {
                    rfd::MessageDialog::new()
                        .set_title("100mscript")
                        .set_description(format!("Okno sa nepodarilo otvoriť.\n{e:#}"))
                        .set_level(rfd::MessageLevel::Error)
                        .show();
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            cx.activate(true);
        });
}

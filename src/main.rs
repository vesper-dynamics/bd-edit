//! Native standalone editor. No background indexing, clipboard writes or implicit file changes.
mod view;
use gpui::{App, AppContext};
use std::{cell::Cell, path::PathBuf, rc::Rc, time::Duration};
fn main() {
    let mut paths = vec![];
    let mut headless = false;
    let mut split = false;
    let mut literal = false;
    for arg in std::env::args_os().skip(1) {
        if !literal && arg == "--" {
            literal = true;
            continue;
        }
        if !literal && (arg == "--help" || arg == "-h") {
            println!(
                "bd-edit [--split] [FILE | FOLDER]… [--headless-check]\nNative Vesper editor. Files save only on explicit Save."
            );
            return;
        }
        if !literal && arg == "--split" {
            split = true;
            continue;
        }
        if !literal && arg == "--headless-check" {
            headless = true;
            continue;
        }
        if !literal && arg.to_string_lossy().starts_with('-') {
            eprintln!("Unknown option; use -- before literal paths");
            std::process::exit(2)
        }
        if paths.len() >= 16 {
            eprintln!("At most sixteen startup paths");
            std::process::exit(2)
        }
        paths.push(PathBuf::from(arg));
    }
    if headless && paths.is_empty() {
        eprintln!("Headless check requires synthetic file");
        std::process::exit(2)
    }
    let app = if headless {
        gpui_platform::headless()
    } else {
        bd_gui::application()
    };
    let passed = Rc::new(Cell::new(false));
    let done = passed.clone();
    app.run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        bd_gui::start_theme_sync(cx, bd_gui::DesktopTheme::Vesper, None);
        let Ok(spec) = bd_gui::AppWindowSpec::standard("org.babydragon.edit") else {
            cx.quit();
            return;
        };
        let mut options = spec.options(cx, None);
        #[cfg(target_os = "linux")]
        {
            options.window_background = gpui::WindowBackgroundAppearance::Transparent;
        }
        let opening = cx.open_window(options, move |w, cx| {
            w.set_window_title("Vesper • Edit");
            let entity = cx.new(|cx| view::EditView::new(paths, split, w, cx));
            let weak = entity.downgrade();
            w.on_window_should_close(cx, move |_, cx| {
                weak.update(cx, |v, cx| v.can_close(cx)).unwrap_or(true)
            });
            entity
        });
        cx.spawn(async move |cx| match opening.await {
            Ok(window) => {
                cx.update(|cx| cx.activate(true));
                if headless {
                    for _ in 0..100 {
                        cx.background_executor()
                            .timer(Duration::from_millis(30))
                            .await;
                        if cx.update(|cx| {
                            window
                                .update(cx, |v, w, cx| v.smoke(w, cx))
                                .unwrap_or(false)
                        }) {
                            done.set(true);
                            break;
                        }
                    }
                    cx.update(|cx| cx.quit());
                }
            }
            Err(e) => {
                eprintln!("Cannot open Vesper Edit: {e}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
    if headless {
        if !passed.get() {
            std::process::exit(1)
        }
        println!(
            "PASS native headless editor opened, found and replaced a synthetic document without writing"
        );
    }
}

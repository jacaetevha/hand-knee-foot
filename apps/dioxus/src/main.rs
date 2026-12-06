//! `hand-knee-foot [--reset-theme] [<game>.hkf ...]`
//!
//! `HKF_DATA_DIR=<folder>` uses that folder instead of the OS data folder
//! (for trying things out without touching real games). `.hkf` paths are
//! imported once the window is up.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use dioxus::desktop::tao::event::Event;
use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use hkf_core::exchange::FILE_EXTENSION;
use hkf_core::store::Store;
use hkf_dioxus::app::App;
use hkf_dioxus::menu;
use hkf_dioxus::opener::Opener;
use hkf_dioxus::theme::CSP;

fn main() {
    let opened = match std::env::var_os("HKF_DATA_DIR") {
        Some(dir) => Store::open(dir),
        None => Store::open_default(),
    };
    let store = match opened {
        Ok(store) => store,
        Err(e) => {
            eprintln!("hand-knee-foot: can't open the data folder: {e}");
            std::process::exit(1);
        }
    };
    // `args_os`: a non-UTF-8 argument mustn't panic.
    if std::env::args_os().any(|a| a == "--reset-theme") {
        reset_theme(&store);
    }
    let opener = Arc::new(Opener::default());
    for arg in std::env::args_os().skip(1).map(PathBuf::from) {
        if is_game_file(&arg) {
            opener.open(arg);
        }
    }

    let window = WindowBuilder::new()
        .with_title("Hand, Knee & Foot")
        .with_inner_size(LogicalSize::new(1180.0, 820.0))
        .with_min_inner_size(LogicalSize::new(768.0, 560.0));
    let from_finder = opener.clone();
    let config = Config::new()
        .with_window(window)
        .with_menu(menu::build())
        .with_background_color((15, 31, 26, 255))
        .with_custom_head(format!(
            r#"<meta http-equiv="Content-Security-Policy" content="{CSP}">"#
        ))
        // macOS: files double-clicked in Finder, before or after launch.
        .with_custom_event_handler(move |event, _| {
            if let Event::Opened { urls } = event {
                for path in urls.iter().filter_map(|u| u.to_file_path().ok()) {
                    from_finder.open(path);
                }
            }
        });

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .with_context(Arc::new(store))
        .with_context(opener)
        .launch(App);
}

/// `foo.hkf` or `FOO.HKF`.
fn is_game_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(FILE_EXTENSION))
}

/// `--reset-theme`: back to Midnight felt, for a theme that made the app unusable.
fn reset_theme(store: &Store) {
    if let Err(e) = hkf_app::theme::reset_theme(store) {
        eprintln!("hand-knee-foot: couldn't reset the theme: {e}");
    }
}

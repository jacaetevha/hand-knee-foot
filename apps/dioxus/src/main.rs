//! `hand-knee-foot [--reset-theme]`
//!
//! `HKF_DATA_DIR=<folder>` uses that folder instead of the OS data folder
//! (for trying things out without touching real games).

use std::sync::Arc;

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use hkf_core::store::Store;
use hkf_core::theme::BUILTIN_THEME_SLUG;
use hkf_dioxus::app::App;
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
    if std::env::args().any(|a| a == "--reset-theme") {
        reset_theme(&store);
    }

    let window = WindowBuilder::new()
        .with_title("Hand, Knee & Foot")
        .with_inner_size(LogicalSize::new(1180.0, 820.0))
        .with_min_inner_size(LogicalSize::new(768.0, 560.0));
    let config = Config::new()
        .with_window(window)
        .with_menu(None)
        .with_background_color((15, 31, 26, 255))
        .with_custom_head(format!(
            r#"<meta http-equiv="Content-Security-Policy" content="{CSP}">"#
        ));

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .with_context(Arc::new(store))
        .launch(App);
}

/// `--reset-theme`: back to Midnight felt, for a theme that made the app unusable.
fn reset_theme(store: &Store) {
    let result = store.load_settings().and_then(|(mut settings, _)| {
        settings.active_theme = BUILTIN_THEME_SLUG.to_string();
        store.save_settings(&settings)
    });
    if let Err(e) = result {
        eprintln!("hand-knee-foot: couldn't reset the theme: {e}");
    }
}

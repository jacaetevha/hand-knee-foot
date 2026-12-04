//! The Tauri app: thin commands over `hkf-core` and `hkf-app`.

pub mod data;

/// Opens the data folder, honours `--reset-theme` and runs the window.
pub fn run() {
    let store = match data::open_store(std::env::var_os("HKF_DATA_DIR")) {
        Ok(store) => store,
        Err(e) => {
            eprintln!("hand-knee-foot: can't open the data folder: {e}");
            std::process::exit(1);
        }
    };
    if data::wants_reset_theme(std::env::args())
        && let Err(e) = hkf_app::theme::reset_theme(&store)
    {
        eprintln!("hand-knee-foot: couldn't reset the theme: {e}");
    }
    drop(store);

    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running the app");
}

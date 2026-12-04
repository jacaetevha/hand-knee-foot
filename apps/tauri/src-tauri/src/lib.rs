//! The Tauri app: thin commands over `hkf-core` and `hkf-app`.

pub mod api;
pub mod change;
pub mod commands;
pub mod data;
pub mod error;
pub mod state;
pub mod view;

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
    let state = state::AppState::load(store);

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::startup,
            commands::home,
            commands::list_presets,
            commands::start_game,
            commands::load_game,
            commands::game_view,
            commands::change_game,
            commands::overwrite_game,
            commands::preview_round,
            commands::count_points,
            commands::roster,
            commands::find_or_add_player,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the app");
}

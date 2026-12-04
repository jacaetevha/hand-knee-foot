//! The Tauri app: thin commands over `hkf-core` and `hkf-app`.

pub mod api;
pub mod change;
pub mod commands;
pub mod data;
pub mod error;
#[cfg(feature = "live-check")]
mod live_check;
pub mod state;
pub mod view;

/// Opens the data folder, honours `--reset-theme` and runs the window.
/// With the `live-check` feature, a fresh temp folder instead, and the check
/// script runs in the window (see `live_check`).
pub fn run() {
    #[cfg(not(feature = "live-check"))]
    let store = open_store();
    #[cfg(feature = "live-check")]
    let store = live_check::prepare();
    let state = state::AppState::load(store);

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state);
    #[cfg(not(feature = "live-check"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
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
        commands::history,
        commands::delete_game,
        commands::stats,
        commands::change_roster,
        commands::rules_list,
        commands::duplicate_preset,
        commands::delete_preset,
        commands::load_preset,
        commands::save_preset,
        commands::save_preset_overwrite,
        commands::check_rules,
        commands::themes,
        commands::switch_theme,
        commands::upload_theme,
        commands::delete_theme,
        commands::settings,
        commands::open_data_folder,
    ]);
    #[cfg(feature = "live-check")]
    let builder = builder
        .on_page_load(live_check::on_page_load)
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
            commands::history,
            commands::delete_game,
            commands::stats,
            commands::change_roster,
            commands::rules_list,
            commands::duplicate_preset,
            commands::delete_preset,
            commands::load_preset,
            commands::save_preset,
            commands::save_preset_overwrite,
            commands::check_rules,
            commands::themes,
            commands::switch_theme,
            commands::upload_theme,
            commands::delete_theme,
            commands::settings,
            commands::open_data_folder,
            live_check::live_check_report,
        ]);
    builder
        .run(tauri::generate_context!())
        .expect("error while running the app");
}

/// `HKF_DATA_DIR` or the OS data folder, after `--reset-theme`. Exits when
/// the folder can't be opened.
#[cfg(not(feature = "live-check"))]
fn open_store() -> hkf_core::store::Store {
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
    store
}

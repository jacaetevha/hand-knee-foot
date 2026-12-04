//! The `#[tauri::command]`s: each one a call into `api`. They are `async`, so
//! file I/O (fsync, Windows lock retries) runs off the UI thread.

use hkf_core::cards::{CardCounts, CardValues};
use hkf_core::game::Game;
use hkf_core::ids::{GameId, PresetId, TeamId};
use hkf_core::roster::Roster;
use hkf_core::rules::RuleSet;
use hkf_core::scoring::RoundEntry;
use hkf_core::store::{Loaded, Revision};
use hkf_core::theme::ThemeMeta;
use tauri::State;
use tauri_plugin_dialog::DialogExt;

use crate::api;
use crate::change::{GameChange, RosterChange};
use crate::error::{CommandError, RulesProblem};
use crate::state::AppState;
use crate::view::{
    ActiveTheme, GameView, HistoryList, Home, NewTeam, PlayerAdded, Presets, RoundPreview,
    RulesList, SettingsInfo, Startup, StatsTable, ThemeList,
};

#[tauri::command(async)]
pub fn startup(state: State<'_, AppState>) -> Result<Startup, CommandError> {
    api::startup(&state)
}

#[tauri::command(async)]
pub fn home(state: State<'_, AppState>) -> Result<Home, CommandError> {
    api::home(&state)
}

#[tauri::command(async)]
pub fn list_presets(state: State<'_, AppState>) -> Result<Presets, CommandError> {
    api::list_presets(&state)
}

#[tauri::command(async)]
pub fn start_game(
    state: State<'_, AppState>,
    rules: RuleSet,
    teams: Vec<NewTeam>,
) -> Result<Loaded<Game>, CommandError> {
    api::start_game(&state, rules, teams)
}

#[tauri::command(async)]
pub fn load_game(state: State<'_, AppState>, id: GameId) -> Result<Loaded<Game>, CommandError> {
    api::load_game(&state, id)
}

#[tauri::command(async)]
pub fn game_view(state: State<'_, AppState>, game: Game) -> Result<GameView, CommandError> {
    api::game_view(&state, game)
}

#[tauri::command(async)]
pub fn change_game(
    state: State<'_, AppState>,
    game: Game,
    revision: Revision,
    change: GameChange,
) -> Result<Loaded<Game>, CommandError> {
    api::change_game(&state, game, revision, change)
}

#[tauri::command(async)]
pub fn overwrite_game(
    state: State<'_, AppState>,
    game: Game,
) -> Result<Loaded<Game>, CommandError> {
    api::overwrite_game(&state, game)
}

#[tauri::command(async)]
pub fn preview_round(
    rules: RuleSet,
    teams: Vec<TeamId>,
    entries: Vec<RoundEntry>,
) -> Result<RoundPreview, CommandError> {
    api::preview_round(rules, teams, entries)
}

#[tauri::command(async)]
pub fn count_points(values: CardValues, piles: Vec<CardCounts>) -> Result<u32, CommandError> {
    api::count_points(values, piles)
}

#[tauri::command(async)]
pub fn roster(state: State<'_, AppState>) -> Result<Roster, CommandError> {
    api::roster(&state)
}

#[tauri::command(async)]
pub fn find_or_add_player(
    state: State<'_, AppState>,
    name: String,
) -> Result<PlayerAdded, CommandError> {
    api::find_or_add_player(&state, name)
}

#[tauri::command(async)]
pub fn history(state: State<'_, AppState>) -> Result<HistoryList, CommandError> {
    api::history(&state)
}

#[tauri::command(async)]
pub fn delete_game(state: State<'_, AppState>, id: GameId) -> Result<(), CommandError> {
    api::delete_game(&state, id)
}

#[tauri::command(async)]
pub fn stats(
    state: State<'_, AppState>,
    filter: Option<String>,
) -> Result<StatsTable, CommandError> {
    api::stats(&state, filter)
}

#[tauri::command(async)]
pub fn change_roster(
    state: State<'_, AppState>,
    change: RosterChange,
) -> Result<Roster, CommandError> {
    api::change_roster(&state, change)
}

#[tauri::command(async)]
pub fn rules_list(state: State<'_, AppState>) -> Result<RulesList, CommandError> {
    api::rules_list(&state)
}

#[tauri::command(async)]
pub fn duplicate_preset(
    state: State<'_, AppState>,
    rules: RuleSet,
) -> Result<RuleSet, CommandError> {
    api::duplicate_preset(&state, rules)
}

#[tauri::command(async)]
pub fn delete_preset(state: State<'_, AppState>, id: PresetId) -> Result<(), CommandError> {
    api::delete_preset(&state, id)
}

#[tauri::command(async)]
pub fn load_preset(
    state: State<'_, AppState>,
    id: PresetId,
) -> Result<Loaded<RuleSet>, CommandError> {
    api::load_preset(&state, id)
}

#[tauri::command(async)]
pub fn save_preset(
    state: State<'_, AppState>,
    rules: RuleSet,
    expected: Revision,
) -> Result<Loaded<RuleSet>, CommandError> {
    api::save_preset(&state, rules, expected)
}

#[tauri::command(async)]
pub fn save_preset_overwrite(
    state: State<'_, AppState>,
    rules: RuleSet,
) -> Result<Loaded<RuleSet>, CommandError> {
    api::save_preset_overwrite(&state, rules)
}

#[tauri::command(async)]
pub fn check_rules(rules: RuleSet) -> Result<Vec<RulesProblem>, CommandError> {
    api::check_rules(rules)
}

#[tauri::command(async)]
pub fn themes(state: State<'_, AppState>) -> Result<ThemeList, CommandError> {
    api::themes(&state)
}

#[tauri::command(async)]
pub fn switch_theme(state: State<'_, AppState>, slug: String) -> Result<ActiveTheme, CommandError> {
    api::switch_theme(&state, slug)
}

/// "Upload a theme…": the system file picker (from Rust, so the window needs no
/// dialog permission), then `api::import_theme_file`. `None` if nothing was chosen.
/// It must stay `async`: `blocking_pick_file` must not run on the main thread.
#[tauri::command(async)]
pub fn upload_theme(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ThemeMeta>, CommandError> {
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("CSS", &["css"])
        .set_title("Upload a theme")
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = file
        .into_path()
        .map_err(|e| CommandError::store(format!("Couldn't open the chosen file: {e}")))?;
    api::import_theme_file(&state, &path).map(Some)
}

#[tauri::command(async)]
pub fn delete_theme(state: State<'_, AppState>, slug: String) -> Result<ActiveTheme, CommandError> {
    api::delete_theme(&state, slug)
}

#[tauri::command(async)]
pub fn settings(state: State<'_, AppState>) -> Result<SettingsInfo, CommandError> {
    api::settings(&state)
}

#[tauri::command(async)]
pub fn open_data_folder(state: State<'_, AppState>) -> Result<(), CommandError> {
    api::open_data_folder(&state)
}

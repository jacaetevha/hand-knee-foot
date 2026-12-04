//! The commands as plain functions of the state, so tests call them without a window.

use std::fs;
use std::io::Read;
use std::path::Path;

use chrono::Utc;
use hkf_app::history::history_rows;
use hkf_app::rules_form::summary;
use hkf_app::session::{GameSession, latest_in_progress};
use hkf_app::stats::{rules_played, stats_rows};
use hkf_app::theme::apply_theme;
use hkf_core::cards::{CardCounts, CardValues, count_points as pile_points};
use hkf_core::error::{StoreError, ThemeError};
use hkf_core::game::{Game, Team};
use hkf_core::ids::{GameId, PresetId, TeamId};
use hkf_core::presets::builtin_presets;
use hkf_core::roster::Roster;
use hkf_core::rules::RuleSet;
use hkf_core::scoring::RoundEntry;
use hkf_core::store::{Loaded, Revision};
use hkf_core::theme::{BUILTIN_THEME_SLUG, ThemeMeta, builtin_theme};

use crate::change::{GameChange, RosterChange};
use crate::error::{CommandError, RulesProblem};
use crate::state::{AppState, lock};
use crate::view::{
    self, ActiveTheme, GameView, HistoryList, Home, NewTeam, PlayerAdded, PresetCard, Presets,
    RoundPreview, RulesList, SettingsInfo, Startup, StatsTable, ThemeCard, ThemeList,
};

/// The roster, the active theme and the startup notices (given once).
pub fn startup(state: &AppState) -> Result<Startup, CommandError> {
    Ok(Startup {
        roster: lock(&state.roster).roster.clone(),
        theme: lock(&state.theme).clone(),
        notices: state.take_notices(),
    })
}

/// Every saved game, with a notice for each file set aside and (once per run)
/// for newer ones. Never fails: a listing error is a notice and no games.
fn list_games(state: &AppState) -> (Vec<Game>, Vec<String>) {
    let mut notices = Vec::new();
    let games = match state.store.list_games() {
        Ok(listing) => {
            for file in &listing.quarantined {
                notices.push(format!(
                    "A saved game was unreadable and was set aside as {file}."
                ));
            }
            if !listing.newer.is_empty() && state.first_newer_games_notice() {
                notices.push(format!(
                    "{} saved game(s) are from a newer version of the app and are hidden.",
                    listing.newer.len()
                ));
            }
            listing
                .items
                .into_iter()
                .map(|loaded| loaded.value)
                .collect()
        }
        Err(e) => {
            notices.push(format!("Couldn't list saved games: {e}"));
            Vec::new()
        }
    };
    (games, notices)
}

/// The game to resume, with a notice for any game file set aside. Never
/// fails: a listing error is a notice and nothing to resume.
pub fn home(state: &AppState) -> Result<Home, CommandError> {
    let (games, notices) = list_games(state);
    let roster = lock(&state.roster).roster.clone();
    let resume = latest_in_progress(&games).map(|game| GameView::new(game, &roster));
    Ok(Home { resume, notices })
}

/// Built-in and custom rule sets with the listing notices (Dioxus `screens::list_presets`).
/// Never fails: on a listing error, the built-ins alone (they need no files).
fn presets_listing(state: &AppState) -> (Vec<RuleSet>, Vec<String>) {
    let mut notices = Vec::new();
    let presets = match state.store.list_presets() {
        Ok(listing) => {
            for file in &listing.quarantined {
                notices.push(format!(
                    "A rule set was unreadable and was set aside as {file}."
                ));
            }
            if !listing.newer.is_empty() && state.first_newer_presets_notice() {
                notices.push(format!(
                    "{} rule set(s) are from a newer version of the app and are hidden.",
                    listing.newer.len()
                ));
            }
            listing.items
        }
        Err(e) => {
            notices.push(format!("Couldn't list rule sets: {e}"));
            builtin_presets()
        }
    };
    (presets, notices)
}

/// Built-in and custom rule sets. Never fails: on a listing error, the
/// built-ins alone (they need no files).
pub fn list_presets(state: &AppState) -> Result<Presets, CommandError> {
    let (presets, notices) = presets_listing(state);
    Ok(Presets { presets, notices })
}

/// Create and save a new game.
pub fn start_game(
    state: &AppState,
    rules: RuleSet,
    teams: Vec<NewTeam>,
) -> Result<Loaded<Game>, CommandError> {
    let teams = teams
        .into_iter()
        .map(|team| Team::new(team.name, team.players))
        .collect();
    let game = Game::new(rules, teams, Utc::now())?;
    let session = GameSession::create(&state.store, game)?;
    Ok(Loaded {
        value: session.game,
        revision: session.revision,
    })
}

pub fn load_game(state: &AppState, id: GameId) -> Result<Loaded<Game>, CommandError> {
    Ok(state.store.load_game(id)?)
}

pub fn game_view(state: &AppState, game: Game) -> Result<GameView, CommandError> {
    Ok(GameView::new(&game, &lock(&state.roster).roster))
}

/// Apply one change to the caller's copy and save it against the caller's
/// revision; a conflict carries our version for the dialog.
pub fn change_game(
    state: &AppState,
    game: Game,
    revision: Revision,
    change: GameChange,
) -> Result<Loaded<Game>, CommandError> {
    let mut session = GameSession { game, revision };
    session.update(&state.store, |g| change.apply(g, Utc::now()))?;
    Ok(Loaded {
        value: session.game,
        revision: session.revision,
    })
}

/// "Overwrite with mine" after a conflict, or "Keep it" after a delete.
pub fn overwrite_game(state: &AppState, game: Game) -> Result<Loaded<Game>, CommandError> {
    let revision = state.store.save_game_overwrite(&game)?;
    Ok(Loaded {
        value: game,
        revision,
    })
}

pub fn preview_round(
    rules: RuleSet,
    teams: Vec<TeamId>,
    entries: Vec<RoundEntry>,
) -> Result<RoundPreview, CommandError> {
    Ok(view::preview(&rules, &teams, &entries))
}

/// The card counter's total: every pile added up, never below 0.
pub fn count_points(values: CardValues, piles: Vec<CardCounts>) -> Result<u32, CommandError> {
    let sum = piles
        .iter()
        .map(|counts| pile_points(&values, counts))
        .fold(0i64, i64::saturating_add);
    Ok(u32::try_from(sum.max(0)).unwrap_or(u32::MAX))
}

pub fn roster(state: &AppState) -> Result<Roster, CommandError> {
    Ok(lock(&state.roster).roster.clone())
}

/// An active player with that name, or a new one saved at once.
pub fn find_or_add_player(state: &AppState, name: String) -> Result<PlayerAdded, CommandError> {
    let mut roster = lock(&state.roster);
    let id = roster
        .find_or_add(&state.store, &name)
        .map_err(CommandError::roster)?;
    Ok(PlayerAdded {
        id,
        roster: roster.roster.clone(),
    })
}

pub fn history(state: &AppState) -> Result<HistoryList, CommandError> {
    let (games, notices) = list_games(state);
    let roster = lock(&state.roster).roster.clone();
    Ok(HistoryList {
        rows: history_rows(&games, &roster),
        notices,
    })
}

/// Already gone (another window deleted it) is the same outcome.
pub fn delete_game(state: &AppState, id: GameId) -> Result<(), CommandError> {
    match state.store.delete_game(id) {
        Ok(()) | Err(StoreError::NotFound(_)) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub fn stats(state: &AppState, filter: Option<String>) -> Result<StatsTable, CommandError> {
    let (games, notices) = list_games(state);
    let roster = lock(&state.roster).roster.clone();
    Ok(StatsTable {
        rows: stats_rows(&games, &roster, filter.as_deref().filter(|f| !f.is_empty())),
        rules_played: rules_played(&games),
        notices,
    })
}

/// Dioxus `AppState::change_roster`: through the shared session, which keeps
/// a newer roster it reloaded even when the change is refused.
pub fn change_roster(state: &AppState, change: RosterChange) -> Result<Roster, CommandError> {
    let mut session = lock(&state.roster);
    session
        .change(&state.store, |r| change.apply(r, Utc::now()))
        .map_err(CommandError::roster)?;
    Ok(session.roster.clone())
}

/// Every rule set with its summary, for the Rules screen.
pub fn rules_list(state: &AppState) -> Result<RulesList, CommandError> {
    let (presets, notices) = presets_listing(state);
    let presets = presets
        .into_iter()
        .map(|rules| PresetCard {
            summary: summary(&rules),
            rules,
        })
        .collect();
    Ok(RulesList { presets, notices })
}

/// Dioxus `rules.rs` `duplicate`: `rules.duplicate("{name} (copy)")`, saved at once as a new preset.
pub fn duplicate_preset(state: &AppState, rules: RuleSet) -> Result<RuleSet, CommandError> {
    let copy = rules.duplicate(format!("{} (copy)", rules.name));
    state.store.save_preset(&copy, &Revision::absent())?;
    Ok(copy)
}

/// Games keep their own copy; already gone is the same outcome.
pub fn delete_preset(state: &AppState, id: PresetId) -> Result<(), CommandError> {
    match state.store.delete_preset(&id) {
        Ok(()) | Err(StoreError::NotFound(_)) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub fn load_preset(state: &AppState, id: PresetId) -> Result<Loaded<RuleSet>, CommandError> {
    Ok(state.store.load_preset(&id)?)
}

/// Every problem, as `invalid_rules`, or nothing (the store's own check
/// would report only the first).
fn validate_all(rules: &RuleSet) -> Result<(), CommandError> {
    let errors = rules.validate_all();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(CommandError::invalid_rules(&errors))
    }
}

/// Every problem first (`validate_all` → `invalid_rules`), then `store.save_preset(&rules, &expected)`.
pub fn save_preset(
    state: &AppState,
    rules: RuleSet,
    expected: Revision,
) -> Result<Loaded<RuleSet>, CommandError> {
    validate_all(&rules)?;
    let revision = state.store.save_preset(&rules, &expected)?;
    Ok(Loaded {
        value: rules,
        revision,
    })
}

/// The conflict dialog's "Overwrite with mine" / "Keep it".
pub fn save_preset_overwrite(
    state: &AppState,
    rules: RuleSet,
) -> Result<Loaded<RuleSet>, CommandError> {
    validate_all(&rules)?;
    let revision = state.store.save_preset_overwrite(&rules)?;
    Ok(Loaded {
        value: rules,
        revision,
    })
}

/// The rule editor's live check: `validate_all`, each as `{ field, message }`.
pub fn check_rules(rules: RuleSet) -> Result<Vec<RulesProblem>, CommandError> {
    Ok(rules
        .validate_all()
        .iter()
        .map(RulesProblem::from)
        .collect())
}

/// Every theme's metadata; on a listing error a notice ("Couldn't list themes: {e}")
/// and Midnight felt alone (Dioxus `load_themes` / Settings).
fn theme_metas(state: &AppState) -> (Vec<ThemeMeta>, Vec<String>) {
    match state.store.list_themes() {
        Ok(metas) => (metas, Vec::new()),
        Err(e) => (
            vec![builtin_theme()],
            vec![format!("Couldn't list themes: {e}")],
        ),
    }
}

/// Each theme with its CSS; one deleted mid-scan is skipped.
pub fn themes(state: &AppState) -> Result<ThemeList, CommandError> {
    let (metas, notices) = theme_metas(state);
    let themes = metas
        .into_iter()
        .filter_map(|meta| {
            let css = state.store.theme_css(&meta.slug).ok()?;
            Some(ThemeCard { meta, css })
        })
        .collect();
    Ok(ThemeList { themes, notices })
}

/// Dioxus `AppState::switch_theme`: `hkf_app::theme::apply_theme`, then the
/// state's active theme. Nothing changes on failure. Holds the `state.theme` lock
/// across `apply_theme` and the update, so switches (and deletes) are serial.
pub fn switch_theme(state: &AppState, slug: String) -> Result<ActiveTheme, CommandError> {
    let mut active = lock(&state.theme);
    let css = apply_theme(&state.store, &slug)?;
    *active = ActiveTheme { slug, css };
    Ok(active.clone())
}

/// Read and import a chosen file (the upload command's half that needs no window).
/// Every failure's message starts "Couldn't add {file name}: ".
pub fn import_theme_file(state: &AppState, path: &Path) -> Result<ThemeMeta, CommandError> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = format!("Couldn't add {name}: ");
    let css = read_theme_file(path)
        .map_err(|message| CommandError::store(message).with_prefix(&prefix))?;
    state
        .store
        .import_theme(&name, &css)
        .map_err(|e| CommandError::from(e).with_prefix(&prefix))
}

/// A theme is CSS text; anything bigger than this was picked by mistake.
pub const MAX_THEME_BYTES: u64 = 1024 * 1024;

/// A regular file of at most `MAX_THEME_BYTES`, as UTF-8. Never reads more
/// than that, so a huge file or a device can't hang the command.
fn read_theme_file(path: &Path) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("not a file".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_THEME_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_THEME_BYTES {
        return Err("the file is too large for a theme (1 MB at most)".into());
    }
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// Delete a custom theme; the active theme afterwards (Midnight felt if it was this one,
/// as the core switches settings). Already gone is the same outcome. Holds the
/// `state.theme` lock across the delete and the update, like `switch_theme`.
pub fn delete_theme(state: &AppState, slug: String) -> Result<ActiveTheme, CommandError> {
    let mut active = lock(&state.theme);
    match state.store.delete_theme(&slug) {
        Ok(()) | Err(StoreError::Theme(ThemeError::NotFound(_))) => {
            if active.slug == slug {
                *active = ActiveTheme {
                    slug: BUILTIN_THEME_SLUG.to_string(),
                    css: String::new(),
                };
            }
            Ok(active.clone())
        }
        Err(e) => Err(e.into()),
    }
}

pub fn settings(state: &AppState) -> Result<SettingsInfo, CommandError> {
    let (themes, notices) = theme_metas(state);
    Ok(SettingsInfo {
        themes,
        data_dir: state.store.root().display().to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        notices,
    })
}

/// `tauri_plugin_opener::open_path(store.root(), None::<&str>)`; a failure is `CommandError::store(e.to_string())`.
pub fn open_data_folder(state: &AppState) -> Result<(), CommandError> {
    tauri_plugin_opener::open_path(state.store.root(), None::<&str>)
        .map_err(|e| CommandError::store(e.to_string()))
}

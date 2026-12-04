//! The commands as plain functions of the state, so tests call them without a window.

use chrono::Utc;
use hkf_app::history::history_rows;
use hkf_app::rules_form::summary;
use hkf_app::session::{GameSession, latest_in_progress};
use hkf_app::stats::{rules_played, stats_rows};
use hkf_core::cards::{CardCounts, CardValues, count_points as pile_points};
use hkf_core::error::StoreError;
use hkf_core::game::{Game, Team};
use hkf_core::ids::{GameId, PresetId, TeamId};
use hkf_core::presets::builtin_presets;
use hkf_core::roster::Roster;
use hkf_core::rules::RuleSet;
use hkf_core::scoring::RoundEntry;
use hkf_core::store::{Loaded, Revision};

use crate::change::{GameChange, RosterChange};
use crate::error::{CommandError, RulesProblem};
use crate::state::{AppState, lock};
use crate::view::{
    self, GameView, HistoryList, Home, NewTeam, PlayerAdded, PresetCard, Presets, RoundPreview,
    RulesList, Startup, StatsTable,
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

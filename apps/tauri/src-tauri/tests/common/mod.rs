//! Helpers shared by the integration tests: a state over a temp store, and
//! the same two-team game as Dioxus `testing::saved_game`.
#![allow(dead_code)]

use hkf_core::game::Game;
use hkf_core::ids::PlayerId;
use hkf_core::rules::RuleSet;
use hkf_core::scoring::RoundEntry;
use hkf_core::store::{Loaded, Store};
use hkf_tauri::api;
use hkf_tauri::state::AppState;
use hkf_tauri::view::NewTeam;
use tempfile::TempDir;

/// A fresh state over an empty temp folder (keep the `TempDir` alive).
pub fn state() -> (TempDir, AppState) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    (dir, AppState::load(store))
}

/// A state reloaded from the same folder, as on the next launch.
pub fn reload(dir: &TempDir) -> AppState {
    AppState::load(Store::open(dir.path()).unwrap())
}

/// Ids for these names, added to the roster when new.
pub fn players(state: &AppState, names: &[&str]) -> Vec<PlayerId> {
    names
        .iter()
        .map(|name| api::find_or_add_player(state, name.to_string()).unwrap().id)
        .collect()
}

/// A saved game: `Ann & Bo` (Ann, Bo) against `Cy & Di` (Cy, Di).
pub fn started(state: &AppState, rules: RuleSet) -> Loaded<Game> {
    let ids = players(state, &["Ann", "Bo", "Cy", "Di"]);
    let teams = vec![
        NewTeam {
            name: "Ann & Bo".into(),
            players: vec![ids[0], ids[1]],
        },
        NewTeam {
            name: "Cy & Di".into(),
            players: vec![ids[2], ids[3]],
        },
    ];
    api::start_game(state, rules, teams).unwrap()
}

/// One empty entry per team, in team order.
pub fn blank(game: &Game) -> Vec<RoundEntry> {
    game.team_ids().into_iter().map(RoundEntry::empty).collect()
}

//! One change at a time: to a game (`GameChange`) or to the roster (`RosterChange`).

use chrono::{DateTime, Utc};
use hkf_core::error::{GameError, RosterError};
use hkf_core::game::Game;
use hkf_core::ids::PlayerId;
use hkf_core::roster::Roster;
use hkf_core::scoring::RoundEntry;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One change the game screens make (spec §13): Score Round saves a new
/// round or fixes an old one; Scoreboard and the summary finish the game.
/// JSON: `{ "kind": "record_round", "entries": [...] }`,
/// `{ "kind": "edit_round", "index": 0, "entries": [...] }`, `{ "kind": "finish" }`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GameChange {
    RecordRound {
        entries: Vec<RoundEntry>,
    },
    EditRound {
        index: usize,
        entries: Vec<RoundEntry>,
    },
    Finish,
}

impl GameChange {
    /// `Game::record_round`, `Game::edit_round` or `Game::finish`.
    pub fn apply(self, game: &mut Game, now: DateTime<Utc>) -> Result<(), GameError> {
        match self {
            GameChange::RecordRound { entries } => game.record_round(entries, now),
            GameChange::EditRound { index, entries } => game.edit_round(index, entries, now),
            GameChange::Finish => game.finish(now),
        }
    }
}

/// One edit the Players screen makes (Dioxus `players.rs`).
/// JSON: `{ "kind": "add", "name": "Jo" }`, `{ "kind": "rename", "id": "…", "name": "Jo" }`,
/// `{ "kind": "set_archived", "id": "…", "archived": true }`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RosterChange {
    Add { name: String },
    Rename { id: PlayerId, name: String },
    SetArchived { id: PlayerId, archived: bool },
}

impl RosterChange {
    /// `Roster::add` (the id is dropped), `Roster::rename` or `Roster::set_archived`.
    /// `&self`: `RosterSession::change` may call it again after reloading.
    pub fn apply(&self, roster: &mut Roster, now: DateTime<Utc>) -> Result<(), RosterError> {
        match self {
            RosterChange::Add { name } => roster.add(name, now).map(|_| ()),
            RosterChange::Rename { id, name } => roster.rename(*id, name),
            RosterChange::SetArchived { id, archived } => roster.set_archived(*id, *archived),
        }
    }
}

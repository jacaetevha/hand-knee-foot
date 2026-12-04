//! `GameChange`: the one mutation a game screen sends at a time (spec §13).

use chrono::{DateTime, Utc};
use hkf_core::error::GameError;
use hkf_core::game::Game;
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

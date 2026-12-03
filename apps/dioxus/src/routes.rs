//! Every screen's URL.
// The `Routable` derive in Dioxus 0.7.10 expands to code that rustc flags as
// unreachable; an attribute on the enum doesn't reach it, a module-level one does.
#![allow(unreachable_code)]

use dioxus::prelude::*;
use hkf_core::ids::GameId;

use crate::app::{NotFound, Shell};
use crate::screens::home::Home;
use crate::screens::new_game::NewGame;
use crate::screens::round_summary::RoundSummary;
use crate::screens::score_round::ScoreRound;
use crate::screens::scoreboard::Scoreboard;

#[derive(Clone, Debug, PartialEq, Routable)]
#[rustfmt::skip]
pub enum Route {
    #[layout(Shell)]
        #[route("/")]
        Home {},
        #[route("/new")]
        NewGame {},
        #[route("/game/:id")]
        Scoreboard { id: GameId },
        /// `index` is 0-based; recording a new round uses `index == rounds.len()`.
        #[route("/game/:id/round/:index")]
        ScoreRound { id: GameId, index: usize },
        #[route("/game/:id/summary/:index")]
        RoundSummary { id: GameId, index: usize },
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}

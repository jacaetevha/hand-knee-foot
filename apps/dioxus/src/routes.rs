//! Every screen's URL.
// The `Routable` derive in Dioxus 0.7.10 expands to code that rustc flags as
// unreachable; an attribute on the enum doesn't reach it, a module-level one does.
#![allow(unreachable_code)]

use dioxus::prelude::*;
use hkf_core::ids::{GameId, PresetId};

use crate::app::{NotFound, Shell};
use crate::screens::history::History;
use crate::screens::home::Home;
use crate::screens::new_game::NewGame;
use crate::screens::players::Players;
use crate::screens::round_summary::RoundSummary;
use crate::screens::rule_editor::RuleEditor;
use crate::screens::rules::Rules;
use crate::screens::score_round::ScoreRound;
use crate::screens::scoreboard::Scoreboard;
use crate::screens::settings::Settings;
use crate::screens::themes::Themes;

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
        #[route("/history")]
        History {},
        #[route("/players")]
        Players {},
        #[route("/rules")]
        Rules {},
        /// Custom presets only; built-ins are duplicated, not edited.
        #[route("/rules/:id")]
        RuleEditor { id: PresetId },
        #[route("/themes")]
        Themes {},
        #[route("/settings")]
        Settings {},
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}

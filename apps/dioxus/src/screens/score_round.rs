//! Placeholder until Task 11.

use dioxus::prelude::*;
use hkf_core::ids::GameId;

#[component]
pub fn ScoreRound(id: GameId, index: usize) -> Element {
    rsx! {
        main { class: "page", "ScoreRound" }
    }
}

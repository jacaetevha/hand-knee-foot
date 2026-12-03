//! Placeholder until Task 12.

use dioxus::prelude::*;
use hkf_core::ids::GameId;

#[component]
pub fn RoundSummary(id: GameId, index: usize) -> Element {
    rsx! {
        main { class: "page", "RoundSummary" }
    }
}

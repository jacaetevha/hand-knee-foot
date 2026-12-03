//! Placeholder until Task 10.

use dioxus::prelude::*;
use hkf_core::ids::GameId;

#[component]
pub fn Scoreboard(id: GameId) -> Element {
    rsx! {
        main { class: "page", "Scoreboard" }
    }
}

//! Placeholder until Task 8.

use dioxus::prelude::*;
use hkf_core::ids::PresetId;

#[component]
pub fn RuleEditor(id: PresetId) -> Element {
    rsx! {
        main { class: "page", h1 { "Edit rules" } }
    }
}

//! A points field with the card-counter helper (spec §4.5). "Use" writes
//! the counted total into the field and clears the counts.

use dioxus::prelude::*;
use meldfelt_core::cards::{CardCounts, CardValues};

use crate::components::inputs::{PointsInput, Stepper};
use crate::model::counter::{CardCategory, total};

/// `piles` are the column names: one ("Table") for table points, one per
/// pile (Hand / Knee / Foot) for held cards.
#[component]
pub fn CountedPoints(
    label: String,
    value: u32,
    values: CardValues,
    piles: Vec<String>,
    on_change: EventHandler<u32>,
) -> Element {
    let mut open = use_signal(|| false);
    let mut counts = use_signal(|| vec![CardCounts::default(); piles.len()]);
    let counted = total(&values, &counts.read());
    let columns = format!("grid-template-columns: auto repeat({}, auto)", piles.len());

    rsx! {
        div { class: "stack",
            div { class: "stepper-row",
                span { "{label}" }
                div { class: "row",
                    PointsInput { value, label: label.clone(), on_change }
                    button {
                        class: if open() { "ghost selected" } else { "ghost" },
                        title: "Count cards",
                        "aria-expanded": "{open}",
                        onclick: move |_| open.toggle(),
                        "Count"
                    }
                }
            }
            if open() {
                div { class: "counter-panel",
                    div { class: "counter-grid", style: "{columns}",
                        span {}
                        for pile in piles.iter() {
                            strong { class: "muted", "{pile}" }
                        }
                        for category in CardCategory::ALL {
                            span { "{category.label()} ", span { class: "faint", "({category.value(&values)})" } }
                            for (pile_index, pile) in piles.iter().enumerate() {
                                Stepper {
                                    value: category.get(&counts.read()[pile_index]),
                                    label: format!("{} in {pile}", category.label()),
                                    on_change: move |n| category.set(&mut counts.write()[pile_index], n),
                                }
                            }
                        }
                    }
                    div { class: "stepper-row",
                        span { class: "muted", "Counted " strong { class: "num", "{counted}" } }
                        // Counting never overwrites the field by itself: the
                        // number already there may have been typed on purpose.
                        button {
                            class: "primary",
                            onclick: move |_| {
                                on_change.call(counted);
                                open.set(false);
                                let piles = counts.peek().len();
                                counts.set(vec![CardCounts::default(); piles]);
                            },
                            "Use {counted}"
                        }
                    }
                }
            }
        }
    }
}

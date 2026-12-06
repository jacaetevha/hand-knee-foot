//! "This game is already here": replace the local copy, keep both, or cancel
//! (spec 2026-12-05 §5.4).

use dioxus::prelude::*;

use crate::model::import::{CopySummary, ImportChoice, ImportPlan, summary};

/// Shown while `AppState::pending_import` holds a plan; `on_choice` gets
/// `None` for Cancel.
#[component]
pub fn ImportPrompt(plan: ImportPlan, on_choice: EventHandler<Option<ImportChoice>>) -> Element {
    let Some(existing) = plan.existing.as_ref() else {
        return rsx! {};
    };
    let yours = summary(existing);
    let theirs = summary(&plan.game);
    let title = plan.title();
    let status = |c: &CopySummary| {
        if c.finished {
            "Finished"
        } else {
            "In progress"
        }
    };
    rsx! {
        div { class: "backdrop",
            div { class: "card dialog", role: "alertdialog", "aria-modal": "true",
                h3 { "This game is already here" }
                p { class: "muted", "You have a copy of {title}, and the file has a different one." }
                table { class: "compare",
                    thead {
                        tr { th {} th { "Yours" } th { "In the file" } }
                    }
                    tbody {
                        tr { th { "Rounds played" } td { "{yours.rounds}" } td { "{theirs.rounds}" } }
                        tr { th { "Last updated" } td { "{yours.updated}" } td { "{theirs.updated}" } }
                        tr { th { "Status" } td { {status(&yours)} } td { {status(&theirs)} } }
                    }
                }
                div { class: "row",
                    button { class: "ghost", onclick: move |_| on_choice.call(None), "Cancel" }
                    button { onclick: move |_| on_choice.call(Some(ImportChoice::Replace)), "Replace yours" }
                    // The default (Enter) loses nothing.
                    button {
                        class: "primary",
                        onmounted: move |e| async move {
                            let _ = e.set_focus(true).await;
                        },
                        onclick: move |_| on_choice.call(Some(ImportChoice::KeepBoth)),
                        "Keep both"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use meldfelt_core::exchange::GameExport;
    use meldfelt_core::game::{Game, Team};
    use meldfelt_core::ids::PlayerId;
    use meldfelt_core::presets::hand_and_foot;

    use super::*;

    fn root() -> Element {
        let teams = vec![
            Team::new("Kim & Jason", vec![PlayerId::new()]),
            Team::new("Pat & Lee", vec![PlayerId::new()]),
        ];
        let game = Game::new(hand_and_foot(), teams, Utc::now()).unwrap();
        let mut theirs = game.clone();
        theirs.finished_at = Some(Utc::now());
        let plan = ImportPlan {
            export: GameExport {
                game: theirs.clone(),
                players: Vec::new(),
            },
            game: theirs,
            added: Vec::new(),
            existing: Some(game),
        };
        rsx! { ImportPrompt { plan, on_choice: |_| {} } }
    }

    #[test]
    fn the_prompt_compares_both_copies() {
        let html = crate::testing::render(root).replace("&#38;", "&");
        assert!(html.contains("This game is already here"), "{html}");
        assert!(
            html.contains("You have a copy of Kim & Jason vs Pat & Lee"),
            "{html}"
        );
        assert!(html.contains("In progress"), "{html}");
        assert!(html.contains("Finished"), "{html}");
        for label in ["Cancel", "Keep both", "Replace yours"] {
            assert!(html.contains(label), "{label}: {html}");
        }
    }
}

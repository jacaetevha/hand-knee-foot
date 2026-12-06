//! Rules: every rule set. Edit or duplicate any; delete custom ones. An
//! edited built-in is tagged, and its editor can reset it (spec §8.8;
//! rules-and-stats spec §5.2).

use dioxus::prelude::*;
use meldfelt_core::error::StoreError;
use meldfelt_core::ids::PresetId;
use meldfelt_core::rules::RuleSet;
use meldfelt_core::store::Revision;

use crate::app::Route;
use crate::model::rules_form::summary;
use crate::screens::list_presets_with_edits;
use crate::state::use_app;

#[component]
pub fn Rules() -> Element {
    let mut app = use_app();
    let nav = use_navigator();
    // Every rule set, and the built-ins that have been edited.
    let mut presets = use_signal(move || list_presets_with_edits(&mut app));
    let mut confirming = use_signal(|| None::<PresetId>);

    // A copy is saved at once and opened in the editor.
    let mut duplicate = move |rules: RuleSet| {
        let copy = rules.duplicate(format!("{} (copy)", rules.name));
        match app.store().save_preset(&copy, &Revision::absent()) {
            Ok(_) => {
                nav.push(Route::RuleEditor { id: copy.id });
            }
            Err(e) => app.error(format!("Couldn't copy the rules: {e}")),
        }
    };
    let mut delete = move |id: PresetId| {
        match app.store().delete_preset(&id) {
            Ok(()) | Err(StoreError::NotFound(_)) => {
                presets.write().0.retain(|p| p.id != id);
                app.info("Rules deleted. Games played with them keep their own copy.");
            }
            Err(e) => app.error(format!("Couldn't delete the rules: {e}")),
        }
        confirming.set(None);
    };
    let (sets, edited) = presets();

    rsx! {
        main { class: "page",
            div { class: "page-header",
                h1 { "Rules" }
                p { class: "muted", "Games already started keep the rules they began with." }
            }
            div { class: "columns",
                for rules in sets {
                    div { key: "{rules.id}", class: "card",
                        div { class: "card-title",
                            h2 { "{rules.name}" }
                            if rules.builtin {
                                if edited.contains(&rules.id) {
                                    span { class: "tag", "Built in · edited" }
                                } else {
                                    span { class: "tag", "Built in" }
                                }
                            }
                        }
                        p { class: "muted", "{summary(&rules)}" }
                        if !rules.notes.is_empty() {
                            p { class: "faint", "{rules.notes}" }
                        }
                        div { class: "row",
                            Link { class: "button primary", to: Route::RuleEditor { id: rules.id.clone() }, "Edit" }
                            button {
                                onclick: {
                                    let rules = rules.clone();
                                    move |_| duplicate(rules.clone())
                                },
                                "Duplicate"
                            }
                            if !rules.builtin {
                                if confirming() == Some(rules.id.clone()) {
                                    span { class: "error", "Delete these rules?" }
                                    button {
                                        class: "danger",
                                        onclick: {
                                            let id = rules.id.clone();
                                            move |_| delete(id.clone())
                                        },
                                        "Delete"
                                    }
                                    button { class: "ghost", onclick: move |_| confirming.set(None), "Keep" }
                                } else {
                                    button {
                                        class: "ghost",
                                        onclick: {
                                            let id = rules.id.clone();
                                            move |_| confirming.set(Some(id.clone()))
                                        },
                                        "Delete…"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use meldfelt_core::presets::hand_and_foot;
    use meldfelt_core::store::Revision;

    use crate::testing::{render_route, temp_store};

    #[test]
    fn every_rule_set_can_be_edited_and_edited_built_ins_are_tagged() {
        let (_dir, store) = temp_store();
        let mine = hand_and_foot().duplicate("House rules");
        store.save_preset(&mine, &Revision::absent()).unwrap();
        let html = render_route(&store, "/rules");
        assert!(html.contains(">Hand & Foot<"), "{html}");
        assert!(
            html.contains("4 rounds + 1 optional · Hand, Knee, Foot · making book"),
            "{html}"
        );
        assert!(html.contains(">House rules<"), "{html}");
        assert_eq!(html.matches(">Built in<").count(), 2, "{html}");
        assert!(html.contains(r#"href="/rules/builtin-hf""#), "{html}");
        assert!(
            html.contains(&format!(r#"href="/rules/{}""#, mine.id)),
            "{html}"
        );
        assert_eq!(html.matches(">Edit<").count(), 3, "{html}");
        assert_eq!(html.matches(">Duplicate<").count(), 3, "{html}");
        assert_eq!(html.matches(">Delete…<").count(), 1, "custom only: {html}");

        let mut edited = hand_and_foot();
        edited.going_out_bonus = 250;
        store.save_preset(&edited, &Revision::absent()).unwrap();
        let html = render_route(&store, "/rules");
        assert!(html.contains(">Built in · edited<"), "{html}");
        assert_eq!(html.matches(">Built in<").count(), 1, "{html}");
    }
}

//! Rules: every rule set; duplicate any, edit or delete custom ones (spec §8.8).

use dioxus::prelude::*;
use hkf_core::error::StoreError;
use hkf_core::ids::PresetId;
use hkf_core::rules::RuleSet;
use hkf_core::store::Revision;

use crate::app::Route;
use crate::model::rules_form::summary;
use crate::screens::list_presets;
use crate::state::use_app;

#[component]
pub fn Rules() -> Element {
    let mut app = use_app();
    let nav = use_navigator();
    let mut presets = use_signal(move || list_presets(&mut app));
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
                presets.write().retain(|p| p.id != id);
                app.info("Rules deleted. Games played with them keep their own copy.");
            }
            Err(e) => app.error(format!("Couldn't delete the rules: {e}")),
        }
        confirming.set(None);
    };

    rsx! {
        main { class: "page",
            div { class: "page-header",
                h1 { "Rules" }
                p { class: "muted", "Built-in rules can't be changed: duplicate them to make your own." }
            }
            div { class: "columns",
                for rules in presets() {
                    div { key: "{rules.id}", class: "card",
                        div { class: "card-title",
                            h2 { "{rules.name}" }
                            if rules.builtin { span { class: "tag", "Built in" } }
                        }
                        p { class: "muted", "{summary(&rules)}" }
                        if !rules.notes.is_empty() {
                            p { class: "faint", "{rules.notes}" }
                        }
                        div { class: "row",
                            if !rules.builtin {
                                Link { class: "button primary", to: Route::RuleEditor { id: rules.id.clone() }, "Edit" }
                            }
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
    use hkf_core::presets::hand_and_foot;

    use crate::testing::{render_route, temp_store};

    #[test]
    fn rules_lists_built_ins_read_only_and_custom_ones_editable() {
        let (_dir, store) = temp_store();
        let mine = hand_and_foot().duplicate("House rules");
        store
            .save_preset(&mine, &hkf_core::store::Revision::absent())
            .unwrap();
        let html = render_route(&store, "/rules");
        assert!(html.contains(">Hand & Foot<"), "{html}");
        assert!(
            html.contains("4 rounds + 1 optional · Hand, Knee, Foot · making book"),
            "{html}"
        );
        assert!(html.contains("Built in"), "{html}");
        assert!(html.contains(">House rules<"), "{html}");
        assert!(
            html.contains(&format!(r#"href="/rules/{}""#, mine.id)),
            "{html}"
        );
        assert_eq!(
            html.matches(">Edit<").count(),
            1,
            "only the custom set: {html}"
        );
        assert_eq!(html.matches(">Duplicate<").count(), 3, "{html}");
    }
}

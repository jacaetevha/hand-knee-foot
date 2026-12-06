//! A seat: type-ahead over the roster, or add a new player on the spot.

use std::collections::HashSet;

use dioxus::prelude::*;
use meldfelt_core::ids::PlayerId;

use crate::state::use_app;

#[component]
pub fn PlayerPicker(
    label: String,
    selected: Option<PlayerId>,
    /// Players already seated elsewhere (hidden from suggestions).
    taken: Vec<PlayerId>,
    on_select: EventHandler<Option<PlayerId>>,
) -> Element {
    let mut app = use_app();
    let mut query = use_signal(String::new);

    if let Some(id) = selected {
        let name = app
            .roster
            .read()
            .roster
            .get(id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        return rsx! {
            div { class: "row",
                span { class: "tag", "{name}" }
                button { class: "ghost", "aria-label": "Clear {label}", onclick: move |_| on_select.call(None), "✕" }
            }
        };
    }

    let taken: HashSet<PlayerId> = taken.into_iter().collect();
    let text = query.read().trim().to_string();
    let roster = app.roster.read();
    let matches: Vec<(PlayerId, String)> = if text.is_empty() {
        roster
            .roster
            .active()
            .filter(|p| !taken.contains(&p.id))
            .take(6)
            .map(|p| (p.id, p.name.clone()))
            .collect()
    } else {
        roster
            .roster
            .search(&text)
            .into_iter()
            .filter(|p| !taken.contains(&p.id))
            .take(6)
            .map(|p| (p.id, p.name.clone()))
            .collect()
    };
    // An exact name match that is free to seat.
    let exact = roster
        .roster
        .find_active_by_name(&text)
        .map(|p| p.id)
        .filter(|id| !taken.contains(id));
    let exact_exists = roster.roster.find_active_by_name(&text).is_some();
    drop(roster);

    let mut add = move |name: String| {
        let store = app.store();
        let result = app.roster.write().find_or_add(&store, &name);
        match result {
            Ok(id) => {
                query.set(String::new());
                on_select.call(Some(id));
            }
            Err(message) => app.error(message),
        }
    };

    let first_match = exact
        .or(matches.first().map(|(id, _)| *id))
        .filter(|_| !text.is_empty());
    let text_for_enter = text.clone();

    rsx! {
        div { class: "stack",
            input {
                placeholder: "{label}: type a name",
                "aria-label": "{label}",
                value: "{query}",
                oninput: move |e| query.set(e.value()),
                // Enter takes the first suggestion; it only creates a player
                // when nothing matches (a typo shouldn't add "Jas" for good).
                onkeydown: move |e| {
                    if e.key() != Key::Enter || text_for_enter.is_empty() {
                        return;
                    }
                    match first_match {
                        Some(id) => {
                            query.set(String::new());
                            on_select.call(Some(id));
                        }
                        None => add(text_for_enter.clone()),
                    }
                },
            }
            div { class: "chips",
                for (id, name) in matches {
                    button { key: "{id}", class: "chip", onclick: move |_| { query.set(String::new()); on_select.call(Some(id)); }, "{name}" }
                }
                if !text.is_empty() && !exact_exists {
                    button { class: "chip selected", onclick: move |_| add(text.clone()), "＋ Add “{text}”" }
                }
            }
        }
    }
}

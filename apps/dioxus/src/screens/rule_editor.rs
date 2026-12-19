//! Rule editor: every `RuleSet` field, with the core's problems shown next
//! to the section they belong to (spec §3.1, §8.8). A built-in keeps its
//! name, has no Delete, and can be reset to the app's rules once edited
//! (rules-and-stats spec §5.2).

use dioxus::prelude::*;
use meldfelt_core::cards::Rank;
use meldfelt_core::error::{RulesField, StoreError};
use meldfelt_core::ids::{BookTypeId, PresetId};
use meldfelt_core::presets::{builtin_presets, hand_and_foot};
use meldfelt_core::rules::{BookKind, RuleSet};
use meldfelt_core::store::{Loaded, Revision, Store};

use crate::app::Route;
use crate::components::conflict::{ConflictDialog, ConflictKind};
use crate::components::inputs::{PointsInput, SignedInput, Stepper};
use crate::model::counter::pile_label;
use crate::model::rules_form::{
    KINDS, PILES, add_book_type, add_required_book, add_round, add_special_rank, kind_label,
    messages, remove_book_type, set_pile,
};
use crate::state::{AppState, use_app};

/// Rules with their revision (spec §9), or why they can't be edited.
fn load(app: &AppState, id: &PresetId) -> Result<Loaded<RuleSet>, String> {
    match app.store().load_preset(id) {
        Ok(loaded) => Ok(loaded),
        Err(StoreError::NotFound(_)) => Err("These rules don't exist any more.".into()),
        Err(e) => Err(e.to_string()),
    }
}

/// Remove a built-in's override and return the app's own rules, with no
/// revision (there is no file any more). Nothing is read back from disk.
fn reset_to_default(store: &Store, id: &PresetId) -> Result<Loaded<RuleSet>, StoreError> {
    store.reset_builtin_preset(id)?;
    let value = builtin_presets()
        .into_iter()
        .find(|p| p.id == *id)
        .ok_or_else(|| StoreError::NotBuiltin(id.to_string()))?;
    Ok(Loaded {
        value,
        revision: Revision::absent(),
    })
}

#[component]
pub fn RuleEditor(id: PresetId) -> Element {
    let mut app = use_app();
    let nav = use_navigator();
    // The rules as saved, with their revision, or why they can't be edited.
    let mut stored = use_signal(move || load(&app, &id));
    // A stand-in when there is nothing to edit; never shown.
    let mut draft = use_signal(move || {
        stored
            .peek()
            .as_ref()
            .map_or_else(|_| hand_and_foot(), |loaded| loaded.value.clone())
    });
    let mut confirm_cancel = use_signal(|| false);
    // A save that hit a change or delete made elsewhere.
    let mut conflict = use_signal(|| None::<ConflictKind>);
    // "Reset to default" asks first.
    let mut confirm_reset = use_signal(|| false);

    let loaded = stored.read().clone();
    let (saved, revision) = match loaded {
        Ok(loaded) => (loaded.value, loaded.revision),
        Err(message) => {
            return rsx! {
                main { class: "page",
                    div { class: "card",
                        h2 { "Can't edit these rules" }
                        p { class: "muted", "{message}" }
                        Link { class: "button primary", to: Route::Rules {}, "All rules" }
                    }
                }
            };
        }
    };

    let rules = draft();
    let builtin = saved.builtin;
    // Only an edited built-in has a file (its override) to reset.
    let can_reset = builtin && !revision.is_absent();
    let errors = rules.validate_all();
    let dirty = rules != saved;
    let problems = errors.len();
    let special_types: Vec<(BookTypeId, String)> = rules
        .book_types
        .iter()
        .filter(|b| b.kind == BookKind::Special)
        .map(|b| (b.id.clone(), b.label.clone()))
        .collect();
    let all_types: Vec<(BookTypeId, String)> = rules
        .book_types
        .iter()
        .map(|b| (b.id.clone(), b.label.clone()))
        .collect();
    let book_size = u32::from(rules.book_size);

    // `overwrite`: the conflict dialog's "Overwrite" or "Keep it".
    let mut save = move |overwrite: bool| {
        let rules = draft.peek().clone();
        let store = app.store();
        let result = if overwrite {
            store.save_preset_overwrite(&rules)
        } else {
            let Ok(revision) = stored.peek().as_ref().map(|l| l.revision.clone()) else {
                return;
            };
            store.save_preset(&rules, &revision)
        };
        match result {
            Ok(_) => {
                app.info(format!("Saved “{}”.", rules.name));
                nav.push(Route::Rules {});
            }
            Err(StoreError::Conflict { .. }) => conflict.set(Some(ConflictKind::Changed)),
            Err(StoreError::Deleted { .. }) => conflict.set(Some(ConflictKind::Deleted)),
            Err(e) => app.error(format!("Couldn't save the rules: {e}")),
        }
    };
    // "Reload theirs" (the edits are dropped) or "Discard".
    let theirs = move |_| match conflict.take() {
        Some(ConflictKind::Changed) => {
            let id = draft.peek().id.clone();
            match app.store().load_preset(&id) {
                Ok(loaded) => {
                    draft.set(loaded.value.clone());
                    stored.set(Ok(loaded));
                    app.info("Reloaded the saved version.");
                }
                Err(e) => app.error(format!("Couldn't reload the rules: {e}")),
            }
        }
        Some(ConflictKind::Deleted) => {
            nav.push(Route::Rules {});
        }
        None => {}
    };
    let mine = move |_| {
        conflict.set(None);
        save(true);
    };
    // Remove the override and show the app's own rules.
    let reset = move |_: MouseEvent| {
        confirm_reset.set(false);
        let id = draft.peek().id.clone();
        match reset_to_default(&app.store(), &id) {
            Ok(loaded) => {
                draft.set(loaded.value.clone());
                stored.set(Ok(loaded));
                app.info("Back to the app's rules.");
            }
            Err(e) => app.error(format!("Couldn't reset the rules: {e}")),
        }
    };

    rsx! {
        main { class: "page rule-editor",
            if let Some(kind) = conflict() {
                ConflictDialog { kind, on_theirs: theirs, on_mine: mine }
            }
            div { class: "page-header sticky",
                div {
                    h1 { "Edit rules" }
                    span { class: "muted", "Games already started keep the rules they began with." }
                }
                div { class: "row",
                    if confirm_cancel() {
                        span { class: "error", "Discard your changes?" }
                        Link { class: "button danger", to: Route::Rules {}, "Discard" }
                        button { class: "ghost", onclick: move |_| confirm_cancel.set(false), "Keep editing" }
                    } else {
                        if dirty {
                            button { class: "ghost", onclick: move |_| confirm_cancel.set(true), "Cancel" }
                        } else {
                            Link { class: "button ghost", to: Route::Rules {}, "Cancel" }
                        }
                        if problems > 0 {
                            span { class: "error",
                                if problems == 1 { "1 problem to fix" } else { "{problems} problems to fix" }
                            }
                        }
                        button { class: "primary big", disabled: problems > 0 || !dirty, onclick: move |_| save(false), "Save rules" }
                    }
                }
            }

            section { class: "card",
                h2 { "Name and notes" }
                label { class: "field",
                    "Name"
                    input { value: "{rules.name}", readonly: builtin, oninput: move |e| draft.write().name = e.value() }
                }
                if builtin {
                    p { class: "faint", "Built-in rules keep their name. Duplicate them to make a set of your own." }
                }
                Problems { messages: messages(&errors, RulesField::Name) }
                label { class: "field",
                    "Notes (shown while scoring; not enforced)"
                    textarea { value: "{rules.notes}", oninput: move |e| draft.write().notes = e.value() }
                }
                if can_reset {
                    div { class: "row",
                        if confirm_reset() {
                            span { class: "error", "Reset {saved.name} to the app's rules? Your changes to it are lost." }
                            button { class: "danger", onclick: reset, "Reset" }
                            button { class: "ghost", onclick: move |_| confirm_reset.set(false), "Keep my changes" }
                        } else {
                            button { onclick: move |_| confirm_reset.set(true), "Reset to default" }
                        }
                    }
                }
            }

            section { class: "card",
                h2 { "Rounds" }
                p { class: "muted", "Optional rounds come last; players decide at the table whether to play them." }
                div { class: "stack",
                    for (i , round) in rules.rounds.iter().copied().enumerate() {
                        div { key: "{i}", class: "row",
                            strong { class: "round-label", "Round {i + 1}" }
                            label { class: "row muted",
                                "Meld minimum"
                                PointsInput {
                                    value: round.meld_minimum,
                                    label: "Meld minimum for round {i + 1}",
                                    on_change: move |n| draft.write().rounds[i].meld_minimum = n,
                                }
                            }
                            label { class: "check",
                                input {
                                    r#type: "checkbox",
                                    checked: round.optional,
                                    onchange: move |e| draft.write().rounds[i].optional = e.checked(),
                                }
                                "Optional"
                            }
                            button {
                                class: "ghost",
                                "aria-label": "Remove round {i + 1}",
                                onclick: move |_| { draft.write().rounds.remove(i); },
                                "✕"
                            }
                        }
                    }
                }
                div { class: "row",
                    button { onclick: move |_| add_round(&mut draft.write()), "＋ Add a round" }
                }
                Problems { messages: messages(&errors, RulesField::Rounds) }
            }

            section { class: "card",
                h2 { "Piles" }
                p { class: "muted", "Each player's piles of cards, played in this order." }
                div { class: "row",
                    for pile in PILES {
                        label { class: "check",
                            input {
                                r#type: "checkbox",
                                checked: rules.piles.contains(&pile),
                                onchange: move |e| set_pile(&mut draft.write(), pile, e.checked()),
                            }
                            "{pile_label(pile)}"
                        }
                    }
                }
                Problems { messages: messages(&errors, RulesField::Piles) }
            }

            section { class: "card",
                h2 { "Books" }
                div { class: "stepper-row",
                    span { "Cards in a book" }
                    Stepper {
                        value: book_size,
                        min: 3,
                        max: 13,
                        label: "cards in a book",
                        on_change: move |n: u32| draft.write().book_size = u8::try_from(n).unwrap_or(u8::MAX),
                    }
                }
                Problems { messages: messages(&errors, RulesField::BookSize) }
                div { class: "stepper-row",
                    span { "Most wild cards in a dirty book" }
                    Stepper {
                        value: u32::from(rules.max_wilds_in_dirty),
                        max: 12,
                        label: "wild cards allowed in a dirty book",
                        on_change: move |n: u32| draft.write().max_wilds_in_dirty = u8::try_from(n).unwrap_or(u8::MAX),
                    }
                }
                Problems { messages: messages(&errors, RulesField::MaxWildsInDirty) }
                label { class: "check",
                    input {
                        r#type: "checkbox",
                        checked: rules.add_to_full_books,
                        onchange: move |e| draft.write().add_to_full_books = e.checked(),
                    }
                    "Cards can be added to a full book"
                }
            }

            section { class: "card",
                h2 { "Book types" }
                p { class: "muted",
                    "A book's bonus is added to the value of its cards. Every rule set has one Clean and one Dirty type; "
                    "a Wild card type and special-rank types (like 7s) are optional."
                }
                div { class: "stack",
                    for (i , book) in rules.book_types.iter().cloned().enumerate() {
                        div { key: "{book.id}", class: "row book-type",
                            input {
                                "aria-label": "Book type name",
                                value: "{book.label}",
                                oninput: move |e| draft.write().book_types[i].label = e.value(),
                            }
                            select {
                                "aria-label": "Kind of book",
                                onchange: move |e| {
                                    if let Some(kind) = e.value().parse::<usize>().ok().and_then(|k| KINDS.get(k)) {
                                        draft.write().book_types[i].kind = *kind;
                                    }
                                },
                                for (k , kind) in KINDS.into_iter().enumerate() {
                                    option { value: "{k}", selected: kind == book.kind, "{kind_label(kind)}" }
                                }
                            }
                            label { class: "row muted",
                                "Bonus"
                                SignedInput {
                                    value: book.points,
                                    label: "Bonus for a {book.label} book",
                                    on_change: move |n| draft.write().book_types[i].points = n,
                                }
                            }
                            label { class: "row muted",
                                "Color"
                                input {
                                    class: "short",
                                    "aria-label": "Color hint for {book.label}",
                                    value: "{book.color}",
                                    oninput: move |e| draft.write().book_types[i].color = e.value(),
                                }
                            }
                            if book.kind == BookKind::Special {
                                label { class: "check",
                                    input {
                                        r#type: "checkbox",
                                        checked: book.allow_wilds,
                                        onchange: move |e| draft.write().book_types[i].allow_wilds = e.checked(),
                                    }
                                    "Wild cards allowed"
                                }
                            }
                            button {
                                class: "ghost",
                                "aria-label": "Remove {book.label}",
                                onclick: move |_| remove_book_type(&mut draft.write(), i),
                                "✕"
                            }
                        }
                    }
                }
                div { class: "row",
                    button { onclick: move |_| add_book_type(&mut draft.write()), "＋ Add a book type" }
                }
                Problems { messages: messages(&errors, RulesField::BookTypes) }
            }

            section { class: "card",
                h2 { "Special ranks" }
                p { class: "muted", "A book of one of these ranks counts as its special type instead of clean or dirty." }
                div { class: "stack",
                    for (i , special) in rules.special_ranks.iter().cloned().enumerate() {
                        div { key: "{i}", class: "row",
                            select {
                                "aria-label": "Rank",
                                onchange: move |e| {
                                    if let Some(rank) = e.value().parse::<usize>().ok().and_then(|r| Rank::ALL.get(r)) {
                                        draft.write().special_ranks[i].rank = *rank;
                                    }
                                },
                                for (r , rank) in Rank::ALL.into_iter().enumerate() {
                                    option { value: "{r}", selected: rank == special.rank, "{rank.label()}s" }
                                }
                            }
                            span { class: "muted", "make a" }
                            BookTypeSelect {
                                choices: special_types.clone(),
                                selected: special.book_type.clone(),
                                missing: all_types
                                    .iter()
                                    .find(|(id, _)| *id == special.book_type)
                                    .map_or("(missing)".to_string(), |(_, name)| format!("{name} (not special)")),
                                label: "Book type for this rank",
                                on_change: move |id| draft.write().special_ranks[i].book_type = id,
                            }
                            span { class: "muted", "book" }
                            button {
                                class: "ghost",
                                "aria-label": "Remove this rank",
                                onclick: move |_| { draft.write().special_ranks.remove(i); },
                                "✕"
                            }
                        }
                    }
                }
                div { class: "row",
                    button {
                        disabled: special_types.is_empty(),
                        title: if special_types.is_empty() { "Add a special-rank book type first" } else { "" },
                        onclick: move |_| { add_special_rank(&mut draft.write()); },
                        "＋ Add a special rank"
                    }
                }
                Problems { messages: messages(&errors, RulesField::SpecialRanks) }
            }

            section { class: "card",
                h2 { "Making book" }
                p { class: "muted", "Books a team must have before it may go out. Leave empty for no requirement." }
                div { class: "stack",
                    for (i , required) in rules.required_books.iter().cloned().enumerate() {
                        div { key: "{i}", class: "row",
                            Stepper {
                                value: u32::from(required.count),
                                min: 1,
                                max: 9,
                                label: "books needed",
                                on_change: move |n: u32| draft.write().required_books[i].count = u8::try_from(n).unwrap_or(u8::MAX),
                            }
                            span { class: "muted", "×" }
                            BookTypeSelect {
                                choices: all_types.clone(),
                                selected: required.book_type.clone(),
                                missing: "(missing)",
                                label: "Required book type",
                                on_change: move |id| draft.write().required_books[i].book_type = id,
                            }
                            button {
                                class: "ghost",
                                "aria-label": "Remove this requirement",
                                onclick: move |_| { draft.write().required_books.remove(i); },
                                "✕"
                            }
                        }
                    }
                }
                div { class: "row",
                    button {
                        disabled: rules.required_books.len() >= rules.book_types.len(),
                        onclick: move |_| { add_required_book(&mut draft.write()); },
                        "＋ Require a book"
                    }
                }
                Problems { messages: messages(&errors, RulesField::RequiredBooks) }
            }

            section { class: "card",
                h2 { "Scoring" }
                div { class: "score-grid",
                    ValueField { label: "Joker", value: rules.card_values.joker, on_change: move |n| draft.write().card_values.joker = n }
                    ValueField { label: "2 (wild)", value: rules.card_values.two, on_change: move |n| draft.write().card_values.two = n }
                    ValueField { label: "Ace", value: rules.card_values.ace, on_change: move |n| draft.write().card_values.ace = n }
                    ValueField { label: "8 to King", value: rules.card_values.eight_to_king, on_change: move |n| draft.write().card_values.eight_to_king = n }
                    ValueField { label: "4 to 7", value: rules.card_values.four_to_seven, on_change: move |n| draft.write().card_values.four_to_seven = n }
                    ValueField { label: "Black 3", value: rules.card_values.black_three, on_change: move |n| draft.write().card_values.black_three = n }
                    ValueField { label: "Red 3 laid down", value: rules.red_three.laid_down, on_change: move |n| draft.write().red_three.laid_down = n }
                    ValueField { label: "Red 3 caught in hand", value: rules.red_three.caught, on_change: move |n| draft.write().red_three.caught = n }
                    ValueField { label: "Going out bonus", value: rules.going_out_bonus, on_change: move |n| draft.write().going_out_bonus = n }
                    ValueField { label: "Going down first bonus", value: rules.going_down_first_bonus, on_change: move |n| draft.write().going_down_first_bonus = n }
                }
                h3 { "Black 3 meld bonus" }
                p { class: "muted",
                    "For black 3s melded when going out, three or four at a time; their card points are added too. "
                    "A count worth 0 can't be melded. 0 and 0 turns the meld off."
                }
                div { class: "score-grid",
                    ValueField { label: "3 black 3s", value: rules.black_three_meld.three, on_change: move |n| draft.write().black_three_meld.three = n }
                    ValueField { label: "4 black 3s", value: rules.black_three_meld.four, on_change: move |n| draft.write().black_three_meld.four = n }
                }
            }
        }
    }
}

/// The core's messages for one section, if any.
#[component]
fn Problems(messages: Vec<String>) -> Element {
    rsx! {
        if !messages.is_empty() {
            // Announced as it appears, so a screen reader hears what broke.
            ul { class: "issues", role: "alert",
                for message in messages {
                    li { "{message}" }
                }
            }
        }
    }
}

#[component]
fn ValueField(label: String, value: i32, on_change: EventHandler<i32>) -> Element {
    rsx! {
        label { class: "stepper-row",
            span { "{label}" }
            SignedInput { value, label: label.clone(), on_change }
        }
    }
}

#[component]
fn BookTypeSelect(
    choices: Vec<(BookTypeId, String)>,
    selected: BookTypeId,
    label: String,
    /// What to show when `selected` isn't one of `choices`.
    missing: String,
    on_change: EventHandler<BookTypeId>,
) -> Element {
    // A choice that isn't allowed here still shows, so the problem message
    // next to it makes sense.
    let known = choices.iter().any(|(id, _)| *id == selected);
    rsx! {
        select {
            "aria-label": "{label}",
            onchange: move |e| on_change.call(BookTypeId::new(e.value())),
            if !known {
                option { value: "{selected}", selected: true, "{missing}" }
            }
            for (id , name) in choices {
                option { value: "{id}", selected: id == selected, "{name}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use meldfelt_core::error::StoreError;
    use meldfelt_core::presets::{hand_and_foot, hand_knee_and_foot};
    use meldfelt_core::store::Revision;

    use super::reset_to_default;
    use crate::testing::{render_route, temp_store};

    #[test]
    fn the_editor_shows_every_section_for_custom_rules() {
        let (_dir, store) = temp_store();
        let mine = hand_knee_and_foot().duplicate("House rules");
        store.save_preset(&mine, &Revision::absent()).unwrap();
        let html = render_route(&store, &format!("/rules/{}", mine.id));
        for text in [
            "Edit rules",
            r#"value="House rules""#,
            "Round 5",
            ">Knee<",
            "Cards in a book",
            "Cards can be added to a full book",
            r#"value="Wild""#,
            "Wild cards allowed",
            ">7s<",
            "Making book",
            "Going down first bonus",
            "Black 3 meld bonus",
            "3 black 3s",
            "4 black 3s",
            "0 and 0 turns the meld off.",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
        assert!(
            !html.contains("readonly"),
            "custom names can change: {html}"
        );
        assert!(!html.contains("Reset to default"), "{html}");
        // Nothing changed yet, so there is nothing to save.
        assert!(html.contains(r#"class="primary big" disabled"#), "{html}");
        assert!(!html.contains("problem"), "{html}");
    }

    #[test]
    fn built_in_rules_open_in_the_editor() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/rules/builtin-hkf");
        assert!(html.contains("Edit rules"), "{html}");
        assert!(html.contains(r#"value="Hand, Knee & Foot""#), "{html}");
        let html = render_route(&store, "/rules/no-such-rules");
        assert!(html.contains("don't exist"), "{html}");
    }

    #[test]
    fn a_built_in_keeps_its_name_and_offers_reset_once_edited() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/rules/builtin-hf");
        assert!(html.contains("Edit rules"), "{html}");
        assert!(html.contains(r#"value="Hand & Foot""#), "{html}");
        assert!(html.contains("readonly"), "{html}");
        assert!(
            !html.contains("Reset to default"),
            "nothing to reset yet: {html}"
        );

        let mut edited = hand_and_foot();
        edited.going_out_bonus = 250;
        store.save_preset(&edited, &Revision::absent()).unwrap();
        let html = render_route(&store, "/rules/builtin-hf");
        assert!(html.contains("Reset to default"), "{html}");
        assert!(html.contains(r#"value="250""#), "{html}");
    }

    #[test]
    fn reset_returns_the_app_rules_with_no_revision() {
        let (_dir, store) = temp_store();
        let mut edited = hand_and_foot();
        edited.going_out_bonus = 250;
        store.save_preset(&edited, &Revision::absent()).unwrap();

        let reset = reset_to_default(&store, &edited.id).unwrap();
        assert_eq!(reset.value, hand_and_foot());
        assert!(reset.revision.is_absent());
        let listing = store.list_presets().unwrap();
        assert!(listing.edited.is_empty(), "the override is gone");
    }

    #[test]
    fn reset_refuses_a_custom_rule_set() {
        let (_dir, store) = temp_store();
        let mine = hand_and_foot().duplicate("House rules");
        store.save_preset(&mine, &Revision::absent()).unwrap();
        assert!(matches!(
            reset_to_default(&store, &mine.id),
            Err(StoreError::NotBuiltin(_))
        ));
    }
}

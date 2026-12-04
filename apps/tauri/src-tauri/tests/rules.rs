mod common;

use hkf_core::error::RulesField;
use hkf_core::ids::PresetId;
use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};
use hkf_core::rules::RuleSet;
use hkf_core::store::Revision;
use hkf_tauri::api;
use hkf_tauri::error::{ErrorDetails, ErrorKind, RulesProblem};

fn problem(field: RulesField, message: &str) -> RulesProblem {
    RulesProblem {
        field,
        message: message.into(),
    }
}

fn with_notes(rules: &RuleSet, notes: &str) -> RuleSet {
    RuleSet {
        notes: notes.into(),
        ..rules.clone()
    }
}

#[test]
fn the_rules_list_has_a_summary_for_each() {
    let (_dir, state) = common::state();
    let list = api::rules_list(&state).unwrap();
    let cards: Vec<(&str, &str)> = list
        .presets
        .iter()
        .map(|c| (c.rules.name.as_str(), c.summary.as_str()))
        .collect();
    assert_eq!(
        cards,
        [
            ("Hand & Foot", "4 rounds · Hand, Foot"),
            (
                "Hand, Knee & Foot",
                "4 rounds + 1 optional · Hand, Knee, Foot · making book"
            ),
        ]
    );
    assert!(list.notices.is_empty());
}

#[test]
fn duplicating_saves_an_editable_copy() {
    let (_dir, state) = common::state();
    let original = hand_knee_and_foot();
    let copy = api::duplicate_preset(&state, original.clone()).unwrap();
    assert_eq!(copy.name, "Hand, Knee & Foot (copy)");
    assert!(!copy.builtin);
    assert_ne!(copy.id, original.id);

    let loaded = api::load_preset(&state, copy.id.clone()).unwrap();
    assert_eq!(loaded.value, copy);
    assert!(!loaded.revision.is_absent());

    let list = api::rules_list(&state).unwrap();
    assert_eq!(list.presets.len(), 3);
    assert_eq!(list.presets[2].rules, copy);
}

#[test]
fn built_in_rules_cannot_be_loaded_saved_or_deleted() {
    let (_dir, state) = common::state();
    let id = PresetId::new("builtin-hkf");
    let errors = [
        api::load_preset(&state, id.clone()).unwrap_err(),
        api::delete_preset(&state, id).unwrap_err(),
        api::save_preset(&state, hand_and_foot(), Revision::absent()).unwrap_err(),
    ];
    for err in errors {
        assert_eq!(err.kind, ErrorKind::BuiltinReadOnly);
        assert_eq!(err.message, "built-in presets cannot be changed or deleted");
    }
}

#[test]
fn saving_checks_the_revision() {
    let (_dir, state) = common::state();
    let copy = api::duplicate_preset(&state, hand_and_foot()).unwrap();
    let r1 = api::load_preset(&state, copy.id.clone()).unwrap().revision;

    let saved = api::save_preset(&state, with_notes(&copy, "a"), r1.clone()).unwrap();
    assert_ne!(saved.revision, r1);

    let err = api::save_preset(&state, with_notes(&copy, "b"), r1).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Conflict);
    assert!(
        err.message
            .ends_with("was changed by another window or app"),
        "{}",
        err.message
    );
    assert_eq!(err.details, None);

    let overwritten = api::save_preset_overwrite(&state, with_notes(&copy, "b")).unwrap();
    let loaded = api::load_preset(&state, copy.id).unwrap();
    assert_eq!(loaded.value.notes, "b");
    assert_eq!(loaded.revision, overwritten.revision);
}

#[test]
fn saving_after_a_delete_is_deleted_and_overwrite_keeps_it() {
    let (_dir, state) = common::state();
    let copy = api::duplicate_preset(&state, hand_and_foot()).unwrap();
    let loaded = api::load_preset(&state, copy.id.clone()).unwrap();
    api::delete_preset(&state, copy.id.clone()).unwrap();

    let err = api::save_preset(&state, copy.clone(), loaded.revision).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Deleted);

    api::save_preset_overwrite(&state, copy.clone()).unwrap();
    assert_eq!(
        api::load_preset(&state, copy.id.clone()).unwrap().value,
        copy
    );
}

#[test]
fn invalid_rules_come_back_with_every_problem() {
    let (_dir, state) = common::state();
    let copy = api::duplicate_preset(&state, hand_and_foot()).unwrap();
    let loaded = api::load_preset(&state, copy.id.clone()).unwrap();
    let broken = RuleSet {
        name: String::new(),
        rounds: Vec::new(),
        ..copy.clone()
    };

    let err = api::save_preset(&state, broken, loaded.revision).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Rules);
    assert_eq!(err.message, "the rule set needs a name");
    assert_eq!(
        err.details,
        Some(ErrorDetails::Rules {
            rules: vec![
                problem(RulesField::Name, "the rule set needs a name"),
                problem(RulesField::Rounds, "the rule set needs at least one round"),
            ],
        })
    );
    assert_eq!(
        api::load_preset(&state, copy.id).unwrap().value.name,
        copy.name
    );
}

#[test]
fn check_rules_lists_every_problem_by_field() {
    assert_eq!(api::check_rules(hand_and_foot()).unwrap(), []);
    let rules = RuleSet {
        name: String::new(),
        book_size: 2,
        max_wilds_in_dirty: 1,
        ..hand_and_foot()
    };
    assert_eq!(
        api::check_rules(rules).unwrap(),
        [
            problem(RulesField::Name, "the rule set needs a name"),
            problem(RulesField::BookSize, "a book must have at least 3 cards"),
        ]
    );
}

#[test]
fn deleting_a_preset_keeps_its_games() {
    let (_dir, state) = common::state();
    let copy = api::duplicate_preset(&state, hand_and_foot()).unwrap();
    let game = common::started(&state, copy.clone());
    api::delete_preset(&state, copy.id.clone()).unwrap();
    let loaded = api::load_game(&state, game.value.id).unwrap();
    assert_eq!(loaded.value.rules.name, copy.name);
    api::delete_preset(&state, copy.id).unwrap();
}

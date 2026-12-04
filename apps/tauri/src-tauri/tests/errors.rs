use hkf_core::error::{Field, GameError, RulesError, StoreError, ValidationError, ValidationIssue};
use hkf_core::ids::PlayerId;
use hkf_tauri::change::{GameChange, RosterChange};
use hkf_tauri::error::CommandError;
use serde_json::json;

#[test]
fn errors_serialize_as_kind_message_details() {
    let not_found = CommandError::from(StoreError::NotFound("x.json".into()));
    assert_eq!(
        serde_json::to_value(not_found).unwrap(),
        json!({"kind": "not_found", "message": "x.json not found", "details": null})
    );

    let invalid = CommandError::from(GameError::Validation(ValidationError(vec![
        ValidationIssue {
            team: None,
            field: Field::Entries,
            message: "x".into(),
        },
    ])));
    let value = serde_json::to_value(invalid).unwrap();
    assert_eq!(value["kind"], "validation");
    assert_eq!(value["details"]["issues"].as_array().unwrap().len(), 1);
}

#[test]
fn game_changes_read_tagged_json() {
    let read = |s: &str| serde_json::from_str::<GameChange>(s).unwrap();
    assert_eq!(read(r#"{"kind":"finish"}"#), GameChange::Finish);
    assert_eq!(
        read(r#"{"kind":"edit_round","index":0,"entries":[]}"#),
        GameChange::EditRound {
            index: 0,
            entries: vec![]
        }
    );
    assert_eq!(
        read(r#"{"kind":"record_round","entries":[]}"#),
        GameChange::RecordRound { entries: vec![] }
    );
}

#[test]
fn roster_changes_read_tagged_json() {
    let read = |s: &str| serde_json::from_str::<RosterChange>(s).unwrap();
    let id = PlayerId::new();
    assert_eq!(
        read(r#"{"kind":"add","name":"Jo"}"#),
        RosterChange::Add { name: "Jo".into() }
    );
    assert_eq!(
        read(&format!(r#"{{"kind":"rename","id":"{id}","name":"Jo"}}"#)),
        RosterChange::Rename {
            id,
            name: "Jo".into()
        }
    );
    assert_eq!(
        read(&format!(
            r#"{{"kind":"set_archived","id":"{id}","archived":true}}"#
        )),
        RosterChange::SetArchived { id, archived: true }
    );
}

#[test]
fn rules_errors_carry_every_problem() {
    let err = CommandError::invalid_rules(&[RulesError::EmptyName, RulesError::NoRounds]);
    assert_eq!(
        serde_json::to_value(err).unwrap(),
        json!({
            "kind": "rules",
            "message": "the rule set needs a name",
            "details": {"rules": [
                {"field": "name", "message": "the rule set needs a name"},
                {"field": "rounds", "message": "the rule set needs at least one round"}
            ]}
        })
    );
}

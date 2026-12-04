mod common;

use hkf_tauri::api;
use hkf_tauri::error::ErrorKind;

#[test]
fn players_are_added_once_and_found_by_name() {
    let (_dir, state) = common::state();
    let first = api::find_or_add_player(&state, "Jason".into()).unwrap();
    let second = api::find_or_add_player(&state, "jason".into()).unwrap();
    assert_eq!(first.id, second.id);
    let roster = api::roster(&state).unwrap();
    assert_eq!(roster.active().count(), 1);
    assert_eq!(second.roster, roster);
}

#[test]
fn blank_names_are_refused() {
    let (_dir, state) = common::state();
    let err = api::find_or_add_player(&state, "   ".into()).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Roster);
    assert_eq!(err.message, "a player needs a name");
}

mod common;

use hkf_core::ids::PlayerId;
use hkf_core::presets::hand_and_foot;
use hkf_tauri::api;
use hkf_tauri::change::{GameChange, RosterChange};
use hkf_tauri::error::ErrorKind;

#[test]
fn roster_changes_add_rename_and_archive() {
    let (dir, state) = common::state();
    let roster = api::change_roster(&state, RosterChange::Add { name: "Ann".into() }).unwrap();
    let active: Vec<_> = roster.active().collect();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].name, "Ann");
    let id = active[0].id;

    let roster = api::change_roster(
        &state,
        RosterChange::Rename {
            id,
            name: "Annie".into(),
        },
    )
    .unwrap();
    assert_eq!(roster.get(id).unwrap().name, "Annie");

    let roster =
        api::change_roster(&state, RosterChange::SetArchived { id, archived: true }).unwrap();
    assert!(roster.get(id).unwrap().archived);
    assert_eq!(roster, api::roster(&state).unwrap());
    assert_eq!(api::roster(&common::reload(&dir)).unwrap(), roster);
}

#[test]
fn refused_roster_changes_say_why() {
    let (_dir, state) = common::state();
    let refused = |change: RosterChange, message: &str| {
        let err = api::change_roster(&state, change).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Roster);
        assert_eq!(err.message, message);
    };
    refused(
        RosterChange::Add { name: "   ".into() },
        "a player needs a name",
    );
    api::change_roster(&state, RosterChange::Add { name: "Ann".into() }).unwrap();
    refused(
        RosterChange::Add { name: "ann".into() },
        "there is already a player named ann",
    );
    refused(
        RosterChange::Rename {
            id: PlayerId::new(),
            name: "Jo".into(),
        },
        "player not found",
    );
    assert_eq!(api::roster(&state).unwrap().players.len(), 1);
}

#[test]
fn stats_count_finished_games_and_filter_by_rules() {
    let (_dir, state) = common::state();
    let game = common::started(&state, hand_and_foot());
    let entries = common::blank(&game.value);
    let played = api::change_game(
        &state,
        game.value,
        game.revision,
        GameChange::RecordRound { entries },
    )
    .unwrap();
    api::change_game(&state, played.value, played.revision, GameChange::Finish).unwrap();

    let table = api::stats(&state, None).unwrap();
    let mut names: Vec<&str> = table.rows.iter().map(|r| r.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["Ann", "Bo", "Cy", "Di"]);
    for row in &table.rows {
        assert_eq!(row.games, 1);
        assert_eq!(row.wins, 1, "a tie: everyone shares the win");
        assert_eq!(row.win_rate, "100%");
    }
    assert_eq!(table.rules_played, ["Hand & Foot"]);
    assert!(table.notices.is_empty());

    let filtered = api::stats(&state, Some("Hand, Knee & Foot".into())).unwrap();
    assert!(filtered.rows.is_empty());
    assert_eq!(filtered.rules_played, ["Hand & Foot"]);
}

#[test]
fn stats_without_finished_games_are_empty() {
    let (_dir, state) = common::state();
    common::started(&state, hand_and_foot());
    let table = api::stats(&state, None).unwrap();
    assert!(table.rows.is_empty());
    assert!(table.rules_played.is_empty());
    assert!(table.notices.is_empty());
}

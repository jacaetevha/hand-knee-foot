mod common;

use hkf_app::history::HistoryTeam;
use hkf_core::book::BookEntry;
use hkf_core::cards::Rank;
use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};
use hkf_tauri::api;
use hkf_tauri::change::GameChange;

#[test]
fn history_lists_games_newest_first() {
    let (_dir, state) = common::state();
    let hf = common::started(&state, hand_and_foot());
    let hkf = common::started(&state, hand_knee_and_foot());
    let entries = common::blank(&hf.value);
    api::change_game(
        &state,
        hf.value.clone(),
        hf.revision,
        GameChange::RecordRound { entries },
    )
    .unwrap();

    let history = api::history(&state).unwrap();
    assert!(history.notices.is_empty(), "{:?}", history.notices);
    let rows = history.rows;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, hf.value.id);
    assert_eq!(rows[0].status, "Round 2 of 4");
    assert_eq!(rows[1].id, hkf.value.id);
    assert_eq!(rows[1].rules, "Hand, Knee & Foot");
    assert_eq!(rows[1].status, "Round 1 of 4 (+1 optional)");
    assert!(rows.iter().all(|r| !r.finished));
    let names: Vec<&str> = rows[1].teams.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Ann & Bo", "Cy & Di"]);
    let totals: Vec<&str> = rows[1].teams.iter().map(|t| t.total.as_str()).collect();
    assert_eq!(totals, ["0", "0"]);
    assert!(rows[1].teams.iter().all(|t| !t.winner));
}

#[test]
fn finished_games_show_the_winner() {
    let (_dir, state) = common::state();
    let game = common::started(&state, hand_and_foot());
    let mut entries = common::blank(&game.value);
    entries[1].books.push(BookEntry::clean(Rank::King));
    let played = api::change_game(
        &state,
        game.value,
        game.revision,
        GameChange::RecordRound { entries },
    )
    .unwrap();
    api::change_game(&state, played.value, played.revision, GameChange::Finish).unwrap();

    let rows = api::history(&state).unwrap().rows;
    assert_eq!(rows[0].status, "Finished");
    assert!(rows[0].finished);
    assert_eq!(
        rows[0].teams[0],
        HistoryTeam {
            name: "Cy & Di".into(),
            total: "570".into(),
            winner: true,
        }
    );
    assert_eq!(
        rows[0].teams[1],
        HistoryTeam {
            name: "Ann & Bo".into(),
            total: "0".into(),
            winner: false,
        }
    );
}

#[test]
fn history_reports_unreadable_games() {
    let (dir, state) = common::state();
    std::fs::write(dir.path().join("games").join("junk.json"), "not json").unwrap();
    let history = api::history(&state).unwrap();
    assert_eq!(
        history.notices,
        ["A saved game was unreadable and was set aside as junk.json."]
    );
    assert!(history.rows.is_empty());
    assert!(api::history(&state).unwrap().notices.is_empty());
}

#[test]
fn deleting_a_game_removes_it_and_a_missing_one_is_fine() {
    let (_dir, state) = common::state();
    let id = common::started(&state, hand_and_foot()).value.id;
    api::delete_game(&state, id).unwrap();
    assert!(api::history(&state).unwrap().rows.is_empty());
    assert!(api::home(&state).unwrap().resume.is_none());
    api::delete_game(&state, id).unwrap();
}

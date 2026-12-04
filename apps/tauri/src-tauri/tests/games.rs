mod common;

use hkf_core::book::BookEntry;
use hkf_core::cards::Rank;
use hkf_core::error::{Field, RulesField};
use hkf_core::game::{GamePhase, Standing};
use hkf_core::ids::GameId;
use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};
use hkf_tauri::api;
use hkf_tauri::change::GameChange;
use hkf_tauri::error::{ErrorDetails, ErrorKind, RulesProblem};
use hkf_tauri::view::NewTeam;

#[test]
fn home_without_games_has_nothing_to_resume() {
    let (_dir, state) = common::state();
    let home = api::home(&state).unwrap();
    assert!(home.resume.is_none());
    assert!(home.notices.is_empty());
}

#[test]
fn home_resumes_the_latest_unfinished_game() {
    let (_dir, state) = common::state();
    let game = common::started(&state, hand_and_foot());
    let resume = api::home(&state).unwrap().resume.unwrap();
    assert_eq!(resume.id, game.value.id);
    assert_eq!(resume.progress, "Round 1 of 4");
    let labels: Vec<&str> = resume.teams.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, ["Ann & Bo", "Cy & Di"]);
}

#[test]
fn home_reports_unreadable_and_newer_games() {
    let (dir, state) = common::state();
    let games = dir.path().join("games");
    std::fs::write(games.join("junk.json"), "not json").unwrap();
    std::fs::write(
        games.join("newer.json"),
        r#"{"schema_version": 99, "data": {}}"#,
    )
    .unwrap();
    let home = api::home(&state).unwrap();
    assert!(
        home.notices
            .contains(&"A saved game was unreadable and was set aside as junk.json.".to_string()),
        "{:?}",
        home.notices
    );
    let newer = "1 saved game(s) are from a newer version of the app and are hidden.".to_string();
    assert!(home.notices.contains(&newer), "{:?}", home.notices);
    assert!(!api::home(&state).unwrap().notices.contains(&newer));
}

#[test]
fn presets_list_both_builtins() {
    let (_dir, state) = common::state();
    let presets = api::list_presets(&state).unwrap();
    let names: Vec<&str> = presets.presets.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Hand & Foot", "Hand, Knee & Foot"]);
    assert!(presets.notices.is_empty());
}

#[test]
fn starting_a_game_saves_it() {
    let (_dir, state) = common::state();
    let game = common::started(&state, hand_knee_and_foot());
    assert_eq!(api::load_game(&state, game.value.id).unwrap(), game);
}

#[test]
fn a_game_needs_two_teams() {
    let (_dir, state) = common::state();
    let ids = common::players(&state, &["Ann", "Bo"]);
    let err = api::start_game(
        &state,
        hand_and_foot(),
        vec![NewTeam {
            name: "Ann & Bo".into(),
            players: ids,
        }],
    )
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Game);
    assert_eq!(err.message, "a game needs at least two teams");
}

#[test]
fn rule_problems_come_back_by_field() {
    let (_dir, state) = common::state();
    let ids = common::players(&state, &["Ann", "Bo"]);
    let mut rules = hand_and_foot();
    rules.name = String::new();
    let teams = vec![
        NewTeam {
            name: "A".into(),
            players: vec![ids[0]],
        },
        NewTeam {
            name: "B".into(),
            players: vec![ids[1]],
        },
    ];
    let err = api::start_game(&state, rules, teams).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Rules);
    assert_eq!(
        err.details,
        Some(ErrorDetails::Rules {
            rules: vec![RulesProblem {
                field: RulesField::Name,
                message: "the rule set needs a name".into(),
            }],
        })
    );
}

#[test]
fn a_missing_game_is_not_found() {
    let (_dir, state) = common::state();
    let err = api::load_game(&state, GameId::new()).unwrap_err();
    assert_eq!(err.kind, ErrorKind::NotFound);
    assert!(err.message.ends_with(".json not found"), "{}", err.message);
}

#[test]
fn rounds_are_recorded_edited_and_the_game_finished() {
    let (_dir, state) = common::state();
    let game = common::started(&state, hand_and_foot());
    let teams = game.value.team_ids();

    let recorded = api::change_game(
        &state,
        game.value.clone(),
        game.revision,
        GameChange::RecordRound {
            entries: common::blank(&game.value),
        },
    )
    .unwrap();
    assert_eq!(recorded.value.rounds.len(), 1);

    let mut entries = common::blank(&recorded.value);
    entries[1].books.push(BookEntry::clean(Rank::King));
    let edited = api::change_game(
        &state,
        recorded.value,
        recorded.revision,
        GameChange::EditRound { index: 0, entries },
    )
    .unwrap();
    let view = api::game_view(&state, edited.value.clone()).unwrap();
    assert_eq!(view.totals, [0, 570]);

    let finished =
        api::change_game(&state, edited.value, edited.revision, GameChange::Finish).unwrap();
    let view = api::game_view(&state, finished.value).unwrap();
    assert!(view.finished);
    assert_eq!(view.phase, GamePhase::Finished);
    assert_eq!(view.winners, [teams[1]]);
}

#[test]
fn an_invalid_round_lists_its_issues() {
    let (_dir, state) = common::state();
    let game = common::started(&state, hand_and_foot());
    let mut entries = common::blank(&game.value);
    entries[0].books.push(BookEntry::wild(5, 2));
    let err = api::change_game(
        &state,
        game.value.clone(),
        game.revision,
        GameChange::RecordRound { entries },
    )
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Validation);
    assert_eq!(err.message, "the round has 1 problem(s)");
    match err.details {
        Some(ErrorDetails::Issues { issues }) => {
            assert_eq!(issues.len(), 1);
            assert_eq!(issues[0].field, Field::Book { index: 0 });
            assert_eq!(issues[0].team, Some(game.value.teams[0].id));
        }
        other => panic!("expected issues, got {other:?}"),
    }
    let saved = api::load_game(&state, game.value.id).unwrap();
    assert!(saved.value.rounds.is_empty());
}

#[test]
fn a_game_without_rounds_cant_be_finished() {
    let (_dir, state) = common::state();
    let game = common::started(&state, hand_and_foot());
    let err = api::change_game(&state, game.value, game.revision, GameChange::Finish).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Game);
    assert_eq!(err.message, "record at least one round before finishing");
}

#[test]
fn a_stale_copy_is_a_conflict_that_carries_ours() {
    let (_dir, state) = common::state();
    let game = common::started(&state, hand_and_foot());
    let a = api::load_game(&state, game.value.id).unwrap();
    let b = api::load_game(&state, game.value.id).unwrap();
    api::change_game(
        &state,
        a.value.clone(),
        a.revision,
        GameChange::RecordRound {
            entries: common::blank(&a.value),
        },
    )
    .unwrap();
    let err = api::change_game(
        &state,
        b.value.clone(),
        b.revision,
        GameChange::RecordRound {
            entries: common::blank(&b.value),
        },
    )
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Conflict);
    assert_eq!(err.message, "This game was changed somewhere else.");
    let pending = match err.details {
        Some(ErrorDetails::Pending { pending }) => *pending,
        other => panic!("expected pending, got {other:?}"),
    };
    assert_eq!(pending.rounds.len(), 1);
    let overwritten = api::overwrite_game(&state, pending).unwrap();
    assert_eq!(api::load_game(&state, game.value.id).unwrap(), overwritten);
}

#[test]
fn a_deleted_game_can_be_kept() {
    let (_dir, state) = common::state();
    let game = common::started(&state, hand_and_foot());
    let recorded = api::change_game(
        &state,
        game.value.clone(),
        game.revision,
        GameChange::RecordRound {
            entries: common::blank(&game.value),
        },
    )
    .unwrap();
    state.store.delete_game(game.value.id).unwrap();
    let err = api::change_game(
        &state,
        recorded.value,
        recorded.revision,
        GameChange::Finish,
    )
    .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Deleted);
    assert_eq!(err.message, "This game was deleted somewhere else.");
    let pending = match err.details {
        Some(ErrorDetails::Pending { pending }) => *pending,
        other => panic!("expected pending, got {other:?}"),
    };
    let kept = api::overwrite_game(&state, pending).unwrap();
    let loaded = api::load_game(&state, game.value.id).unwrap();
    assert_eq!(loaded, kept);
    assert!(loaded.value.is_finished());
}

#[test]
fn the_view_labels_ranks_and_scores() {
    let (_dir, state) = common::state();
    let game = common::started(&state, hand_and_foot());
    let teams = game.value.team_ids();
    let mut entries = common::blank(&game.value);
    entries[0].held_points = 40;
    entries[1].books.push(BookEntry::clean(Rank::King));
    let played = api::change_game(
        &state,
        game.value,
        game.revision,
        GameChange::RecordRound { entries },
    )
    .unwrap();
    let view = api::game_view(&state, played.value).unwrap();
    assert_eq!(
        view.standings[0],
        Standing {
            team: teams[1],
            total: 570,
            rank: 1,
        }
    );
    assert_eq!(
        view.standings[1],
        Standing {
            team: teams[0],
            total: -40,
            rank: 2,
        }
    );
    assert_eq!(view.rounds, [[-40, 570]]);
    assert_eq!(view.totals, [-40, 570]);
    assert_eq!(view.progress, "Round 2 of 4");
    assert_eq!(view.meld_minimum, Some(90));
    assert_eq!(view.teams[0].players, "Ann & Bo");
    assert!(view.winners.is_empty());
}

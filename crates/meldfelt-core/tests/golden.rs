//! Full sample games with hand-checked totals.

use chrono::{DateTime, TimeZone, Utc};
use meldfelt_core::Points;
use meldfelt_core::book::BookEntry;
use meldfelt_core::cards::Rank;
use meldfelt_core::game::{Game, GamePhase, Team};
use meldfelt_core::ids::{PlayerId, TeamId};
use meldfelt_core::presets::{hand_and_foot, hand_knee_and_foot};
use meldfelt_core::rules::RuleSet;
use meldfelt_core::scoring::RoundEntry;

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 2, 19, 0, 0).unwrap()
}

fn start(rules: RuleSet) -> (Game, TeamId, TeamId) {
    let teams = vec![
        Team::new("Jason & Kim", vec![PlayerId::new(), PlayerId::new()]),
        Team::new("Pat & Lee", vec![PlayerId::new(), PlayerId::new()]),
    ];
    let (a, b) = (teams[0].id, teams[1].id);
    (Game::new(rules, teams, now()).unwrap(), a, b)
}

/// Record a round and check each team's round score.
fn play(game: &mut Game, a: RoundEntry, b: RoundEntry, expected: (Points, Points)) {
    let (ta, tb) = (a.team, b.team);
    let index = game.rounds.len();
    game.record_round(vec![a, b], now()).unwrap();
    assert_eq!(
        game.round_score(index, ta).unwrap().total,
        expected.0,
        "round {} team A",
        index + 1
    );
    assert_eq!(
        game.round_score(index, tb).unwrap().total,
        expected.1,
        "round {} team B",
        index + 1
    );
}

#[test]
fn hand_and_foot_full_game() {
    let (mut game, a, b) = start(hand_and_foot());

    // R1 A: 570 + 390 + 100 (red 3) + 85 + 100 (out) = 1245
    //    B: 640 − 100 (caught) + 60 − 135 = 465
    play(
        &mut game,
        RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Eight),
                BookEntry::dirty(Rank::King, 2, 0),
            ],
            red_threes_laid: 1,
            other_table_points: 85,
            went_out: true,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: vec![BookEntry::clean(Rank::Ace)],
            red_threes_caught: 1,
            other_table_points: 60,
            held_points: 135,
            ..RoundEntry::empty(b)
        },
        (1245, 465),
    );
    // R2 A: 410 (dirty Q, 1 joker) + 40 − 210 = 240
    //    B: 535 + 380 (dirty 9, one 2: 300 + 60 + 20) + 120 + 100 (out) + 100 (first) = 1235
    play(
        &mut game,
        RoundEntry {
            books: vec![BookEntry::dirty(Rank::Queen, 0, 1)],
            other_table_points: 40,
            held_points: 210,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Four),
                BookEntry::dirty(Rank::Nine, 1, 0),
            ],
            other_table_points: 120,
            went_out: true,
            went_down_first: true,
            ..RoundEntry::empty(b)
        },
        (240, 1235),
    );
    // R3 A: 570 + 535 + 380 (dirty 5, three 2s) + 200 (2 red 3s) + 100 (out)
    //       + 115 (3 black 3s: 100 + 3 × 5) = 1900
    //    B: 420 (dirty 10, one 2 + one joker) + 95 − 320 = 195
    play(
        &mut game,
        RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Jack),
                BookEntry::clean(Rank::Six),
                BookEntry::dirty(Rank::Five, 3, 0),
            ],
            red_threes_laid: 2,
            went_out: true,
            black_threes_melded: 3,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: vec![BookEntry::dirty(Rank::Ten, 1, 1)],
            other_table_points: 95,
            held_points: 320,
            ..RoundEntry::empty(b)
        },
        (1900, 195),
    );
    // R4 A: 150 − 455 = −305
    //    B: 570 + 535 + 500 (dirty A, two jokers) + 100 (red 3) + 100 (out) + 30 = 1835
    play(
        &mut game,
        RoundEntry {
            other_table_points: 150,
            held_points: 455,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: vec![
                BookEntry::clean(Rank::King),
                BookEntry::clean(Rank::Seven),
                BookEntry::dirty(Rank::Ace, 0, 2),
            ],
            red_threes_laid: 1,
            other_table_points: 30,
            went_out: true,
            ..RoundEntry::empty(b)
        },
        (-305, 1835),
    );

    assert!(game.is_finished());
    // A: 1245 + 240 + 1900 − 305 = 3080; B: 465 + 1235 + 195 + 1835 = 3730
    assert_eq!(game.totals(), vec![(a, 3080), (b, 3730)]);
    assert_eq!(game.winners(), vec![b]);
}

fn made_book(extra: Vec<BookEntry>) -> Vec<BookEntry> {
    let mut books = extra;
    books.push(BookEntry::clean(Rank::Five)); // 1035
    books.push(BookEntry::clean(Rank::Seven)); // 1035
    books
}

#[test]
fn hand_knee_and_foot_full_game_with_optional_fifth_round() {
    let (mut game, a, b) = start(hand_knee_and_foot());

    // R1 A: 570 + 390 + 1730 + 1035 + 1035 + 100 (out) + 100 (first) + 100 (red 3) = 5060
    //    B: 570 + 210 − 380 − 100 (caught) = 300
    play(
        &mut game,
        RoundEntry {
            books: made_book(vec![
                BookEntry::clean(Rank::Eight),
                BookEntry::dirty(Rank::King, 2, 0),
                BookEntry::wild(4, 3),
            ]),
            red_threes_laid: 1,
            went_out: true,
            went_down_first: true,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: vec![BookEntry::clean(Rank::Nine)],
            other_table_points: 210,
            held_points: 380,
            red_threes_caught: 1,
            ..RoundEntry::empty(b)
        },
        (5060, 300),
    );
    // R2 A: 300 − 95 = 205
    //    B: 570 + 410 + 1850 (7 jokers) + 1035 + 1035 + 100 + 100 = 5100
    play(
        &mut game,
        RoundEntry {
            other_table_points: 300,
            held_points: 95,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: made_book(vec![
                BookEntry::clean(Rank::Queen),
                BookEntry::dirty(Rank::Jack, 0, 1),
                BookEntry::wild(0, 7),
            ]),
            went_out: true,
            went_down_first: true,
            ..RoundEntry::empty(b)
        },
        (205, 5100),
    );
    // R3 A: 640 + 100 (first) + 50 − 510 = 280
    //    B: 120 − 240 = −120
    play(
        &mut game,
        RoundEntry {
            books: vec![BookEntry::clean(Rank::Ace)],
            went_down_first: true,
            other_table_points: 50,
            held_points: 510,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            other_table_points: 120,
            held_points: 240,
            ..RoundEntry::empty(b)
        },
        (280, -120),
    );
    // R4 A: 570 + 350 (dirty 4, one 2) + 1700 (5 twos + 2 jokers) + 1035 + 1035 + 100 = 4790
    //    B: 535 + 100 (first) + 75 − 200 = 510
    play(
        &mut game,
        RoundEntry {
            books: made_book(vec![
                BookEntry::clean(Rank::Ten),
                BookEntry::dirty(Rank::Four, 1, 0),
                BookEntry::wild(5, 2),
            ]),
            went_out: true,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: vec![BookEntry::clean(Rank::Six)],
            went_down_first: true,
            other_table_points: 75,
            held_points: 200,
            ..RoundEntry::empty(b)
        },
        (4790, 510),
    );

    assert_eq!(game.phase(), GamePhase::OptionalRound { index: 4 });
    assert_eq!(game.totals(), vec![(a, 10335), (b, 5790)]);

    // R5 (optional) A: 90 − 60 = 30
    //    B: 570 + 390 + 1670 (6 twos + 1 joker) + 1035 + 1035 + 100 + 100
    //       + 220 (4 black 3s: 200 + 4 × 5) = 5120
    play(
        &mut game,
        RoundEntry {
            other_table_points: 90,
            held_points: 60,
            ..RoundEntry::empty(a)
        },
        RoundEntry {
            books: made_book(vec![
                BookEntry::clean(Rank::Eight),
                BookEntry::dirty(Rank::Nine, 2, 0),
                BookEntry::wild(6, 1),
            ]),
            went_out: true,
            went_down_first: true,
            black_threes_melded: 4,
            ..RoundEntry::empty(b)
        },
        (30, 5120),
    );

    assert!(game.is_finished());
    // A: 10335 + 30 = 10365; B: 5790 + 5120 = 10910
    assert_eq!(game.totals(), vec![(a, 10365), (b, 10910)]);
    assert_eq!(game.winners(), vec![b]);
}

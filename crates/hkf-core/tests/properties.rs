//! Invariants over arbitrary input.

use chrono::Utc;
use hkf_core::Points;
use hkf_core::book::{BookEntry, BookFace};
use hkf_core::cards::Rank;
use hkf_core::game::{Game, RoundRecord, Team};
use hkf_core::ids::{PlayerId, TeamId};
use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};
use hkf_core::rules::RuleSet;
use hkf_core::scoring::{RoundEntry, score_entry};
use hkf_core::validate::validate_round;
use proptest::prelude::*;
use uuid::Uuid;

const A: TeamId = TeamId(Uuid::from_u128(1));
const B: TeamId = TeamId(Uuid::from_u128(2));

fn rules() -> impl Strategy<Value = RuleSet> {
    prop_oneof![Just(hand_and_foot()), Just(hand_knee_and_foot())]
}

fn book() -> impl Strategy<Value = BookEntry> {
    let face = prop_oneof![
        prop::sample::select(Rank::ALL.to_vec()).prop_map(BookFace::Rank),
        Just(BookFace::Wild),
    ];
    (face, any::<u8>(), any::<u8>()).prop_map(|(face, twos, jokers)| BookEntry {
        face,
        twos,
        jokers,
    })
}

fn entry() -> impl Strategy<Value = RoundEntry> {
    (
        prop_oneof![Just(A), Just(B)],
        prop::collection::vec(book(), 0..8),
        any::<u8>(),
        any::<u8>(),
        any::<u32>(),
        any::<u32>(),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(team, books, laid, caught, other, held, first, out)| RoundEntry {
                team,
                books,
                red_threes_laid: laid,
                red_threes_caught: caught,
                other_table_points: other,
                held_points: held,
                went_down_first: first,
                went_out: out,
            },
        )
}

fn game(rules: RuleSet) -> Game {
    let mut teams = vec![
        Team::new("A", vec![PlayerId::new()]),
        Team::new("B", vec![PlayerId::new()]),
    ];
    teams[0].id = A;
    teams[1].id = B;
    Game::new(rules, teams, Utc::now()).unwrap()
}

proptest! {
    #[test]
    fn scoring_and_validation_never_panic(rules in rules(), entries in prop::collection::vec(entry(), 0..5)) {
        for e in &entries {
            let _ = score_entry(&rules, e);
        }
        let _ = validate_round(&rules, &[A, B], &entries);
    }

    #[test]
    fn totals_equal_the_sum_of_round_scores(
        rules in rules(),
        rounds in prop::collection::vec((entry(), entry()), 0..6),
    ) {
        let mut game = game(rules);
        // Bypass validation on purpose: totals must be consistent for any stored data.
        game.rounds = rounds
            .into_iter()
            .map(|(mut a, mut b)| {
                a.team = A;
                b.team = B;
                RoundRecord { entries: vec![a, b] }
            })
            .collect();
        for (team, total) in game.totals() {
            let expected = game
                .rounds
                .iter()
                .flat_map(|r| r.entries.iter().filter(move |e| e.team == team))
                .fold(0 as Points, |acc, e| acc.saturating_add(score_entry(&game.rules, e).total));
            prop_assert_eq!(total, expected);
        }
    }

    #[test]
    fn a_round_without_issues_can_always_be_recorded(rules in rules(), a in entry(), b in entry()) {
        let mut game = game(rules);
        let entries = vec![RoundEntry { team: A, ..a }, RoundEntry { team: B, ..b }];
        let issues = validate_round(&game.rules, &game.team_ids(), &entries);
        prop_assert_eq!(issues.is_empty(), game.record_round(entries, Utc::now()).is_ok());
    }
}

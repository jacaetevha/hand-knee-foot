//! Invariants over arbitrary input.

use chrono::Utc;
use meldfelt_core::Points;
use meldfelt_core::book::{BookEntry, BookFace};
use meldfelt_core::cards::{CardValues, Rank};
use meldfelt_core::game::{Game, RoundRecord, Team};
use meldfelt_core::ids::{PlayerId, TeamId};
use meldfelt_core::presets::{hand_and_foot, hand_knee_and_foot};
use meldfelt_core::rules::{BlackThreeMeld, BookKind, RuleSet};
use meldfelt_core::scoring::{RoundEntry, score_entry};
use meldfelt_core::validate::validate_round;
use proptest::prelude::*;
use uuid::Uuid;

const A: TeamId = TeamId(Uuid::from_u128(1));
const B: TeamId = TeamId(Uuid::from_u128(2));
const C: TeamId = TeamId(Uuid::from_u128(3));

fn preset() -> impl Strategy<Value = RuleSet> {
    prop_oneof![Just(hand_and_foot()), Just(hand_knee_and_foot())]
}

/// A preset with its numbers and book sizes varied; only valid rule sets.
fn mutated_rules() -> impl Strategy<Value = RuleSet> {
    let points = || -1000i32..=1000;
    let sizes = (3u8..=12).prop_flat_map(|size| (Just(size), 0..size));
    let values = (points(), points(), points(), points(), points(), points());
    let books = (
        prop::collection::vec(points(), 5),
        prop::collection::vec(any::<bool>(), 5),
    );
    let meld = (
        prop_oneof![Just(0), points()],
        prop_oneof![Just(0), points()],
    );
    (preset(), sizes, values, books, meld, any::<bool>())
        .prop_map(
            |(
                mut rules,
                (book_size, max_wilds),
                v,
                (book_points, allow_wilds),
                (three, four),
                add_to_full_books,
            )| {
                rules.book_size = book_size;
                rules.max_wilds_in_dirty = max_wilds;
                rules.add_to_full_books = add_to_full_books;
                rules.card_values = CardValues {
                    joker: v.0,
                    two: v.1,
                    ace: v.2,
                    eight_to_king: v.3,
                    four_to_seven: v.4,
                    black_three: v.5,
                };
                for (i, book_type) in rules.book_types.iter_mut().enumerate() {
                    book_type.points = book_points[i % book_points.len()];
                    if book_type.kind == BookKind::Special {
                        book_type.allow_wilds = allow_wilds[i % allow_wilds.len()];
                    }
                }
                rules.black_three_meld = BlackThreeMeld { three, four };
                rules
            },
        )
        .prop_filter("rule set must validate", |rules| rules.validate().is_ok())
}

/// Built-in presets and mutated ones.
fn rules() -> impl Strategy<Value = RuleSet> {
    prop_oneof![1 => preset(), 3 => mutated_rules()]
}

/// Mostly counts that can make a valid book, sometimes anything.
fn wild_count() -> impl Strategy<Value = u8> {
    prop_oneof![4 => 0u8..=7, 1 => any::<u8>()]
}

fn book() -> impl Strategy<Value = BookEntry> {
    let face = prop_oneof![
        prop::sample::select(Rank::ALL.to_vec()).prop_map(BookFace::Rank),
        Just(BookFace::Wild),
    ];
    let added = prop_oneof![4 => Just(0u8), 1 => 0u8..=3, 1 => any::<u8>()];
    (face, wild_count(), wild_count(), added).prop_map(|(face, twos, jokers, added)| BookEntry {
        face,
        twos,
        jokers,
        added,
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
        prop::sample::select(vec![0u8, 3, 4]),
    )
        .prop_map(
            |(team, books, laid, caught, other, held, first, out, black_threes)| RoundEntry {
                team,
                books,
                red_threes_laid: laid,
                red_threes_caught: caught,
                other_table_points: other,
                held_points: held,
                went_down_first: first,
                went_out: out,
                black_threes_melded: black_threes,
            },
        )
}

fn game(rules: RuleSet) -> Game {
    game_with_teams(rules, &[A, B])
}

fn game_with_teams(rules: RuleSet, ids: &[TeamId]) -> Game {
    let teams = ids
        .iter()
        .map(|&id| Team {
            id,
            ..Team::new("T", vec![PlayerId::new()])
        })
        .collect();
    Game::new(rules, teams, Utc::now()).unwrap()
}

/// Either a fully arbitrary entry or one with few distinct scores, so that
/// ties between teams actually happen.
fn entry_or_tie_prone() -> impl Strategy<Value = RoundEntry> {
    prop_oneof![
        1 => entry(),
        3 => (0u32..3).prop_map(|n| RoundEntry {
            other_table_points: n * 50,
            ..RoundEntry::empty(A)
        }),
    ]
}

proptest! {
    #[test]
    fn scoring_and_validation_never_panic(rules in rules(), entries in prop::collection::vec(entry(), 0..5)) {
        for e in &entries {
            let _ = score_entry(&rules, e);
        }
        let _ = validate_round(&rules, &[A, B], &entries, 3);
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
    fn standings_ranks_match_totals_and_winners_are_rank_one(
        rules in rules(),
        rounds in prop::collection::vec(prop::collection::vec(entry_or_tie_prone(), 3), 0..6),
    ) {
        let ids = [A, B, C];
        let mut game = game_with_teams(rules, &ids);
        // Bypass validation on purpose, as above.
        game.rounds = rounds
            .into_iter()
            .map(|entries| RoundRecord {
                entries: entries
                    .into_iter()
                    .zip(ids)
                    .map(|(e, team)| RoundEntry { team, ..e })
                    .collect(),
            })
            .collect();
        let standings = game.standings();
        prop_assert_eq!(standings.len(), ids.len());
        prop_assert!(standings.iter().any(|s| s.rank == 1));
        for x in &standings {
            for y in &standings {
                if x.total > y.total {
                    prop_assert!(x.rank <= y.rank);
                }
                if x.total == y.total {
                    prop_assert_eq!(x.rank, y.rank);
                }
            }
        }
        let rank_one: Vec<TeamId> = standings.iter().filter(|s| s.rank == 1).map(|s| s.team).collect();
        prop_assert_eq!(game.winners(), rank_one);
    }

    #[test]
    fn a_round_without_issues_can_always_be_recorded(rules in rules(), a in entry(), b in entry()) {
        let mut game = game(rules);
        let entries = vec![RoundEntry { team: A, ..a }, RoundEntry { team: B, ..b }];
        let issues = validate_round(&game.rules, &game.team_ids(), &entries, game.decks());
        prop_assert_eq!(issues.is_empty(), game.record_round(entries, Utc::now()).is_ok());
    }
}

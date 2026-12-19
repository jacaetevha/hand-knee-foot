//! Field-level validation of a round (spec §4.4).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::book::{BookEntry, BookFace, evaluate_book};
use crate::cards::{JOKERS_PER_DECK, PER_RANK_PER_DECK, Rank};
use crate::error::{Field, ValidationIssue};
use crate::ids::{BookTypeId, TeamId};
use crate::rules::RuleSet;
use crate::scoring::RoundEntry;

fn issue(team: Option<TeamId>, field: Field, message: impl Into<String>) -> ValidationIssue {
    ValidationIssue {
        team,
        field,
        message: message.into(),
    }
}

/// Human-readable list of the books a team still needs before it may go out,
/// e.g. `["7s book"]`. Empty when the requirement is met (or there is none).
pub fn missing_required_books(rules: &RuleSet, entry: &RoundEntry) -> Vec<String> {
    let mut have: HashMap<BookTypeId, u32> = HashMap::new();
    for book in &entry.books {
        if let Ok(value) = evaluate_book(rules, book) {
            *have.entry(value.book_type).or_default() += 1;
        }
    }
    rules
        .required_books
        .iter()
        .filter_map(|required| {
            let got = have.get(&required.book_type).copied().unwrap_or(0);
            let need = u32::from(required.count);
            if got >= need {
                return None;
            }
            let label = rules
                .book_type(&required.book_type)
                .map(|b| b.label.clone())
                .unwrap_or_else(|| required.book_type.to_string());
            let missing = need - got;
            Some(if missing == 1 {
                format!("{label} book")
            } else {
                format!("{missing} more {label} books")
            })
        })
        .collect()
}

/// Black 3s are melded only when going out, three or four at a time, and
/// only in a count the rules give a bonus (spec 2026-12-06 §3.4).
fn black_three_issues(rules: &RuleSet, entry: &RoundEntry) -> Vec<ValidationIssue> {
    let count = entry.black_threes_melded;
    let mut issues = Vec::new();
    if count == 0 {
        return issues;
    }
    let team = Some(entry.team);
    if count != 3 && count != 4 {
        issues.push(issue(
            team,
            Field::BlackThrees,
            "black 3s are melded in threes or fours",
        ));
    } else if !rules.black_three_meld.allows(count) {
        issues.push(issue(
            team,
            Field::BlackThrees,
            format!("these rules don't allow melding {count} black 3s"),
        ));
    }
    if !entry.went_out {
        issues.push(issue(
            team,
            Field::BlackThrees,
            "only the team that goes out can meld black 3s",
        ));
    }
    issues
}

/// Books that use more cards of a rank, more 2s or more Jokers than `decks`
/// hold, counted across every team's books. A book is `book_size` cards plus
/// any added ones: its 2s and Jokers, and naturals for the rest. Each book
/// involved gets the
/// issue, so every team sees it.
fn card_supply_issues(rules: &RuleSet, entries: &[RoundEntry], decks: u32) -> Vec<ValidationIssue> {
    let naturals = |book: &BookEntry| book.naturals(rules.book_size);
    let mut by_rank: BTreeMap<Rank, u32> = BTreeMap::new();
    let (mut twos, mut jokers) = (0u32, 0u32);
    for book in entries.iter().flat_map(|e| &e.books) {
        if let BookFace::Rank(rank) = book.face {
            let n = by_rank.entry(rank).or_default();
            *n = n.saturating_add(naturals(book));
        }
        twos = twos.saturating_add(u32::from(book.twos));
        jokers = jokers.saturating_add(u32::from(book.jokers));
    }

    let mut issues = Vec::new();
    let mut flag = |uses: &dyn Fn(&BookEntry) -> bool, message: String| {
        for entry in entries {
            for (index, book) in entry.books.iter().enumerate() {
                if uses(book) {
                    issues.push(issue(
                        Some(entry.team),
                        Field::Book { index },
                        message.clone(),
                    ));
                }
            }
        }
    };
    let rank_cap = PER_RANK_PER_DECK.saturating_mul(decks);
    let joker_cap = JOKERS_PER_DECK.saturating_mul(decks);
    let over = |what: &str, used: u32, cap: u32| {
        format!(
            "too many {what}: this round's books need {used}, but {decks} decks have only {cap}"
        )
    };
    for (rank, used) in by_rank {
        if used > rank_cap {
            flag(
                &|b| b.face == BookFace::Rank(rank) && naturals(b) > 0,
                over(&rank.plural(), used, rank_cap),
            );
        }
    }
    if twos > rank_cap {
        flag(&|b| b.twos > 0, over("2s", twos, rank_cap));
    }
    if jokers > joker_cap {
        flag(&|b| b.jokers > 0, over("Jokers", jokers, joker_cap));
    }
    issues
}

/// Every problem with a round, played with `decks` decks (see
/// `cards::decks_for_players`). An empty result means the round can be saved.
pub fn validate_round(
    rules: &RuleSet,
    teams: &[TeamId],
    entries: &[RoundEntry],
    decks: u32,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    let mut seen = HashSet::new();
    for entry in entries {
        if !teams.contains(&entry.team) {
            issues.push(issue(
                Some(entry.team),
                Field::Entries,
                "this team is not in the game",
            ));
        } else if !seen.insert(entry.team) {
            issues.push(issue(
                Some(entry.team),
                Field::Entries,
                "this team has two entries",
            ));
        }
    }
    for team in teams {
        if !seen.contains(team) {
            issues.push(issue(Some(*team), Field::Entries, "this team has no entry"));
        }
    }

    for entry in entries {
        for (index, book) in entry.books.iter().enumerate() {
            if let Err(error) = evaluate_book(rules, book) {
                issues.push(issue(
                    Some(entry.team),
                    Field::Book { index },
                    error.to_string(),
                ));
            }
        }
        if entry.went_out {
            let missing = missing_required_books(rules, entry);
            if !missing.is_empty() {
                issues.push(issue(
                    Some(entry.team),
                    Field::WentOut,
                    format!("can't go out yet; needs: {}", missing.join(", ")),
                ));
            }
        }
        issues.extend(black_three_issues(rules, entry));
    }

    issues.extend(card_supply_issues(rules, entries, decks));

    if entries.iter().filter(|e| e.went_out).count() > 1 {
        for entry in entries.iter().filter(|e| e.went_out) {
            issues.push(issue(
                Some(entry.team),
                Field::WentOut,
                "only one team can go out in a round",
            ));
        }
    }
    if entries.iter().filter(|e| e.went_down_first).count() > 1 {
        for entry in entries.iter().filter(|e| e.went_down_first) {
            issues.push(issue(
                Some(entry.team),
                Field::WentDownFirst,
                "only one team can go down first",
            ));
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::BookEntry;
    use crate::cards::Rank;
    use crate::presets::{hand_and_foot, hand_knee_and_foot};

    fn teams() -> (TeamId, TeamId) {
        (TeamId::new(), TeamId::new())
    }

    fn made_book() -> Vec<BookEntry> {
        vec![
            BookEntry::clean(Rank::Eight),
            BookEntry::dirty(Rank::King, 2, 0),
            BookEntry::wild(4, 3),
            BookEntry::clean(Rank::Five),
            BookEntry::clean(Rank::Seven),
        ]
    }

    #[test]
    fn valid_round_has_no_issues() {
        let (a, b) = teams();
        let entries = [
            RoundEntry {
                books: vec![
                    BookEntry::clean(Rank::Eight),
                    BookEntry::dirty(Rank::King, 2, 0),
                ],
                went_out: true,
                ..RoundEntry::empty(a)
            },
            RoundEntry::empty(b),
        ];
        assert!(validate_round(&hand_and_foot(), &[a, b], &entries, 5).is_empty());
    }

    #[test]
    fn entry_set_must_match_teams() {
        let (a, b) = teams();
        let stranger = TeamId::new();
        let issues = validate_round(
            &hand_and_foot(),
            &[a, b],
            &[
                RoundEntry::empty(a),
                RoundEntry::empty(a),
                RoundEntry::empty(stranger),
            ],
            5,
        );
        let entry_issues: Vec<_> = issues
            .iter()
            .filter(|i| i.field == Field::Entries)
            .collect();
        assert_eq!(entry_issues.len(), 3); // duplicate a, unknown stranger, missing b
        assert!(entry_issues.iter().any(|i| i.team == Some(b)));
    }

    #[test]
    fn only_one_team_goes_out_and_one_goes_down_first() {
        let (a, b) = teams();
        let entry = |t| RoundEntry {
            went_out: true,
            went_down_first: true,
            ..RoundEntry::empty(t)
        };
        // No making book, so the only problems are the doubled flags.
        let mut rules = hand_and_foot();
        rules.required_books.clear();
        let issues = validate_round(&rules, &[a, b], &[entry(a), entry(b)], 5);
        assert_eq!(
            issues.iter().filter(|i| i.field == Field::WentOut).count(),
            2
        );
        assert_eq!(
            issues
                .iter()
                .filter(|i| i.field == Field::WentDownFirst)
                .count(),
            2
        );
    }

    #[test]
    fn invalid_books_are_reported_by_index() {
        let (a, b) = teams();
        let bad = RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Eight),
                BookEntry::dirty(Rank::King, 4, 0),
            ],
            ..RoundEntry::empty(a)
        };
        let issues = validate_round(&hand_and_foot(), &[a, b], &[bad, RoundEntry::empty(b)], 5);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].field, Field::Book { index: 1 });
        assert_eq!(issues[0].team, Some(a));
    }

    #[test]
    fn going_out_requires_making_book() {
        let hkf = hand_knee_and_foot();
        let (a, b) = teams();
        let mut books = made_book();
        books.pop(); // drop the 7s book
        let entry = RoundEntry {
            books,
            went_out: true,
            ..RoundEntry::empty(a)
        };
        assert_eq!(
            missing_required_books(&hkf, &entry),
            vec!["7s book".to_string()]
        );
        let issues = validate_round(&hkf, &[a, b], &[entry, RoundEntry::empty(b)], 5);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].field, Field::WentOut);
        assert!(
            issues[0].message.contains("needs: 7s book"),
            "{}",
            issues[0].message
        );
    }

    #[test]
    fn going_out_after_making_book_is_fine() {
        let hkf = hand_knee_and_foot();
        let (a, b) = teams();
        let entry = RoundEntry {
            books: made_book(),
            went_out: true,
            ..RoundEntry::empty(a)
        };
        assert!(missing_required_books(&hkf, &entry).is_empty());
        assert!(validate_round(&hkf, &[a, b], &[entry, RoundEntry::empty(b)], 5).is_empty());
    }

    #[test]
    fn hand_and_foot_needs_a_clean_and_a_dirty_book_to_go_out() {
        let hf = hand_and_foot();
        let (a, b) = teams();
        let out = |books| RoundEntry {
            books,
            went_out: true,
            ..RoundEntry::empty(a)
        };
        let issues = validate_round(
            &hf,
            &[a, b],
            &[
                out(vec![BookEntry::clean(Rank::Eight)]),
                RoundEntry::empty(b),
            ],
            5,
        );
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].field, Field::WentOut);
        assert!(
            issues[0].message.contains("needs: Dirty book"),
            "{}",
            issues[0].message
        );
        let both = vec![
            BookEntry::clean(Rank::Eight),
            BookEntry::dirty(Rank::King, 2, 0),
        ];
        assert!(validate_round(&hf, &[a, b], &[out(both), RoundEntry::empty(b)], 5).is_empty());
    }

    #[test]
    fn missing_counts_are_pluralized() {
        let mut rules = hand_and_foot();
        rules.required_books = vec![crate::rules::RequiredBook {
            book_type: crate::ids::BookTypeId::new("clean"),
            count: 3,
        }];
        let entry = RoundEntry {
            books: vec![BookEntry::clean(Rank::Ace)],
            ..RoundEntry::empty(TeamId::new())
        };
        assert_eq!(
            missing_required_books(&rules, &entry),
            vec!["2 more Clean books".to_string()]
        );
    }

    #[test]
    fn books_cannot_use_more_cards_than_the_decks_hold() {
        let (a, b) = teams();
        let rules = hand_and_foot();
        // 2 decks: 8 Kings, 8 2s, 4 Jokers. Books are 7 cards.
        let kings = |twos| BookEntry::dirty(Rank::King, twos, 0);
        let ok = [
            RoundEntry {
                books: vec![kings(3)],
                ..RoundEntry::empty(a)
            },
            RoundEntry {
                books: vec![kings(3)],
                ..RoundEntry::empty(b)
            },
        ];
        assert!(validate_round(&rules, &[a, b], &ok, 2).is_empty());

        let too_many_kings = [
            RoundEntry {
                books: vec![kings(2)],
                ..RoundEntry::empty(a)
            },
            RoundEntry {
                books: vec![BookEntry::clean(Rank::Five), kings(3)],
                ..RoundEntry::empty(b)
            },
        ];
        let issues = validate_round(&rules, &[a, b], &too_many_kings, 2);
        let fields: Vec<_> = issues.iter().map(|i| (i.team, i.field.clone())).collect();
        assert_eq!(
            fields,
            [
                (Some(a), Field::Book { index: 0 }),
                (Some(b), Field::Book { index: 1 })
            ]
        );
        assert_eq!(
            issues[0].message,
            "too many Kings: this round's books need 9, but 2 decks have only 8"
        );
        // The same books are fine with a third deck.
        assert!(validate_round(&rules, &[a, b], &too_many_kings, 3).is_empty());

        let wild = [
            RoundEntry {
                books: vec![BookEntry::wild(7, 0)],
                ..RoundEntry::empty(a)
            },
            RoundEntry {
                books: vec![BookEntry::wild(2, 5)],
                ..RoundEntry::empty(b)
            },
        ];
        // Hand & Foot has no wild-card book, so those books have their
        // own issue too; only the card counts matter here.
        let messages: Vec<_> = validate_round(&rules, &[a, b], &wild, 2)
            .into_iter()
            .map(|i| i.message)
            .filter(|m| m.starts_with("too many"))
            .collect();
        assert_eq!(
            messages,
            [
                "too many 2s: this round's books need 9, but 2 decks have only 8",
                "too many 2s: this round's books need 9, but 2 decks have only 8",
                "too many Jokers: this round's books need 5, but 2 decks have only 4",
            ]
        );
    }

    #[test]
    fn cards_added_to_full_books_count_toward_the_deck_supply() {
        let (a, b) = teams();
        let rules = hand_and_foot();
        // 2 decks: 8 Kings. A clean King book plus one added King is 8.
        let entries = |added| {
            [
                RoundEntry {
                    books: vec![BookEntry::clean(Rank::King).with_added(added)],
                    ..RoundEntry::empty(a)
                },
                RoundEntry::empty(b),
            ]
        };
        assert!(validate_round(&rules, &[a, b], &entries(1), 2).is_empty());
        let issues = validate_round(&rules, &[a, b], &entries(2), 2);
        assert_eq!(
            issues[0].message,
            "too many Kings: this round's books need 9, but 2 decks have only 8"
        );
    }

    #[test]
    fn black_three_melds_are_three_or_four_by_the_team_going_out_as_the_rules_allow() {
        use crate::rules::BlackThreeMeld;

        let (a, b) = teams();
        let rules = {
            let mut rules = hand_and_foot();
            rules.required_books.clear(); // going out alone is fine here
            rules.black_three_meld = BlackThreeMeld {
                three: 100,
                four: 0,
            };
            rules
        };
        let check = |rules: &RuleSet, melded: u8, went_out: bool| -> Vec<String> {
            let entry = RoundEntry {
                black_threes_melded: melded,
                went_out,
                ..RoundEntry::empty(a)
            };
            validate_round(rules, &[a, b], &[entry, RoundEntry::empty(b)], 5)
                .into_iter()
                .map(|i| {
                    assert_eq!((i.team, i.field.clone()), (Some(a), Field::BlackThrees));
                    i.message
                })
                .collect()
        };
        assert!(check(&rules, 3, true).is_empty());
        assert!(check(&rules, 0, false).is_empty());
        assert_eq!(
            check(&rules, 2, true),
            ["black 3s are melded in threes or fours"]
        );
        assert_eq!(
            check(&rules, 4, true),
            ["these rules don't allow melding 4 black 3s"]
        );
        assert_eq!(
            check(&rules, 3, false),
            ["only the team that goes out can meld black 3s"]
        );
        assert_eq!(
            check(&rules, 5, false),
            [
                "black 3s are melded in threes or fours",
                "only the team that goes out can meld black 3s"
            ]
        );
        let off = RuleSet {
            black_three_meld: BlackThreeMeld::default(),
            ..rules.clone()
        };
        assert_eq!(
            check(&off, 3, true),
            ["these rules don't allow melding 3 black 3s"]
        );
    }
}

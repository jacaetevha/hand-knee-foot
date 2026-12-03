//! Field-level validation of a round (spec §4.4).

use std::collections::{HashMap, HashSet};

use crate::book::evaluate_book;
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

/// Every problem with a round. An empty result means the round can be saved.
pub fn validate_round(
    rules: &RuleSet,
    teams: &[TeamId],
    entries: &[RoundEntry],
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
    }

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
                went_out: true,
                ..RoundEntry::empty(a)
            },
            RoundEntry::empty(b),
        ];
        assert!(validate_round(&hand_and_foot(), &[a, b], &entries).is_empty());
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
        let issues = validate_round(&hand_and_foot(), &[a, b], &[entry(a), entry(b)]);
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
        let issues = validate_round(&hand_and_foot(), &[a, b], &[bad, RoundEntry::empty(b)]);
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
        let issues = validate_round(&hkf, &[a, b], &[entry, RoundEntry::empty(b)]);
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
        assert!(validate_round(&hkf, &[a, b], &[entry, RoundEntry::empty(b)]).is_empty());
    }

    #[test]
    fn missing_counts_are_pluralized() {
        let mut rules = hand_and_foot();
        rules.required_books.push(crate::rules::RequiredBook {
            book_type: crate::ids::BookTypeId::new("clean"),
            count: 3,
        });
        let entry = RoundEntry {
            books: vec![BookEntry::clean(Rank::Ace)],
            ..RoundEntry::empty(TeamId::new())
        };
        assert_eq!(
            missing_required_books(&rules, &entry),
            vec!["2 more Clean books".to_string()]
        );
    }
}

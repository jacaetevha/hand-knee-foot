//! The Score Round form's state: one editable `RoundEntry` per team.
//! Scoring and validation always come from `meldfelt-core`.

use meldfelt_core::Points;
use meldfelt_core::book::{BookEntry, BookFace};
use meldfelt_core::error::{Field, ValidationIssue};
use meldfelt_core::ids::TeamId;
use meldfelt_core::rules::{BlackThreeMeld, RuleSet};
use meldfelt_core::scoring::{RoundEntry, RoundScore, score_entry};
use meldfelt_core::validate::validate_round;

use crate::model::format;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundDraft {
    /// In team order.
    pub entries: Vec<RoundEntry>,
}

impl RoundDraft {
    /// A blank entry for every team.
    pub fn new(teams: &[TeamId]) -> Self {
        Self {
            entries: teams.iter().map(|t| RoundEntry::empty(*t)).collect(),
        }
    }

    /// Start from a recorded round (for editing), in team order; teams
    /// without an entry get a blank one.
    pub fn from_entries(teams: &[TeamId], existing: &[RoundEntry]) -> Self {
        let entries = teams
            .iter()
            .map(|t| {
                existing
                    .iter()
                    .find(|e| e.team == *t)
                    .cloned()
                    .unwrap_or_else(|| RoundEntry::empty(*t))
            })
            .collect();
        Self { entries }
    }

    pub fn entry(&self, team: TeamId) -> Option<&RoundEntry> {
        self.entries.iter().find(|e| e.team == team)
    }

    /// Edit one team's entry. Does nothing for an unknown team.
    pub fn edit(&mut self, team: TeamId, change: impl FnOnce(&mut RoundEntry)) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.team == team) {
            change(entry);
        }
    }

    /// Add a book. A wild book starts as all 2s, a rank book as clean.
    pub fn add_book(&mut self, rules: &RuleSet, team: TeamId, face: BookFace) {
        let book = match face {
            BookFace::Wild => BookEntry::wild(rules.book_size, 0),
            BookFace::Rank(rank) => BookEntry::clean(rank),
        };
        self.edit(team, |e| e.books.push(book));
    }

    pub fn remove_book(&mut self, team: TeamId, index: usize) {
        self.edit(team, |e| {
            if index < e.books.len() {
                e.books.remove(index);
            }
        });
    }

    /// Only one team can go out: turning it on for one turns it off for the rest.
    pub fn set_went_out(&mut self, team: TeamId, on: bool) {
        for entry in &mut self.entries {
            entry.went_out = if entry.team == team {
                on
            } else {
                entry.went_out && !on
            };
        }
    }

    /// Only one team can go down first.
    pub fn set_went_down_first(&mut self, team: TeamId, on: bool) {
        for entry in &mut self.entries {
            entry.went_down_first = if entry.team == team {
                on
            } else {
                entry.went_down_first && !on
            };
        }
    }

    /// Black 3s melded going out: 0 (none), 3 or 4. The core says when that
    /// isn't allowed.
    pub fn set_black_threes(&mut self, team: TeamId, count: u8) {
        self.edit(team, |e| e.black_threes_melded = count);
    }

    pub fn scores(&self, rules: &RuleSet) -> Vec<RoundScore> {
        self.entries.iter().map(|e| score_entry(rules, e)).collect()
    }

    /// `decks`: the game's deck count (`Game::decks`).
    pub fn issues(&self, rules: &RuleSet, teams: &[TeamId], decks: u32) -> Vec<ValidationIssue> {
        validate_round(rules, teams, &self.entries, decks)
    }
}

/// The issues for one team, e.g. to show under its column.
pub fn issues_for(issues: &[ValidationIssue], team: TeamId) -> Vec<ValidationIssue> {
    issues
        .iter()
        .filter(|i| i.team == Some(team))
        .cloned()
        .collect()
}

/// The message for one book, if it has a problem.
pub fn book_issue(issues: &[ValidationIssue], index: usize) -> Option<&str> {
    issues
        .iter()
        .find(|i| i.field == Field::Book { index })
        .map(|i| i.message.as_str())
}

/// The messages for the black-3 control (from one team's issues).
pub fn black_three_issues(issues: &[ValidationIssue]) -> Vec<String> {
    issues
        .iter()
        .filter(|i| i.field == Field::BlackThrees)
        .map(|i| i.message.clone())
        .collect()
}

/// The black-3 choices: None, then each count the rules allow, with its
/// bonus, e.g. `[(0, "None"), (3, "3 (+100)"), (4, "4 (+200)")]`.
pub fn black_three_choices(meld: &BlackThreeMeld) -> Vec<(u8, String)> {
    let mut choices = vec![(0, "None".to_string())];
    for (count, bonus) in [(3u8, meld.three), (4, meld.four)] {
        if meld.allows(count) {
            choices.push((
                count,
                format!("{count} ({})", format::signed(Points::from(bonus))),
            ));
        }
    }
    choices
}

/// "Went down first (+100)", or just "Went down first" when it's worth nothing.
pub fn went_down_first_label(bonus: i32) -> String {
    if bonus == 0 {
        "Went down first".to_string()
    } else {
        format!("Went down first ({})", format::signed(Points::from(bonus)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meldfelt_core::cards::Rank;
    use meldfelt_core::presets::{hand_and_foot, hand_knee_and_foot};

    fn teams() -> Vec<TeamId> {
        vec![TeamId::new(), TeamId::new()]
    }

    #[test]
    fn new_and_from_entries_follow_team_order() {
        let t = teams();
        assert_eq!(RoundDraft::new(&t).entries.len(), 2);
        let existing = vec![RoundEntry {
            other_table_points: 5,
            ..RoundEntry::empty(t[1])
        }];
        let draft = RoundDraft::from_entries(&t, &existing);
        assert_eq!(draft.entries[0], RoundEntry::empty(t[0]));
        assert_eq!(draft.entries[1].other_table_points, 5);
    }

    #[test]
    fn books_are_added_and_removed() {
        let t = teams();
        let rules = hand_knee_and_foot();
        let mut draft = RoundDraft::new(&t);
        draft.add_book(&rules, t[0], BookFace::Rank(Rank::King));
        draft.add_book(&rules, t[0], BookFace::Wild);
        let books = &draft.entry(t[0]).unwrap().books;
        assert_eq!(books[0], BookEntry::clean(Rank::King));
        assert_eq!(books[1], BookEntry::wild(7, 0));
        draft.remove_book(t[0], 0);
        draft.remove_book(t[0], 9); // ignored
        assert_eq!(
            draft.entry(t[0]).unwrap().books,
            vec![BookEntry::wild(7, 0)]
        );
    }

    #[test]
    fn going_out_and_down_first_are_exclusive() {
        let t = teams();
        let mut draft = RoundDraft::new(&t);
        draft.set_went_out(t[0], true);
        draft.set_went_out(t[1], true);
        assert!(!draft.entries[0].went_out && draft.entries[1].went_out);
        draft.set_went_out(t[1], false);
        assert!(!draft.entries[1].went_out);
        draft.set_went_down_first(t[0], true);
        draft.set_went_down_first(t[1], true);
        assert!(!draft.entries[0].went_down_first && draft.entries[1].went_down_first);
    }

    #[test]
    fn scores_and_issues_come_from_the_core() {
        let t = teams();
        let rules = hand_and_foot();
        let mut draft = RoundDraft::new(&t);
        draft.add_book(&rules, t[0], BookFace::Rank(Rank::Eight));
        draft.edit(t[0], |e| e.held_points = 30);
        assert_eq!(draft.scores(&rules)[0].total, 540);
        assert!(draft.issues(&rules, &t, 5).is_empty());

        draft.add_book(&rules, t[1], BookFace::Wild); // no wild books in Hand & Foot
        let issues = draft.issues(&rules, &t, 5);
        assert_eq!(issues_for(&issues, t[1]).len(), 1);
        assert!(issues_for(&issues, t[0]).is_empty());
        assert!(book_issue(&issues_for(&issues, t[1]), 0).is_some());
        assert!(book_issue(&issues_for(&issues, t[1]), 1).is_none());
    }

    #[test]
    fn black_threes_and_the_labels_around_them() {
        let t = teams();
        let mut draft = RoundDraft::new(&t);
        draft.set_black_threes(t[1], 4);
        assert_eq!(draft.entries[1].black_threes_melded, 4);
        assert_eq!(draft.entries[0].black_threes_melded, 0);

        let both = black_three_choices(&BlackThreeMeld {
            three: 100,
            four: 200,
        });
        assert_eq!(
            both,
            [
                (0, "None".to_string()),
                (3, "3 (+100)".to_string()),
                (4, "4 (+200)".to_string())
            ]
        );
        let only_four = black_three_choices(&BlackThreeMeld {
            three: 0,
            four: -50,
        });
        assert_eq!(
            only_four,
            [(0, "None".to_string()), (4, "4 (-50)".to_string())]
        );

        assert_eq!(went_down_first_label(100), "Went down first (+100)");
        assert_eq!(went_down_first_label(0), "Went down first");
    }

    #[test]
    fn black_three_issues_are_picked_out() {
        let t = teams();
        let rules = hand_and_foot();
        let mut draft = RoundDraft::new(&t);
        draft.set_black_threes(t[0], 3); // without going out
        let issues = issues_for(&draft.issues(&rules, &t, 5), t[0]);
        assert_eq!(
            black_three_issues(&issues),
            ["only the team that goes out can meld black 3s"]
        );
    }
}

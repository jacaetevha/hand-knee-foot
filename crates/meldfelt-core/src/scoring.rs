//! Round entry and scoring (spec §4.1, §4.3).

use serde::{Deserialize, Serialize};

use crate::book::{BookEntry, BookError, BookValue, evaluate_book};
use crate::ids::TeamId;
use crate::rules::RuleSet;
use crate::{Points, pts};

/// What one team reports at the end of a round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundEntry {
    pub team: TeamId,
    pub books: Vec<BookEntry>,
    pub red_threes_laid: u8,
    pub red_threes_caught: u8,
    /// Melds that are not completed books (entered positive).
    pub other_table_points: u32,
    /// Cards left in hand/knee/foot (entered positive, subtracted).
    pub held_points: u32,
    pub went_down_first: bool,
    pub went_out: bool,
    /// Black 3s melded when going out: 0, 3 or 4. Absent in older files.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub black_threes_melded: u8,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

impl RoundEntry {
    pub fn empty(team: TeamId) -> Self {
        Self {
            team,
            books: Vec::new(),
            red_threes_laid: 0,
            red_threes_caught: 0,
            other_table_points: 0,
            held_points: 0,
            went_down_first: false,
            went_out: false,
            black_threes_melded: 0,
        }
    }
}

/// One book's line in the breakdown: either a value or an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
// `status`, not `kind`, on purpose: avoids a clash if `BookValue` gains a `kind` field.
#[serde(tag = "status", rename_all = "snake_case")]
pub enum BookLine {
    Valid(BookValue),
    Invalid { error: BookError },
}

impl BookLine {
    pub fn value(&self) -> Option<&BookValue> {
        match self {
            BookLine::Valid(value) => Some(value),
            BookLine::Invalid { .. } => None,
        }
    }
}

/// Itemized round score. Invalid books contribute 0 so that live subtotals
/// still work while the user is typing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundScore {
    pub books: Vec<BookLine>,
    pub books_total: Points,
    pub other_table_points: Points,
    pub red_threes: Points,
    pub went_down_first_bonus: Points,
    pub going_out_bonus: Points,
    /// The black-3 meld bonus plus the melded cards' own value.
    pub black_three_meld: Points,
    /// Always ≤ 0.
    pub held_penalty: Points,
    pub total: Points,
}

pub fn score_entry(rules: &RuleSet, entry: &RoundEntry) -> RoundScore {
    let books: Vec<BookLine> = entry
        .books
        .iter()
        .map(|book| match evaluate_book(rules, book) {
            Ok(value) => BookLine::Valid(value),
            Err(error) => BookLine::Invalid { error },
        })
        .collect();
    let books_total = books
        .iter()
        .filter_map(BookLine::value)
        .fold(0, |acc: Points, v| acc.saturating_add(v.total));
    let red_threes = pts(u32::from(entry.red_threes_laid), rules.red_three.laid_down)
        .saturating_add(pts(
            u32::from(entry.red_threes_caught),
            rules.red_three.caught,
        ));
    let went_down_first_bonus = if entry.went_down_first {
        Points::from(rules.going_down_first_bonus)
    } else {
        0
    };
    let going_out_bonus = if entry.went_out {
        Points::from(rules.going_out_bonus)
    } else {
        0
    };
    // The cards' own value is counted here, so the players must not also
    // count them in "other cards on the table".
    let black_three_meld = match entry.black_threes_melded {
        count @ (3 | 4) => Points::from(rules.black_three_meld.bonus(count))
            .saturating_add(pts(u32::from(count), rules.card_values.black_three)),
        _ => 0,
    };
    let other_table_points = Points::from(entry.other_table_points);
    let held_penalty = -Points::from(entry.held_points);
    let total = [
        books_total,
        other_table_points,
        red_threes,
        went_down_first_bonus,
        going_out_bonus,
        black_three_meld,
        held_penalty,
    ]
    .into_iter()
    .fold(0, Points::saturating_add);

    RoundScore {
        books,
        books_total,
        other_table_points,
        red_threes,
        went_down_first_bonus,
        going_out_bonus,
        black_three_meld,
        held_penalty,
        total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::BookEntry;
    use crate::cards::Rank;
    use crate::presets::{hand_and_foot, hand_knee_and_foot};

    #[test]
    fn empty_entry_scores_zero() {
        let s = score_entry(&hand_and_foot(), &RoundEntry::empty(TeamId::new()));
        assert_eq!(s.total, 0);
        assert!(s.books.is_empty());
    }

    #[test]
    fn full_entry() {
        let entry = RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Eight),
                BookEntry::dirty(Rank::King, 2, 0),
            ],
            red_threes_laid: 1,
            other_table_points: 85,
            held_points: 45,
            went_out: true,
            ..RoundEntry::empty(TeamId::new())
        };
        let s = score_entry(&hand_and_foot(), &entry);
        assert_eq!(s.books_total, 960);
        assert_eq!(s.red_threes, 100);
        assert_eq!(s.going_out_bonus, 100);
        assert_eq!(s.held_penalty, -45);
        assert_eq!(s.total, 570 + 390 + 100 + 85 + 100 - 45);
    }

    #[test]
    fn caught_red_threes_cost_points() {
        let entry = RoundEntry {
            red_threes_caught: 2,
            ..RoundEntry::empty(TeamId::new())
        };
        assert_eq!(score_entry(&hand_and_foot(), &entry).total, -200);
    }

    #[test]
    fn going_down_first_bonus_depends_on_rules() {
        let entry = RoundEntry {
            went_down_first: true,
            ..RoundEntry::empty(TeamId::new())
        };
        assert_eq!(score_entry(&hand_and_foot(), &entry).total, 100);
        assert_eq!(score_entry(&hand_knee_and_foot(), &entry).total, 100);
        let mut no_bonus = hand_and_foot();
        no_bonus.going_down_first_bonus = 0;
        assert_eq!(score_entry(&no_bonus, &entry).total, 0);
    }

    #[test]
    fn black_three_meld_adds_its_bonus_and_the_cards() {
        use crate::rules::BlackThreeMeld;

        let mut rules = hand_and_foot();
        rules.black_three_meld = BlackThreeMeld {
            three: 100,
            four: 200,
        };
        let entry = |n| RoundEntry {
            black_threes_melded: n,
            ..RoundEntry::empty(TeamId::new())
        };
        let three = score_entry(&rules, &entry(3));
        assert_eq!(three.black_three_meld, 115); // 100 + 3 × 5
        assert_eq!(three.total, 115);
        assert_eq!(score_entry(&rules, &entry(4)).black_three_meld, 220); // 200 + 4 × 5
        let none = score_entry(&rules, &entry(0));
        assert_eq!((none.black_three_meld, none.total), (0, 0));
    }

    #[test]
    fn black_threes_melded_is_left_out_of_json_when_zero() {
        let entry = RoundEntry::empty(TeamId::new());
        let json = serde_json::to_value(&entry).unwrap();
        assert!(json.get("black_threes_melded").is_none(), "{json}");
        let back: RoundEntry = serde_json::from_value(json).unwrap();
        assert_eq!(back.black_threes_melded, 0);
        let melded = RoundEntry {
            black_threes_melded: 4,
            ..entry
        };
        assert_eq!(
            serde_json::to_value(&melded).unwrap()["black_threes_melded"],
            4
        );
    }

    #[test]
    fn invalid_books_contribute_nothing_and_carry_an_error() {
        let entry = RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Eight),
                BookEntry::dirty(Rank::King, 4, 0),
            ],
            ..RoundEntry::empty(TeamId::new())
        };
        let s = score_entry(&hand_and_foot(), &entry);
        assert_eq!(s.total, 570);
        assert!(matches!(s.books[0], BookLine::Valid(_)));
        assert!(matches!(s.books[1], BookLine::Invalid { .. }));
        let json = serde_json::to_value(&s.books[1]).unwrap();
        assert_eq!(json["status"], "invalid");
    }
}

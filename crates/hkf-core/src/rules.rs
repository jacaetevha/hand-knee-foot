//! The data-driven rule model. A preset is a saved `RuleSet`.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::cards::{CardValues, Rank};
use crate::error::RulesError;
use crate::ids::{BookTypeId, PresetId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Pile {
    Hand,
    Knee,
    Foot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RoundRule {
    pub meld_minimum: u32,
    /// Optional rounds must come after every required round.
    pub optional: bool,
}

/// Signed points per red 3: `laid_down` is normally positive, `caught` negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RedThree {
    pub laid_down: i32,
    pub caught: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum BookKind {
    /// Naturals only.
    Clean,
    /// Naturals plus up to `max_wilds_in_dirty` wild cards.
    Dirty,
    /// Wild cards only.
    Wild,
    /// A book of a specific rank (e.g. 5s or 7s) with its own value.
    Special,
}

impl BookKind {
    pub fn label(self) -> &'static str {
        match self {
            BookKind::Clean => "clean",
            BookKind::Dirty => "dirty",
            BookKind::Wild => "wild-card",
            BookKind::Special => "special",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BookType {
    pub id: BookTypeId,
    pub label: String,
    /// Display hint for the UI, e.g. "red", "black", "gold".
    pub color: String,
    /// The book bonus (the cards in the book are counted on top of it).
    pub points: i32,
    pub kind: BookKind,
    /// Only meaningful for `Special`: may the book contain wild cards?
    pub allow_wilds: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpecialRank {
    pub rank: Rank,
    pub book_type: BookTypeId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RequiredBook {
    pub book_type: BookTypeId,
    pub count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RuleSet {
    pub id: PresetId,
    pub name: String,
    /// Built-ins are read-only; `duplicate` makes an editable copy.
    pub builtin: bool,
    pub rounds: Vec<RoundRule>,
    pub piles: Vec<Pile>,
    pub card_values: CardValues,
    pub red_three: RedThree,
    pub book_size: u8,
    pub max_wilds_in_dirty: u8,
    pub book_types: Vec<BookType>,
    pub special_ranks: Vec<SpecialRank>,
    /// "Making book": books needed before a team may go out. Empty = none.
    pub required_books: Vec<RequiredBook>,
    pub going_out_bonus: i32,
    pub going_down_first_bonus: i32,
    /// Play-rule reminders shown in the UI (not enforced).
    pub notes: String,
}

impl RuleSet {
    /// Check every invariant in spec §3.1; the first problem found.
    pub fn validate(&self) -> Result<(), RulesError> {
        match self.validate_all().into_iter().next() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Every problem at once, in form order, so an editor can show each one
    /// next to its field (`RulesError::field`). Empty means valid.
    pub fn validate_all(&self) -> Vec<RulesError> {
        let mut errors = Vec::new();
        let mut report = |error: RulesError| {
            if !errors.contains(&error) {
                errors.push(error);
            }
        };

        if self.name.trim().is_empty() {
            report(RulesError::EmptyName);
        }
        match self.rounds.first() {
            None => report(RulesError::NoRounds),
            Some(first) if first.optional => report(RulesError::FirstRoundOptional),
            Some(_) => {}
        }
        let mut seen_optional = false;
        for (i, round) in self.rounds.iter().enumerate() {
            if round.optional {
                seen_optional = true;
            } else if seen_optional {
                report(RulesError::OptionalBeforeRequired(i + 1));
                break;
            }
        }
        if self.piles.is_empty() {
            report(RulesError::NoPiles);
        }
        let mut piles = HashSet::new();
        if !self.piles.iter().all(|p| piles.insert(*p)) {
            report(RulesError::DuplicatePile);
        }
        if self.book_size < 3 {
            report(RulesError::BookSizeTooSmall);
        }
        if self.max_wilds_in_dirty >= self.book_size {
            report(RulesError::TooManyWildsAllowed);
        }

        let mut ids = HashSet::new();
        for book in &self.book_types {
            if book.id.as_str().trim().is_empty() || book.label.trim().is_empty() {
                report(RulesError::UnnamedBookType);
            }
            if !ids.insert(&book.id) {
                report(RulesError::DuplicateBookType(book.id.to_string()));
            }
        }
        for kind in [BookKind::Clean, BookKind::Dirty] {
            let found = self.book_types.iter().filter(|b| b.kind == kind).count();
            if found != 1 {
                report(RulesError::WrongKindCount {
                    kind: kind.label().to_string(),
                    found,
                });
            }
        }
        if self
            .book_types
            .iter()
            .filter(|b| b.kind == BookKind::Wild)
            .count()
            > 1
        {
            report(RulesError::MultipleWild);
        }

        let mut ranks = HashSet::new();
        for special in &self.special_ranks {
            let is_special = self
                .book_type(&special.book_type)
                .is_some_and(|b| b.kind == BookKind::Special);
            if !is_special {
                report(RulesError::SpecialRankNotSpecial {
                    rank: special.rank.label().to_string(),
                    book_type: special.book_type.to_string(),
                });
            }
            if !ranks.insert(special.rank) {
                report(RulesError::DuplicateSpecialRank(
                    special.rank.label().to_string(),
                ));
            }
        }
        for book in self
            .book_types
            .iter()
            .filter(|b| b.kind == BookKind::Special)
        {
            if !self.special_ranks.iter().any(|s| s.book_type == book.id) {
                report(RulesError::UnmappedSpecialType(book.id.to_string()));
            }
        }
        let mut required_ids = HashSet::new();
        for required in &self.required_books {
            let id = required.book_type.to_string();
            if self.book_type(&required.book_type).is_none() {
                report(RulesError::UnknownRequiredBook(id.clone()));
            }
            if !required_ids.insert(&required.book_type) {
                report(RulesError::DuplicateRequiredBook(id.clone()));
            }
            if required.count == 0 {
                report(RulesError::ZeroRequiredBooks(id));
            }
        }
        errors
    }

    pub fn book_type(&self, id: &BookTypeId) -> Option<&BookType> {
        self.book_types.iter().find(|b| &b.id == id)
    }

    pub fn book_type_of_kind(&self, kind: BookKind) -> Option<&BookType> {
        self.book_types.iter().find(|b| b.kind == kind)
    }

    /// The special book type for `rank`, if the rules have one.
    pub fn special_type_for(&self, rank: Rank) -> Option<&BookType> {
        self.special_ranks
            .iter()
            .find(|s| s.rank == rank)
            .and_then(|s| self.book_type(&s.book_type))
            .filter(|b| b.kind == BookKind::Special)
    }

    pub fn required_round_count(&self) -> usize {
        self.rounds.iter().filter(|r| !r.optional).count()
    }

    /// An editable copy with a new id.
    pub fn duplicate(&self, name: impl Into<String>) -> RuleSet {
        RuleSet {
            id: PresetId::new(Uuid::new_v4().to_string()),
            name: name.into(),
            builtin: false,
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::RulesField;
    use crate::presets::{hand_and_foot, hand_knee_and_foot};

    #[test]
    fn builtins_are_valid() {
        hand_and_foot().validate().unwrap();
        hand_knee_and_foot().validate().unwrap();
    }

    #[test]
    fn needs_rounds() {
        let mut r = hand_and_foot();
        r.rounds.clear();
        assert_eq!(r.validate(), Err(RulesError::NoRounds));
    }

    #[test]
    fn first_round_cannot_be_optional() {
        let mut r = hand_and_foot();
        r.rounds[0].optional = true;
        assert_eq!(r.validate(), Err(RulesError::FirstRoundOptional));
    }

    #[test]
    fn optional_rounds_must_be_trailing() {
        let mut r = hand_knee_and_foot();
        r.rounds[2].optional = true; // round 4 is still required
        assert_eq!(r.validate(), Err(RulesError::OptionalBeforeRequired(4)));
    }

    #[test]
    fn book_size_and_wild_limit() {
        let mut r = hand_and_foot();
        r.book_size = 2;
        assert_eq!(r.validate(), Err(RulesError::BookSizeTooSmall));
        let mut r = hand_and_foot();
        r.max_wilds_in_dirty = 7;
        assert_eq!(r.validate(), Err(RulesError::TooManyWildsAllowed));
    }

    #[test]
    fn needs_exactly_one_clean_and_dirty() {
        let mut r = hand_and_foot();
        r.book_types.retain(|b| b.kind != BookKind::Dirty);
        assert_eq!(
            r.validate(),
            Err(RulesError::WrongKindCount {
                kind: "dirty".into(),
                found: 0
            })
        );
    }

    #[test]
    fn special_rank_must_point_at_special_type() {
        let mut r = hand_knee_and_foot();
        r.special_ranks[0].book_type = BookTypeId::new("clean");
        assert_eq!(
            r.validate(),
            Err(RulesError::SpecialRankNotSpecial {
                rank: "5".into(),
                book_type: "clean".into()
            })
        );
    }

    #[test]
    fn required_book_must_exist() {
        let mut r = hand_and_foot();
        r.required_books.push(RequiredBook {
            book_type: BookTypeId::new("bogus"),
            count: 1,
        });
        assert_eq!(
            r.validate(),
            Err(RulesError::UnknownRequiredBook("bogus".into()))
        );
    }

    #[test]
    fn enums_serialize_as_snake_case() {
        assert_eq!(serde_json::to_string(&Pile::Knee).unwrap(), r#""knee""#);
        assert_eq!(
            serde_json::to_string(&BookKind::Special).unwrap(),
            r#""special""#
        );
    }

    #[test]
    fn rejects_duplicate_piles_and_unnamed_book_types() {
        let mut r = hand_and_foot();
        r.piles.push(Pile::Hand);
        assert_eq!(r.validate(), Err(RulesError::DuplicatePile));
        let mut r = hand_and_foot();
        r.book_types[0].label = " ".into();
        assert_eq!(r.validate(), Err(RulesError::UnnamedBookType));
    }

    #[test]
    fn special_types_must_be_reachable() {
        let mut r = hand_knee_and_foot();
        r.special_ranks.retain(|s| s.rank != Rank::Seven);
        assert_eq!(
            r.validate(),
            Err(RulesError::UnmappedSpecialType("sevens".into()))
        );
    }

    #[test]
    fn required_books_must_be_unique_and_positive() {
        let mut r = hand_knee_and_foot();
        r.required_books.push(RequiredBook {
            book_type: BookTypeId::new("clean"),
            count: 1,
        });
        assert_eq!(
            r.validate(),
            Err(RulesError::DuplicateRequiredBook("clean".into()))
        );
        let mut r = hand_knee_and_foot();
        r.required_books[0].count = 0;
        assert_eq!(
            r.validate(),
            Err(RulesError::ZeroRequiredBooks("clean".into()))
        );
    }

    #[test]
    fn validate_all_reports_every_problem_with_its_field() {
        let mut rules = hand_knee_and_foot();
        assert!(rules.validate_all().is_empty());
        rules.name = " ".into();
        rules.book_size = 2;
        rules.required_books[0].count = 0;
        let errors = rules.validate_all();
        assert_eq!(
            errors.iter().map(RulesError::field).collect::<Vec<_>>(),
            [
                RulesField::Name,
                RulesField::BookSize,
                RulesField::MaxWildsInDirty,
                RulesField::RequiredBooks,
            ]
        );
        // `validate` still gives the first one.
        assert_eq!(rules.validate(), Err(RulesError::EmptyName));
    }

    #[test]
    fn validate_all_reports_a_repeated_problem_once() {
        let mut rules = hand_and_foot();
        rules.book_types[0].label = String::new();
        rules.book_types[1].label = String::new();
        assert_eq!(rules.validate_all(), [RulesError::UnnamedBookType]);
    }

    #[test]
    fn lookups() {
        let hkf = hand_knee_and_foot();
        assert_eq!(hkf.required_round_count(), 4);
        assert_eq!(hkf.rounds.len(), 5);
        assert_eq!(
            hkf.special_type_for(Rank::Five).unwrap().id.as_str(),
            "fives"
        );
        assert_eq!(hkf.book_type_of_kind(BookKind::Wild).unwrap().points, 1500);
        let hf = hand_and_foot();
        assert!(hf.special_type_for(Rank::Five).is_none());
        assert!(hf.book_type_of_kind(BookKind::Wild).is_none());
    }

    #[test]
    fn duplicate_makes_an_editable_copy() {
        let copy = hand_knee_and_foot().duplicate("Grandma's rules");
        assert!(!copy.builtin);
        assert_eq!(copy.name, "Grandma's rules");
        assert_ne!(copy.id, hand_knee_and_foot().id);
        assert_eq!(copy.book_types, hand_knee_and_foot().book_types);
    }
}

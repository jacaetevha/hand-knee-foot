//! The data-driven rule model. A preset is a saved `RuleSet`.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::cards::{CardValues, Rank};
use crate::error::RulesError;
use crate::ids::{BookTypeId, PresetId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pile {
    Hand,
    Knee,
    Foot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundRule {
    pub meld_minimum: u32,
    /// Optional rounds must come after every required round.
    pub optional: bool,
}

/// Signed points per red 3: `laid_down` is normally positive, `caught` negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedThree {
    pub laid_down: i32,
    pub caught: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
pub struct SpecialRank {
    pub rank: Rank,
    pub book_type: BookTypeId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequiredBook {
    pub book_type: BookTypeId,
    pub count: u8,
}

/// Bonus for melding black 3s when going out, three or four at a time.
/// A count whose bonus is 0 isn't allowed; both 0 means no black-3 meld at
/// all (the UI hides it). Negative values are allowed, like other bonuses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlackThreeMeld {
    pub three: i32,
    pub four: i32,
}

impl BlackThreeMeld {
    /// Neither count is allowed.
    pub fn is_off(&self) -> bool {
        self.three == 0 && self.four == 0
    }

    /// May `count` black 3s be melded? Only 3 or 4, and only with a bonus.
    pub fn allows(&self, count: u8) -> bool {
        self.bonus(count) != 0
    }

    /// The bonus for melding `count` black 3s (0 for any other count).
    pub fn bonus(&self, count: u8) -> i32 {
        match count {
            3 => self.three,
            4 => self.four,
            _ => 0,
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    /// May cards be added to a book once it is full? Absent in files saved
    /// before it existed (off, so their scores don't change), and left out
    /// again when off.
    #[serde(default, skip_serializing_if = "is_false")]
    pub add_to_full_books: bool,
    pub book_types: Vec<BookType>,
    pub special_ranks: Vec<SpecialRank>,
    /// "Making book": books needed before a team may go out. Empty = none.
    pub required_books: Vec<RequiredBook>,
    pub going_out_bonus: i32,
    pub going_down_first_bonus: i32,
    /// Black-3 meld bonuses. Absent in files saved before it existed (both
    /// 0, so their scores don't change), and left out again when both are 0.
    #[serde(default, skip_serializing_if = "BlackThreeMeld::is_off")]
    pub black_three_meld: BlackThreeMeld,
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

    #[test]
    fn black_three_meld_allows_each_count_that_has_a_bonus() {
        let meld = BlackThreeMeld {
            three: 100,
            four: 0,
        };
        assert!(meld.allows(3));
        assert!(!meld.allows(4));
        assert!(!meld.allows(2));
        assert!(!meld.is_off());
        assert!(BlackThreeMeld::default().is_off());
        // Negative bonuses are allowed, like other bonuses in custom rules.
        assert!(
            BlackThreeMeld {
                three: -50,
                four: 0
            }
            .allows(3)
        );
    }

    #[test]
    fn rules_without_a_black_three_meld_save_and_load_without_it() {
        let mut rules = hand_knee_and_foot();
        rules.black_three_meld = BlackThreeMeld::default();
        let json = serde_json::to_value(&rules).unwrap();
        assert!(json.get("black_three_meld").is_none(), "{json}");
        let back: RuleSet = serde_json::from_value(json).unwrap();
        assert_eq!(back, rules);

        rules.black_three_meld = BlackThreeMeld {
            three: 100,
            four: 200,
        };
        let json = serde_json::to_value(&rules).unwrap();
        assert_eq!(json["black_three_meld"]["four"], 200);
    }

    #[test]
    fn a_preset_saved_before_black_threes_loads_with_the_meld_off() {
        let text = include_str!("../tests/fixtures/v1/preset.json");
        let file: serde_json::Value = serde_json::from_str(text).unwrap();
        let rules: RuleSet = serde_json::from_value(file["data"].clone()).unwrap();
        assert!(rules.black_three_meld.is_off());
        assert!(!rules.add_to_full_books);
    }

    #[test]
    fn add_to_full_books_is_saved_only_when_on() {
        let mut rules = hand_knee_and_foot();
        let json = serde_json::to_value(&rules).unwrap();
        assert!(json.get("add_to_full_books").is_none(), "{json}");
        rules.add_to_full_books = true;
        let json = serde_json::to_value(&rules).unwrap();
        assert_eq!(json["add_to_full_books"], true);
        let back: RuleSet = serde_json::from_value(json).unwrap();
        assert_eq!(back, rules);
    }
}

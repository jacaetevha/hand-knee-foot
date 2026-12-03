//! The Rules screens (spec §8.8): a one-line summary per rule set, and the
//! edits the rule editor makes. Validation itself is the core's
//! (`RuleSet::validate_all`); this only says where each message goes.

use hkf_core::error::{RulesError, RulesField};
use hkf_core::ids::BookTypeId;
use hkf_core::rules::{BookKind, BookType, Pile, RequiredBook, RoundRule, RuleSet, SpecialRank};
use uuid::Uuid;

use crate::model::counter::pile_label;

pub const PILES: [Pile; 3] = [Pile::Hand, Pile::Knee, Pile::Foot];
pub const KINDS: [BookKind; 4] = [
    BookKind::Clean,
    BookKind::Dirty,
    BookKind::Wild,
    BookKind::Special,
];

pub fn kind_label(kind: BookKind) -> &'static str {
    match kind {
        BookKind::Clean => "Clean",
        BookKind::Dirty => "Dirty",
        BookKind::Wild => "Wild card",
        BookKind::Special => "Special rank",
    }
}

/// e.g. "4 rounds + 1 optional · Hand, Knee, Foot · making book".
pub fn summary(rules: &RuleSet) -> String {
    let required = rules.required_round_count();
    let optional = rules.rounds.len() - required;
    let mut parts = vec![if optional == 0 {
        format!("{required} rounds")
    } else {
        format!("{required} rounds + {optional} optional")
    }];
    parts.push(
        rules
            .piles
            .iter()
            .map(|p| pile_label(*p))
            .collect::<Vec<_>>()
            .join(", "),
    );
    if !rules.required_books.is_empty() {
        parts.push("making book".to_string());
    }
    parts.join(" · ")
}

/// The messages that belong next to `field`.
pub fn messages(errors: &[RulesError], field: RulesField) -> Vec<String> {
    errors
        .iter()
        .filter(|e| e.field() == field)
        .map(ToString::to_string)
        .collect()
}

/// A new last round: 30 more than the last meld minimum, and optional if the
/// last one is (so optional rounds stay at the end).
pub fn add_round(rules: &mut RuleSet) {
    let round = rules.rounds.last().map_or(
        RoundRule {
            meld_minimum: 50,
            optional: false,
        },
        |last| RoundRule {
            meld_minimum: last.meld_minimum + 30,
            optional: last.optional,
        },
    );
    rules.rounds.push(round);
}

/// Piles stay in Hand, Knee, Foot order whatever order they're ticked in.
pub fn set_pile(rules: &mut RuleSet, pile: Pile, on: bool) {
    let piles = PILES
        .into_iter()
        .filter(|p| {
            if *p == pile {
                on
            } else {
                rules.piles.contains(p)
            }
        })
        .collect();
    rules.piles = piles;
}

/// A new special-rank book type with a fresh id (ids are never shown).
pub fn add_book_type(rules: &mut RuleSet) {
    rules.book_types.push(BookType {
        id: BookTypeId::new(Uuid::new_v4().to_string()),
        label: "New book".to_string(),
        color: "gold".to_string(),
        points: 1000,
        kind: BookKind::Special,
        allow_wilds: false,
    });
}

/// Removes the type and every rank mapping and requirement that used it.
pub fn remove_book_type(rules: &mut RuleSet, index: usize) {
    if index >= rules.book_types.len() {
        return;
    }
    let id = rules.book_types.remove(index).id;
    rules.special_ranks.retain(|s| s.book_type != id);
    rules.required_books.retain(|r| r.book_type != id);
}

/// Maps the first unmapped rank to the first special type. `false` if there
/// is no special type or no rank left.
pub fn add_special_rank(rules: &mut RuleSet) -> bool {
    let Some(book_type) = rules
        .book_type_of_kind(BookKind::Special)
        .map(|b| b.id.clone())
    else {
        return false;
    };
    let Some(rank) = hkf_core::cards::Rank::ALL
        .into_iter()
        .find(|r| !rules.special_ranks.iter().any(|s| s.rank == *r))
    else {
        return false;
    };
    rules.special_ranks.push(SpecialRank { rank, book_type });
    true
}

/// Requires one of the first book type that isn't required yet. `false` if
/// every type is already required.
pub fn add_required_book(rules: &mut RuleSet) -> bool {
    let Some(book_type) = rules
        .book_types
        .iter()
        .find(|b| !rules.required_books.iter().any(|r| r.book_type == b.id))
        .map(|b| b.id.clone())
    else {
        return false;
    };
    rules.required_books.push(RequiredBook {
        book_type,
        count: 1,
    });
    true
}

#[cfg(test)]
mod tests {
    use hkf_core::cards::Rank;
    use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};

    use super::*;

    #[test]
    fn summaries() {
        assert_eq!(summary(&hand_and_foot()), "4 rounds · Hand, Foot");
        assert_eq!(
            summary(&hand_knee_and_foot()),
            "4 rounds + 1 optional · Hand, Knee, Foot · making book"
        );
    }

    #[test]
    fn messages_go_to_their_field() {
        let mut rules = hand_and_foot();
        rules.name.clear();
        rules.rounds.clear();
        let errors = rules.validate_all();
        assert_eq!(
            messages(&errors, RulesField::Name),
            ["the rule set needs a name"]
        );
        assert_eq!(messages(&errors, RulesField::Rounds).len(), 1);
        assert!(messages(&errors, RulesField::Piles).is_empty());
    }

    #[test]
    fn added_rounds_keep_optional_rounds_last() {
        let mut rules = hand_knee_and_foot();
        add_round(&mut rules);
        assert_eq!(
            rules.rounds.last(),
            Some(&RoundRule {
                meld_minimum: 210,
                optional: true
            })
        );
        assert!(rules.validate_all().is_empty());
        rules.rounds.clear();
        add_round(&mut rules);
        assert_eq!(rules.rounds[0].meld_minimum, 50);
    }

    #[test]
    fn piles_keep_their_order() {
        let mut rules = hand_and_foot();
        set_pile(&mut rules, Pile::Knee, true);
        assert_eq!(rules.piles, [Pile::Hand, Pile::Knee, Pile::Foot]);
        set_pile(&mut rules, Pile::Hand, false);
        assert_eq!(rules.piles, [Pile::Knee, Pile::Foot]);
    }

    #[test]
    fn a_new_special_book_needs_a_rank_until_one_is_mapped() {
        let mut rules = hand_and_foot();
        assert!(!add_special_rank(&mut rules), "no special type yet");
        add_book_type(&mut rules);
        assert!(matches!(
            rules.validate_all()[..],
            [RulesError::UnmappedSpecialType(_)]
        ));
        assert!(add_special_rank(&mut rules));
        assert_eq!(rules.special_ranks[0].rank, Rank::Four);
        assert!(rules.validate_all().is_empty());
    }

    #[test]
    fn removing_a_book_type_removes_what_used_it() {
        let mut rules = hand_knee_and_foot();
        let fives = rules
            .book_types
            .iter()
            .position(|b| b.id.as_str() == "fives")
            .unwrap();
        remove_book_type(&mut rules, fives);
        assert!(rules.special_ranks.iter().all(|s| s.rank != Rank::Five));
        assert!(
            rules
                .required_books
                .iter()
                .all(|r| r.book_type.as_str() != "fives")
        );
        assert!(rules.validate_all().is_empty());
    }

    #[test]
    fn required_books_are_added_once_per_type() {
        let mut rules = hand_and_foot();
        assert!(add_required_book(&mut rules));
        assert!(add_required_book(&mut rules));
        assert!(!add_required_book(&mut rules), "both types are required");
        assert!(rules.validate_all().is_empty());
    }
}

//! Built-in presets (spec §3.2). Ids are fixed so that settings and stats
//! filters stay stable across launches.

use crate::cards::{CardValues, Rank};
use crate::ids::{BookTypeId, PresetId};
use crate::rules::{
    BlackThreeMeld, BookKind, BookType, Pile, RedThree, RequiredBook, RoundRule, RuleSet,
    SpecialRank,
};

pub const HAND_AND_FOOT_ID: &str = "builtin-hf";
pub const HAND_KNEE_AND_FOOT_ID: &str = "builtin-hkf";

fn book(id: &str, label: &str, color: &str, points: i32, kind: BookKind) -> BookType {
    BookType {
        id: BookTypeId::new(id),
        label: label.to_string(),
        color: color.to_string(),
        points,
        kind,
        allow_wilds: false,
    }
}

fn rounds(minimums: &[u32], optional_from: usize) -> Vec<RoundRule> {
    minimums
        .iter()
        .enumerate()
        .map(|(i, &meld_minimum)| RoundRule {
            meld_minimum,
            optional: i >= optional_from,
        })
        .collect()
}

pub fn hand_and_foot() -> RuleSet {
    RuleSet {
        id: PresetId::new(HAND_AND_FOOT_ID),
        name: "Hand & Foot".to_string(),
        builtin: true,
        rounds: rounds(&[50, 90, 120, 150], 4),
        piles: vec![Pile::Hand, Pile::Foot],
        card_values: CardValues::default(),
        red_three: RedThree {
            laid_down: 100,
            caught: -100,
        },
        book_size: 7,
        max_wilds_in_dirty: 3,
        book_types: vec![
            book("clean", "Clean", "red", 500, BookKind::Clean),
            book("dirty", "Dirty", "black", 300, BookKind::Dirty),
        ],
        special_ranks: vec![],
        required_books: vec![],
        going_out_bonus: 100,
        going_down_first_bonus: 0,
        black_three_meld: BlackThreeMeld::default(),
        notes: "Dirty books may contain at most 3 wild cards.".to_string(),
    }
}

pub fn hand_knee_and_foot() -> RuleSet {
    let required = ["clean", "dirty", "wild", "fives", "sevens"]
        .into_iter()
        .map(|id| RequiredBook {
            book_type: BookTypeId::new(id),
            count: 1,
        })
        .collect();
    RuleSet {
        id: PresetId::new(HAND_KNEE_AND_FOOT_ID),
        name: "Hand, Knee & Foot".to_string(),
        builtin: true,
        rounds: rounds(&[50, 90, 120, 150, 180], 4),
        piles: vec![Pile::Hand, Pile::Knee, Pile::Foot],
        card_values: CardValues::default(),
        red_three: RedThree {
            laid_down: 100,
            caught: -100,
        },
        book_size: 7,
        max_wilds_in_dirty: 3,
        book_types: vec![
            book("clean", "Clean", "red", 500, BookKind::Clean),
            book("dirty", "Dirty", "black", 300, BookKind::Dirty),
            book("wild", "Wild", "gold", 1500, BookKind::Wild),
            book("fives", "5s", "blue", 1000, BookKind::Special),
            book("sevens", "7s", "green", 1000, BookKind::Special),
        ],
        special_ranks: vec![
            SpecialRank {
                rank: Rank::Five,
                book_type: BookTypeId::new("fives"),
            },
            SpecialRank {
                rank: Rank::Seven,
                book_type: BookTypeId::new("sevens"),
            },
        ],
        required_books: required,
        going_out_bonus: 100,
        going_down_first_bonus: 100,
        black_three_meld: BlackThreeMeld::default(),
        notes: "Making book: one clean, one dirty, one wild-card, one 5s and one 7s book are \
                required before going out. Dirty books may contain at most 3 wild cards."
            .to_string(),
    }
}

/// Built-ins in display order.
pub fn builtin_presets() -> Vec<RuleSet> {
    vec![hand_and_foot(), hand_knee_and_foot()]
}

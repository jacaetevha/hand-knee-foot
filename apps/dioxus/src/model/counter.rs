//! The card-counter helper (spec §4.5): +/− per card category, one column per pile.

use hkf_core::cards::{CardCounts, CardValues, count_points};
use hkf_core::rules::Pile;

pub fn pile_label(pile: Pile) -> &'static str {
    match pile {
        Pile::Hand => "Hand",
        Pile::Knee => "Knee",
        Pile::Foot => "Foot",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardCategory {
    Joker,
    Two,
    Ace,
    EightToKing,
    FourToSeven,
    BlackThree,
}

impl CardCategory {
    /// Red 3s are not here: they have their own fields on a round entry.
    pub const ALL: [CardCategory; 6] = [
        CardCategory::Joker,
        CardCategory::Two,
        CardCategory::Ace,
        CardCategory::EightToKing,
        CardCategory::FourToSeven,
        CardCategory::BlackThree,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CardCategory::Joker => "Joker",
            CardCategory::Two => "2",
            CardCategory::Ace => "A",
            CardCategory::EightToKing => "8–K",
            CardCategory::FourToSeven => "4–7",
            CardCategory::BlackThree => "Black 3",
        }
    }

    pub fn value(self, values: &CardValues) -> i32 {
        match self {
            CardCategory::Joker => values.joker,
            CardCategory::Two => values.two,
            CardCategory::Ace => values.ace,
            CardCategory::EightToKing => values.eight_to_king,
            CardCategory::FourToSeven => values.four_to_seven,
            CardCategory::BlackThree => values.black_three,
        }
    }

    pub fn get(self, counts: &CardCounts) -> u32 {
        match self {
            CardCategory::Joker => counts.jokers,
            CardCategory::Two => counts.twos,
            CardCategory::Ace => counts.aces,
            CardCategory::EightToKing => counts.eight_to_king,
            CardCategory::FourToSeven => counts.four_to_seven,
            CardCategory::BlackThree => counts.black_threes,
        }
    }

    pub fn set(self, counts: &mut CardCounts, n: u32) {
        let field = match self {
            CardCategory::Joker => &mut counts.jokers,
            CardCategory::Two => &mut counts.twos,
            CardCategory::Ace => &mut counts.aces,
            CardCategory::EightToKing => &mut counts.eight_to_king,
            CardCategory::FourToSeven => &mut counts.four_to_seven,
            CardCategory::BlackThree => &mut counts.black_threes,
        };
        *field = n;
    }
}

/// Points for all piles together, as the non-negative number a round-entry
/// field holds (custom rules with negative card values clamp at 0).
pub fn total(values: &CardValues, piles: &[CardCounts]) -> u32 {
    let sum = piles
        .iter()
        .map(|counts| count_points(values, counts))
        .fold(0i64, i64::saturating_add);
    u32::try_from(sum.max(0)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_and_set_every_category() {
        let mut counts = CardCounts::default();
        for (i, category) in CardCategory::ALL.into_iter().enumerate() {
            category.set(&mut counts, i as u32 + 1);
        }
        let read: Vec<u32> = CardCategory::ALL.iter().map(|c| c.get(&counts)).collect();
        assert_eq!(read, [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn totals_add_up_across_piles() {
        let values = CardValues::default();
        let hand = CardCounts {
            jokers: 1,
            aces: 2,
            ..CardCounts::default()
        }; // 50 + 40
        let foot = CardCounts {
            four_to_seven: 3,
            black_threes: 1,
            ..CardCounts::default()
        }; // 15 + 5
        assert_eq!(total(&values, &[hand, foot]), 110);
        assert_eq!(total(&values, &[]), 0);
    }

    #[test]
    fn negative_totals_clamp_to_zero() {
        let values = CardValues {
            joker: -50,
            ..CardValues::default()
        };
        let counts = CardCounts {
            jokers: 2,
            ..CardCounts::default()
        };
        assert_eq!(total(&values, &[counts]), 0);
    }
}

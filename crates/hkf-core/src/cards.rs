//! Card ranks and point values.

use serde::{Deserialize, Serialize};

use crate::{Points, pts};

/// The ranks that can form a book. 3s cannot be booked, and 2s are wild.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rank {
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Jack,
    Queen,
    King,
    Ace,
}

impl Rank {
    pub const ALL: [Rank; 11] = [
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
        Rank::Ace,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Rank::Four => "4",
            Rank::Five => "5",
            Rank::Six => "6",
            Rank::Seven => "7",
            Rank::Eight => "8",
            Rank::Nine => "9",
            Rank::Ten => "10",
            Rank::Jack => "J",
            Rank::Queen => "Q",
            Rank::King => "K",
            Rank::Ace => "A",
        }
    }

    /// "Kings", "10s": the rank in the plural.
    pub fn plural(self) -> String {
        match self {
            Rank::Jack => "Jacks".to_string(),
            Rank::Queen => "Queens".to_string(),
            Rank::King => "Kings".to_string(),
            Rank::Ace => "Aces".to_string(),
            _ => format!("{}s", self.label()),
        }
    }
}

/// Both games are played with one more deck than there are players.
pub fn decks_for_players(players: usize) -> u32 {
    u32::try_from(players).unwrap_or(u32::MAX).saturating_add(1)
}

/// Cards of one rank in a deck (also the 2s).
pub const PER_RANK_PER_DECK: u32 = 4;
/// Jokers in a deck.
pub const JOKERS_PER_DECK: u32 = 2;

/// Point value of each card category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardValues {
    pub joker: i32,
    pub two: i32,
    pub ace: i32,
    pub eight_to_king: i32,
    pub four_to_seven: i32,
    pub black_three: i32,
}

impl Default for CardValues {
    fn default() -> Self {
        Self {
            joker: 50,
            two: 20,
            ace: 20,
            eight_to_king: 10,
            four_to_seven: 5,
            black_three: 5,
        }
    }
}

impl CardValues {
    /// Value of one natural card of `rank`.
    pub fn rank_value(&self, rank: Rank) -> i32 {
        match rank {
            Rank::Ace => self.ace,
            Rank::Four | Rank::Five | Rank::Six | Rank::Seven => self.four_to_seven,
            _ => self.eight_to_king,
        }
    }
}

/// Card counts entered in the card-counter helper. Red 3s are excluded on
/// purpose: they have their own fields on a round entry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardCounts {
    pub jokers: u32,
    pub twos: u32,
    pub aces: u32,
    pub eight_to_king: u32,
    pub four_to_seven: u32,
    pub black_threes: u32,
}

/// Total points for a set of counted cards.
pub fn count_points(values: &CardValues, counts: &CardCounts) -> Points {
    [
        pts(counts.jokers, values.joker),
        pts(counts.twos, values.two),
        pts(counts.aces, values.ace),
        pts(counts.eight_to_king, values.eight_to_king),
        pts(counts.four_to_seven, values.four_to_seven),
        pts(counts.black_threes, values.black_three),
    ]
    .into_iter()
    .fold(0, Points::saturating_add)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_card_values() {
        let v = CardValues::default();
        assert_eq!(v.rank_value(Rank::Ace), 20);
        assert_eq!(v.rank_value(Rank::King), 10);
        assert_eq!(v.rank_value(Rank::Eight), 10);
        assert_eq!(v.rank_value(Rank::Seven), 5);
        assert_eq!(v.rank_value(Rank::Four), 5);
        assert_eq!(v.joker, 50);
        assert_eq!(v.two, 20);
        assert_eq!(v.black_three, 5);
    }

    #[test]
    fn rank_labels() {
        let labels: Vec<&str> = Rank::ALL.iter().map(|r| r.label()).collect();
        assert_eq!(
            labels,
            ["4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"]
        );
    }

    #[test]
    fn rank_serializes_as_snake_case() {
        assert_eq!(serde_json::to_string(&Rank::Ace).unwrap(), r#""ace""#);
        assert_eq!(
            serde_json::from_str::<Rank>(r#""four""#).unwrap(),
            Rank::Four
        );
    }

    #[test]
    fn count_points_sums_each_category() {
        let counts = CardCounts {
            jokers: 1,
            twos: 2,
            aces: 1,
            eight_to_king: 3,
            four_to_seven: 4,
            black_threes: 2,
        };
        // 50 + 40 + 20 + 30 + 20 + 10
        assert_eq!(count_points(&CardValues::default(), &counts), 170);
    }

    #[test]
    fn count_points_saturates_instead_of_overflowing() {
        let counts = CardCounts {
            jokers: u32::MAX,
            twos: u32::MAX,
            aces: u32::MAX,
            eight_to_king: u32::MAX,
            four_to_seven: u32::MAX,
            black_threes: u32::MAX,
        };
        let values = CardValues {
            joker: i32::MAX,
            two: i32::MAX,
            ace: i32::MAX,
            eight_to_king: i32::MAX,
            four_to_seven: i32::MAX,
            black_three: i32::MAX,
        };
        assert_eq!(count_points(&values, &counts), i64::MAX);
    }
}

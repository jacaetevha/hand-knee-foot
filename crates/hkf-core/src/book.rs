//! Books entered by face: the app derives the type and sums the card values.

use serde::{Deserialize, Serialize};

use crate::cards::Rank;
use crate::ids::BookTypeId;
use crate::rules::{BookKind, RuleSet};
use crate::{Points, pts};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "rank", rename_all = "snake_case")]
pub enum BookFace {
    Rank(Rank),
    Wild,
}

/// One completed book as entered by the players.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookEntry {
    pub face: BookFace,
    pub twos: u8,
    pub jokers: u8,
}

impl BookEntry {
    pub fn clean(rank: Rank) -> Self {
        Self {
            face: BookFace::Rank(rank),
            twos: 0,
            jokers: 0,
        }
    }

    pub fn dirty(rank: Rank, twos: u8, jokers: u8) -> Self {
        Self {
            face: BookFace::Rank(rank),
            twos,
            jokers,
        }
    }

    pub fn wild(twos: u8, jokers: u8) -> Self {
        Self {
            face: BookFace::Wild,
            twos,
            jokers,
        }
    }

    pub fn wilds(&self) -> u32 {
        u32::from(self.twos) + u32::from(self.jokers)
    }
}

/// The derived type and value of a valid book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookValue {
    pub book_type: BookTypeId,
    pub label: String,
    pub bonus: Points,
    pub card_points: Points,
    pub total: Points,
}

/// Derive a book's type and value (spec §4.2). `Err` holds a human-readable reason.
pub fn evaluate_book(rules: &RuleSet, book: &BookEntry) -> Result<BookValue, String> {
    let size = u32::from(rules.book_size);
    let max_wilds = u32::from(rules.max_wilds_in_dirty);
    let wilds = book.wilds();

    let (book_type, naturals, rank_value) = match book.face {
        BookFace::Wild => {
            let book_type = rules
                .book_type_of_kind(BookKind::Wild)
                .ok_or("these rules have no wild-card book")?;
            if wilds != size {
                return Err(format!(
                    "a wild-card book needs exactly {size} wild cards (has {wilds})"
                ));
            }
            (book_type, 0, 0)
        }
        BookFace::Rank(rank) => {
            if wilds >= size {
                return Err(format!(
                    "a {r} book needs at least one natural {r}",
                    r = rank.label()
                ));
            }
            let book_type = if let Some(special) = rules.special_type_for(rank) {
                if wilds > 0 && !special.allow_wilds {
                    return Err(format!(
                        "a {} book cannot contain wild cards",
                        special.label
                    ));
                }
                special
            } else if wilds == 0 {
                rules
                    .book_type_of_kind(BookKind::Clean)
                    .ok_or("these rules have no clean book")?
            } else {
                rules
                    .book_type_of_kind(BookKind::Dirty)
                    .ok_or("these rules have no dirty book")?
            };
            if wilds > max_wilds {
                return Err(format!("a book may contain at most {max_wilds} wild cards"));
            }
            (book_type, size - wilds, rules.card_values.rank_value(rank))
        }
    };

    let values = &rules.card_values;
    let card_points = pts(naturals, rank_value)
        .saturating_add(pts(u32::from(book.twos), values.two))
        .saturating_add(pts(u32::from(book.jokers), values.joker));
    let bonus = Points::from(book_type.points);
    Ok(BookValue {
        book_type: book_type.id.clone(),
        label: book_type.label.clone(),
        bonus,
        card_points,
        total: bonus.saturating_add(card_points),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::{hand_and_foot, hand_knee_and_foot};

    fn total(rules: &RuleSet, book: BookEntry) -> Points {
        evaluate_book(rules, &book).unwrap().total
    }

    #[test]
    fn clean_books() {
        let hf = hand_and_foot();
        assert_eq!(total(&hf, BookEntry::clean(Rank::Eight)), 570); // 500 + 7×10
        assert_eq!(total(&hf, BookEntry::clean(Rank::Ace)), 640); // 500 + 7×20
        assert_eq!(total(&hf, BookEntry::clean(Rank::Four)), 535); // 500 + 7×5
        let v = evaluate_book(&hf, &BookEntry::clean(Rank::Eight)).unwrap();
        assert_eq!(v.book_type.as_str(), "clean");
        assert_eq!((v.bonus, v.card_points), (500, 70));
    }

    #[test]
    fn dirty_books_count_twos_and_jokers() {
        let hf = hand_and_foot();
        assert_eq!(total(&hf, BookEntry::dirty(Rank::King, 2, 0)), 390); // 300 + 5×10 + 2×20
        assert_eq!(total(&hf, BookEntry::dirty(Rank::King, 2, 1)), 430); // 300 + 4×10 + 40 + 50
        let v = evaluate_book(&hf, &BookEntry::dirty(Rank::King, 1, 0)).unwrap();
        assert_eq!(v.book_type.as_str(), "dirty");
    }

    #[test]
    fn dirty_wild_limit() {
        let err = evaluate_book(&hand_and_foot(), &BookEntry::dirty(Rank::King, 3, 1)).unwrap_err();
        assert!(err.contains("at most 3"), "{err}");
    }

    #[test]
    fn rank_book_needs_a_natural() {
        let err = evaluate_book(&hand_and_foot(), &BookEntry::dirty(Rank::King, 4, 3)).unwrap_err();
        assert!(err.contains("natural"), "{err}");
    }

    #[test]
    fn wild_books() {
        let hkf = hand_knee_and_foot();
        assert_eq!(total(&hkf, BookEntry::wild(4, 3)), 1730); // 1500 + 80 + 150
        assert!(evaluate_book(&hkf, &BookEntry::wild(4, 2)).is_err());
        assert!(evaluate_book(&hand_and_foot(), &BookEntry::wild(4, 3)).is_err());
    }

    #[test]
    fn special_books() {
        let hkf = hand_knee_and_foot();
        let v = evaluate_book(&hkf, &BookEntry::clean(Rank::Seven)).unwrap();
        assert_eq!((v.book_type.as_str(), v.total), ("sevens", 1035));
        assert_eq!(total(&hkf, BookEntry::clean(Rank::Five)), 1035);
        let err = evaluate_book(&hkf, &BookEntry::dirty(Rank::Five, 1, 0)).unwrap_err();
        assert!(err.contains("cannot contain wild"), "{err}");
        // In Hand & Foot a 7s book is just a clean book.
        assert_eq!(total(&hand_and_foot(), BookEntry::clean(Rank::Seven)), 535);
    }

    #[test]
    fn special_books_with_wilds_allowed_respect_the_limit() {
        let mut hkf = hand_knee_and_foot();
        hkf.book_types
            .iter_mut()
            .find(|b| b.id.as_str() == "fives")
            .unwrap()
            .allow_wilds = true;
        assert_eq!(total(&hkf, BookEntry::dirty(Rank::Five, 1, 0)), 1050); // 1000 + 6×5 + 20
        assert!(evaluate_book(&hkf, &BookEntry::dirty(Rank::Five, 4, 0)).is_err());
    }
}

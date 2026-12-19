//! Books entered by face: the app derives the type and sums the card values.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::cards::Rank;
use crate::ids::BookTypeId;
use crate::rules::{BookKind, RuleSet};
use crate::{Points, pts};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "rank", rename_all = "snake_case")]
pub enum BookFace {
    Rank(Rank),
    Wild,
}

/// One completed book as entered by the players.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookEntry {
    pub face: BookFace,
    /// Every 2 and Joker in the book, added ones included.
    pub twos: u8,
    pub jokers: u8,
    /// Cards added after the book was full (`RuleSet::add_to_full_books`),
    /// so the book holds `book_size + added` cards. Absent in older files.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub added: u8,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

impl BookEntry {
    pub fn clean(rank: Rank) -> Self {
        Self {
            face: BookFace::Rank(rank),
            twos: 0,
            jokers: 0,
            added: 0,
        }
    }

    pub fn dirty(rank: Rank, twos: u8, jokers: u8) -> Self {
        Self {
            face: BookFace::Rank(rank),
            twos,
            jokers,
            added: 0,
        }
    }

    pub fn wild(twos: u8, jokers: u8) -> Self {
        Self {
            face: BookFace::Wild,
            twos,
            jokers,
            added: 0,
        }
    }

    pub fn wilds(&self) -> u32 {
        u32::from(self.twos) + u32::from(self.jokers)
    }

    /// The same book with `added` cards beyond a full book.
    pub fn with_added(self, added: u8) -> Self {
        Self { added, ..self }
    }

    /// Every card in the book: a full book plus the added ones.
    pub fn cards(&self, book_size: u8) -> u32 {
        u32::from(book_size) + u32::from(self.added)
    }

    /// The natural cards: every card that isn't a 2 or a Joker (none in a
    /// wild-card book).
    pub fn naturals(&self, book_size: u8) -> u32 {
        match self.face {
            BookFace::Rank(_) => self.cards(book_size).saturating_sub(self.wilds()),
            BookFace::Wild => 0,
        }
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

/// Why a book is not valid. `field` says which control to highlight.
// Tagged `code`, not `kind`: `NoBookOfKind` has a `kind` field.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum BookError {
    #[error("these rules have no wild-card book")]
    NoWildBook,
    /// Only reachable with rules that fail `RuleSet::validate`.
    #[error("these rules have no {} book", .kind.label())]
    NoBookOfKind { kind: BookKind },
    #[error("a wild-card book needs exactly {needed} wild cards (has {found})")]
    WrongWildCount { needed: u32, found: u32 },
    #[error("a {r} book needs at least one natural {r}", r = .rank.label())]
    NoNatural { rank: Rank },
    #[error("a {label} book cannot contain wild cards")]
    WildsNotAllowed { label: String },
    #[error("a book may contain at most {max} wild cards")]
    TooManyWilds { max: u32 },
    #[error("these rules don't allow adding cards to a full book")]
    AddingNotAllowed,
}

/// The part of a book entry a `BookError` is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BookField {
    /// The rank or Wild chosen for the book.
    Face,
    /// The 2s and Jokers counts.
    Wilds,
    /// The count of cards added to the full book.
    Added,
}

impl BookError {
    pub fn field(&self) -> BookField {
        match self {
            BookError::NoWildBook | BookError::NoBookOfKind { .. } => BookField::Face,
            BookError::WrongWildCount { .. }
            | BookError::NoNatural { .. }
            | BookError::WildsNotAllowed { .. }
            | BookError::TooManyWilds { .. } => BookField::Wilds,
            BookError::AddingNotAllowed => BookField::Added,
        }
    }
}

/// Derive a book's type and value (spec §4.2). Cards added to a full book
/// count like the rest of its cards; added wild cards still count toward a
/// dirty book's wild-card limit.
pub fn evaluate_book(rules: &RuleSet, book: &BookEntry) -> Result<BookValue, BookError> {
    if book.added > 0 && !rules.add_to_full_books {
        return Err(BookError::AddingNotAllowed);
    }
    let size = book.cards(rules.book_size);
    let max_wilds = u32::from(rules.max_wilds_in_dirty);
    let wilds = book.wilds();
    let of_kind = |kind| {
        rules
            .book_type_of_kind(kind)
            .ok_or(BookError::NoBookOfKind { kind })
    };

    let (book_type, naturals, rank_value) = match book.face {
        BookFace::Wild => {
            let book_type = rules
                .book_type_of_kind(BookKind::Wild)
                .ok_or(BookError::NoWildBook)?;
            if wilds != size {
                return Err(BookError::WrongWildCount {
                    needed: size,
                    found: wilds,
                });
            }
            (book_type, 0, 0)
        }
        BookFace::Rank(rank) => {
            if wilds >= size {
                return Err(BookError::NoNatural { rank });
            }
            let book_type = if let Some(special) = rules.special_type_for(rank) {
                if wilds > 0 && !special.allow_wilds {
                    return Err(BookError::WildsNotAllowed {
                        label: special.label.clone(),
                    });
                }
                special
            } else if wilds == 0 {
                of_kind(BookKind::Clean)?
            } else {
                of_kind(BookKind::Dirty)?
            };
            if wilds > max_wilds {
                return Err(BookError::TooManyWilds { max: max_wilds });
            }
            (
                book_type,
                book.naturals(rules.book_size),
                rules.card_values.rank_value(rank),
            )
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
    fn book_errors_serialize_with_a_code() {
        let json = serde_json::to_value(BookError::TooManyWilds { max: 3 }).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "code": "too_many_wilds", "max": 3 })
        );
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
        assert_eq!(err, BookError::TooManyWilds { max: 3 });
        assert_eq!(err.field(), BookField::Wilds);
        assert_eq!(err.to_string(), "a book may contain at most 3 wild cards");
    }

    #[test]
    fn rank_book_needs_a_natural() {
        let err = evaluate_book(&hand_and_foot(), &BookEntry::dirty(Rank::King, 4, 3)).unwrap_err();
        assert_eq!(err, BookError::NoNatural { rank: Rank::King });
        assert_eq!(err.to_string(), "a K book needs at least one natural K");
    }

    #[test]
    fn wild_books() {
        let hkf = hand_knee_and_foot();
        assert_eq!(total(&hkf, BookEntry::wild(4, 3)), 1730); // 1500 + 80 + 150
        assert_eq!(
            evaluate_book(&hkf, &BookEntry::wild(4, 2)),
            Err(BookError::WrongWildCount {
                needed: 7,
                found: 6
            })
        );
        let err = evaluate_book(&hand_and_foot(), &BookEntry::wild(4, 3)).unwrap_err();
        assert_eq!(err, BookError::NoWildBook);
        assert_eq!(err.field(), BookField::Face);
    }

    #[test]
    fn special_books() {
        let hkf = hand_knee_and_foot();
        let v = evaluate_book(&hkf, &BookEntry::clean(Rank::Seven)).unwrap();
        assert_eq!((v.book_type.as_str(), v.total), ("sevens", 1035));
        assert_eq!(total(&hkf, BookEntry::clean(Rank::Five)), 1035);
        let err = evaluate_book(&hkf, &BookEntry::dirty(Rank::Five, 1, 0)).unwrap_err();
        assert_eq!(err.to_string(), "a 5s book cannot contain wild cards");
        assert_eq!(err.field(), BookField::Wilds);
        // In Hand & Foot a 7s book is just a clean book.
        assert_eq!(total(&hand_and_foot(), BookEntry::clean(Rank::Seven)), 535);
    }

    #[test]
    fn cards_added_to_a_full_book_count() {
        let hf = hand_and_foot();
        assert!(hf.add_to_full_books);
        // 500 + 9×10
        assert_eq!(total(&hf, BookEntry::clean(Rank::Eight).with_added(2)), 590);
        // 300 + 6×10 + 2×20: the added 2 makes 8 cards, 6 of them Kings.
        assert_eq!(
            total(&hf, BookEntry::dirty(Rank::King, 2, 0).with_added(1)),
            400
        );
        // The wild-card limit counts added wilds too.
        assert_eq!(
            evaluate_book(&hf, &BookEntry::dirty(Rank::King, 4, 0).with_added(3)),
            Err(BookError::TooManyWilds { max: 3 })
        );
    }

    #[test]
    fn adding_to_a_full_book_needs_the_rule() {
        let hkf = hand_knee_and_foot();
        assert!(!hkf.add_to_full_books);
        let err = evaluate_book(&hkf, &BookEntry::clean(Rank::Eight).with_added(1)).unwrap_err();
        assert_eq!(err, BookError::AddingNotAllowed);
        assert_eq!(err.field(), BookField::Added);
        assert_eq!(
            err.to_string(),
            "these rules don't allow adding cards to a full book"
        );

        let mut hkf = hkf;
        hkf.add_to_full_books = true;
        // A wild-card book with one added card needs 8 wild cards.
        assert_eq!(
            evaluate_book(&hkf, &BookEntry::wild(4, 3).with_added(1)),
            Err(BookError::WrongWildCount {
                needed: 8,
                found: 7
            })
        );
        assert_eq!(total(&hkf, BookEntry::wild(5, 3).with_added(1)), 1750); // 1500 + 100 + 150
    }

    #[test]
    fn added_is_left_out_of_json_when_zero() {
        let json = serde_json::to_value(BookEntry::clean(Rank::Eight)).unwrap();
        assert!(json.get("added").is_none(), "{json}");
        let back: BookEntry = serde_json::from_value(json).unwrap();
        assert_eq!(back, BookEntry::clean(Rank::Eight));
        let json = serde_json::to_value(BookEntry::clean(Rank::Eight).with_added(2)).unwrap();
        assert_eq!(json["added"], 2);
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

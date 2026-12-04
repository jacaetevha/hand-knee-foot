//! A small playing card drawn in HTML and CSS: the book picker's buttons and
//! the face of each book on Score Round. Books have no suit, so each rank
//! gets a fixed one, alternating red and black along the row; it is only
//! decoration, and screen readers get the rank alone.

use dioxus::prelude::*;
use hkf_core::book::BookFace;
use hkf_core::cards::Rank;

/// U+FE0E asks for the text glyph, so no platform draws an emoji heart.
const SUITS: [(&str, bool); 4] = [
    ("♠\u{FE0E}", false),
    ("♥\u{FE0E}", true),
    ("♣\u{FE0E}", false),
    ("♦\u{FE0E}", true),
];

/// The decorative suit for a rank: `(glyph, is_red)`.
fn suit(rank: Rank) -> (&'static str, bool) {
    let index = Rank::ALL.iter().position(|r| *r == rank).unwrap_or(0);
    SUITS[index % SUITS.len()]
}

/// "Kings", "10s": what a book of this face is called.
pub fn face_name(face: BookFace) -> String {
    match face {
        BookFace::Wild => "wild cards".to_string(),
        BookFace::Rank(rank) => match rank {
            Rank::Jack => "Jacks".to_string(),
            Rank::Queen => "Queens".to_string(),
            Rank::King => "Kings".to_string(),
            Rank::Ace => "Aces".to_string(),
            _ => format!("{}s", rank.label()),
        },
    }
}

/// The card itself. Hidden from screen readers: the button or row around it
/// names the book.
#[component]
pub fn PlayingCard(face: BookFace) -> Element {
    let (rank, glyph, colour) = match face {
        BookFace::Rank(rank) => {
            let (glyph, red) = suit(rank);
            (rank.label(), glyph, if red { "red" } else { "black" })
        }
        BookFace::Wild => ("W", "★", "wild"),
    };
    rsx! {
        span { class: "playing-card {colour}", "aria-hidden": "true",
            span { class: "corner", span { "{rank}" } span { "{glyph}" } }
            span { class: "pip", "{glyph}" }
            if face == BookFace::Wild {
                span { class: "caption", "Wild" }
            } else {
                span { class: "corner bottom", span { "{rank}" } span { "{glyph}" } }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suits_alternate_red_and_black_along_the_ranks() {
        let reds: Vec<bool> = Rank::ALL.iter().map(|r| suit(*r).1).collect();
        assert!(reds.windows(2).all(|w| w[0] != w[1]), "{reds:?}");
    }

    #[test]
    fn books_are_named_in_the_plural() {
        assert_eq!(face_name(BookFace::Rank(Rank::King)), "Kings");
        assert_eq!(face_name(BookFace::Rank(Rank::Ten)), "10s");
        assert_eq!(face_name(BookFace::Wild), "wild cards");
    }

    #[test]
    fn a_card_shows_its_rank_and_a_suit() {
        fn root() -> Element {
            rsx! {
                PlayingCard { face: BookFace::Rank(Rank::Queen) }
                PlayingCard { face: BookFace::Wild }
            }
        }
        let html = crate::testing::render(root);
        assert!(html.contains(r#"class="playing-card"#), "{html}");
        assert!(html.contains(">Q<"), "{html}");
        assert!(html.contains("playing-card wild"), "{html}");
        assert!(html.contains(">Wild<"), "{html}");
    }
}

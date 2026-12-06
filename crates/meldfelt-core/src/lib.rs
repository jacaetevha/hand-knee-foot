//! Core logic for Meldfelt, the Hand & Foot / Hand, Knee & Foot scorer.
//!
//! The UI apps never compute scores themselves: they send inputs here and
//! render what comes back.

/// Score points. Signed (scores can be negative) and 64-bit, with saturating
/// arithmetic throughout so that no input can overflow.
pub type Points = i64;

pub mod book;
pub mod cards;
pub mod error;
pub mod exchange;
pub mod game;
pub mod ids;
pub mod presets;
pub mod roster;
pub mod rules;
pub mod scoring;
pub mod stats;
pub mod store;
pub mod theme;
pub mod validate;

/// `n` cards worth `value` each, saturating.
pub(crate) fn pts(n: u32, value: i32) -> Points {
    Points::from(n).saturating_mul(Points::from(value))
}

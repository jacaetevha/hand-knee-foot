//! Core logic for the Hand & Foot / Hand, Knee & Foot scorer.
//!
//! The UI apps never compute scores themselves: they send inputs here and
//! render what comes back.

/// Score points. Signed (scores can be negative) and 64-bit, with saturating
/// arithmetic throughout so that no input can overflow.
pub type Points = i64;

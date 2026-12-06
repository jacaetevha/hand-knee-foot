//! The read-only half of the Rules screens (spec §8.8, §13): a one-line
//! summary per rule set and the labels for book kinds and piles. The edits a
//! rule editor makes stay in each app.

use meldfelt_core::rules::{BookKind, Pile, RuleSet};

pub fn pile_label(pile: Pile) -> &'static str {
    match pile {
        Pile::Hand => "Hand",
        Pile::Knee => "Knee",
        Pile::Foot => "Foot",
    }
}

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

#[cfg(test)]
mod tests {
    use meldfelt_core::presets::{hand_and_foot, hand_knee_and_foot};

    use super::*;

    #[test]
    fn summaries() {
        assert_eq!(
            summary(&hand_and_foot()),
            "4 rounds · Hand, Foot · making book"
        );
        assert_eq!(
            summary(&hand_knee_and_foot()),
            "4 rounds + 1 optional · Hand, Knee, Foot · making book"
        );
    }

    #[test]
    fn labels_name_every_kind_and_pile() {
        let kinds = [
            BookKind::Clean,
            BookKind::Dirty,
            BookKind::Wild,
            BookKind::Special,
        ]
        .map(kind_label);
        assert_eq!(kinds, ["Clean", "Dirty", "Wild card", "Special rank"]);
        let piles = [Pile::Hand, Pile::Knee, Pile::Foot].map(pile_label);
        assert_eq!(piles, ["Hand", "Knee", "Foot"]);
    }
}

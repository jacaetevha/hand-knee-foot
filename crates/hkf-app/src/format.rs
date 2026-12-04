//! Number formatting for scores.

use hkf_core::Points;

/// `4860` → `"4,860"`, `-305` → `"-305"`.
pub fn points(value: Points) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    if value < 0 {
        format!("-{grouped}")
    } else {
        grouped
    }
}

/// Like [`points`], with a `+` on positive values: `"+1,240"`, `"-305"`, `"0"`.
pub fn signed(value: Points) -> String {
    if value > 0 {
        format!("+{}", points(value))
    } else {
        points(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_thousands() {
        assert_eq!(points(0), "0");
        assert_eq!(points(999), "999");
        assert_eq!(points(4860), "4,860");
        assert_eq!(points(1_234_567), "1,234,567");
        assert_eq!(points(-305), "-305");
        assert_eq!(points(-10_365), "-10,365");
        assert_eq!(points(i64::MIN), "-9,223,372,036,854,775,808");
    }

    #[test]
    fn signs() {
        assert_eq!(signed(1240), "+1,240");
        assert_eq!(signed(-305), "-305");
        assert_eq!(signed(0), "0");
    }
}

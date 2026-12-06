//! Number formatting for scores.

use meldfelt_core::Points;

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

/// One decimal place, with thousands separators: `3120.46` → `"3,120.5"`,
/// `-0.46` → `"-0.5"`. For averages.
pub fn one_decimal(value: f64) -> String {
    let tenths = (value * 10.0).round();
    let sign = if tenths < 0.0 { "-" } else { "" };
    // `as` saturates at the i64 limits; averages never get near them.
    let tenths = tenths.abs() as i64;
    format!("{sign}{}.{}", points(tenths / 10), tenths % 10)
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

    #[test]
    fn one_decimal_rounds_and_groups() {
        assert_eq!(one_decimal(0.0), "0.0");
        assert_eq!(one_decimal(780.0), "780.0");
        assert_eq!(one_decimal(3120.46), "3,120.5");
        assert_eq!(one_decimal(-0.46), "-0.5");
        assert_eq!(one_decimal(-0.01), "0.0");
    }
}

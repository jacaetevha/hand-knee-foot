//! Small input widgets.

use dioxus::prelude::*;

/// − value + with bounds. Steppers are easier than typing at a card table.
#[component]
pub fn Stepper(
    value: u32,
    #[props(default = 0)] min: u32,
    #[props(default = u32::MAX)] max: u32,
    label: String,
    on_change: EventHandler<u32>,
) -> Element {
    rsx! {
        span { class: "stepper", role: "group", "aria-label": "{label}",
            button {
                "aria-label": "Fewer {label}",
                disabled: value <= min,
                onclick: move |_| on_change.call(value.saturating_sub(1).max(min)),
                "−"
            }
            span { class: "value num", "{value}" }
            button {
                "aria-label": "More {label}",
                disabled: value >= max,
                onclick: move |_| on_change.call(value.saturating_add(1).min(max)),
                "+"
            }
        }
    }
}

/// A whole number ≥ 0. Blank or junk reads as 0.
pub fn parse_points(text: &str) -> u32 {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits
        .parse()
        .unwrap_or(if digits.is_empty() { 0 } else { u32::MAX })
}

#[component]
pub fn PointsInput(value: u32, label: String, on_change: EventHandler<u32>) -> Element {
    rsx! {
        input {
            r#type: "number",
            min: "0",
            step: "5",
            inputmode: "numeric",
            "aria-label": "{label}",
            value: "{value}",
            oninput: move |e| on_change.call(parse_points(&e.value())),
        }
    }
}

/// A whole number that may be negative (bonuses, red 3s caught). Blank or
/// junk reads as 0; anything after a decimal point is dropped; out-of-range
/// values stop at the `i32` limits. "−" (U+2212, from autocorrect or a
/// paste) counts as a minus sign.
pub fn parse_signed(text: &str) -> i32 {
    let whole = text.split('.').next().unwrap_or_default();
    let digits: String = whole.chars().filter(char::is_ascii_digit).collect();
    let magnitude = digits
        .parse::<i64>()
        .unwrap_or(if digits.is_empty() { 0 } else { i64::MAX });
    let value = if text.trim_start().starts_with(['-', '\u{2212}']) {
        -magnitude
    } else {
        magnitude
    };
    value.clamp(i32::MIN.into(), i32::MAX.into()) as i32
}

/// A text box for a signed number. It keeps what was typed while it still
/// means the same number, so "-" on the way to "-100" isn't replaced by "0".
#[component]
pub fn SignedInput(value: i32, label: String, on_change: EventHandler<i32>) -> Element {
    let mut text = use_signal(|| value.to_string());
    let shown = if parse_signed(&text.read()) == value {
        text()
    } else {
        value.to_string()
    };
    rsx! {
        input {
            class: "number",
            r#type: "text",
            inputmode: "numeric",
            "aria-label": "{label}",
            value: "{shown}",
            oninput: move |e| {
                let typed = e.value();
                on_change.call(parse_signed(&typed));
                text.set(typed);
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_points_forgivingly() {
        assert_eq!(parse_points(""), 0);
        assert_eq!(parse_points("85"), 85);
        assert_eq!(parse_points("-85"), 85);
        assert_eq!(parse_points("1,240"), 1240);
        assert_eq!(parse_points("99999999999"), u32::MAX);
    }

    #[test]
    fn parses_signed_numbers_forgivingly() {
        assert_eq!(parse_signed(""), 0);
        assert_eq!(parse_signed("-"), 0);
        assert_eq!(parse_signed(" -100"), -100);
        assert_eq!(parse_signed("1,500"), 1500);
        assert_eq!(parse_signed("1.5"), 1);
        assert_eq!(parse_signed("\u{2212}100"), -100);
        assert_eq!(parse_signed("-99999999999"), i32::MIN);
        assert_eq!(parse_signed("99999999999999999999999"), i32::MAX);
    }

    #[test]
    fn stepper_disables_at_its_bounds() {
        fn root() -> Element {
            rsx! { Stepper { value: 0, max: 1, label: "jokers", on_change: |_| {} } }
        }
        let html = crate::testing::render(root);
        assert!(
            html.contains(r#"aria-label="Fewer jokers" disabled"#),
            "{html}"
        );
        assert!(
            !html.contains(r#"aria-label="More jokers" disabled"#),
            "{html}"
        );
    }
}

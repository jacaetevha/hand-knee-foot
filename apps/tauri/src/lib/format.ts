// Number formatting for scores, the same as `hkf_app::format`. Grouping is
// done by hand so the output never depends on the locale.

/** `4860` → `"4,860"`, `-305` → `"-305"`. */
export function points(value: number): string {
  const digits = String(Math.abs(Math.trunc(value)));
  let grouped = "";
  for (let i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 === 0) grouped += ",";
    grouped += digits[i];
  }
  return value < 0 ? `-${grouped}` : grouped;
}

/** Like `points`, with a `+` on positive values: `"+1,240"`, `"-305"`, `"0"`. */
export function signed(value: number): string {
  return value > 0 ? `+${points(value)}` : points(value);
}

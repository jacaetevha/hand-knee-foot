// Parsing for the number inputs.

export const U32_MAX = 4294967295;

/** A whole number ≥ 0. Blank or junk reads as 0; too big stops at the u32 limit. */
export function parsePoints(text: string): number {
  const digits = text.replace(/[^0-9]/g, "");
  if (digits === "") return 0;
  const n = Number(digits);
  return n > U32_MAX ? U32_MAX : n;
}

const I32_MIN = -2147483648;
const I32_MAX = 2147483647;

/** A whole number that may be negative (Dioxus `parse_signed`): the part before
 *  the first `.`, ASCII digits only, negative if it starts (after leading space)
 *  with `-` or `−`. Blank or junk reads as 0; too big stops at the i32 limits. */
export function parseSigned(text: string): number {
  const whole = text.split(".")[0];
  const digits = whole.replace(/[^0-9]/g, "");
  if (digits === "") return 0;
  const magnitude = Number(digits);
  const negative = /^[-\u2212]/.test(text.trimStart());
  const value = negative ? -magnitude : magnitude;
  return Math.min(I32_MAX, Math.max(I32_MIN, value)) || 0;
}

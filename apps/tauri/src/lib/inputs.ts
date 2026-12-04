// Parsing for the number inputs.

const U32_MAX = 4294967295;

/** A whole number ≥ 0. Blank or junk reads as 0; too big stops at the u32 limit. */
export function parsePoints(text: string): number {
  const digits = text.replace(/[^0-9]/g, "");
  if (digits === "") return 0;
  const n = Number(digits);
  return n > U32_MAX ? U32_MAX : n;
}

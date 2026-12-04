// The card-counter helper (spec §4.5): one row per card category. Red 3s are
// not here: they have their own fields on a round entry. The total always
// comes from the core (`api.countPoints`).

import type { CardCounts } from "./bindings/CardCounts";
import type { CardValues } from "./bindings/CardValues";

export type CardCategory = {
  key: keyof CardCounts;
  label: string;
  value(values: CardValues): number;
};

export const CATEGORIES: CardCategory[] = [
  { key: "jokers", label: "Joker", value: (v) => v.joker },
  { key: "twos", label: "2", value: (v) => v.two },
  { key: "aces", label: "A", value: (v) => v.ace },
  { key: "eight_to_king", label: "8–K", value: (v) => v.eight_to_king },
  { key: "four_to_seven", label: "4–7", value: (v) => v.four_to_seven },
  { key: "black_threes", label: "Black 3", value: (v) => v.black_three },
];

export function emptyCounts(): CardCounts {
  return { jokers: 0, twos: 0, aces: 0, eight_to_king: 0, four_to_seven: 0, black_threes: 0 };
}

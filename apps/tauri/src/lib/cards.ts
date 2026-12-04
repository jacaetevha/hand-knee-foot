// Card ranks and piles as the screens label them.

import type { Pile } from "./bindings/Pile";
import type { Rank } from "./bindings/Rank";
import labels from "./labels.json";

/** The ranks that can form a book, 4 to A (`Rank::ALL`). */
export const RANKS: Rank[] = ["four", "five", "six", "seven", "eight", "nine", "ten", "jack", "queen", "king", "ace"];

const RANK_LABELS: Record<Rank, string> = {
  four: "4",
  five: "5",
  six: "6",
  seven: "7",
  eight: "8",
  nine: "9",
  ten: "10",
  jack: "J",
  queen: "Q",
  king: "K",
  ace: "A",
};

export function rankLabel(rank: Rank): string {
  return RANK_LABELS[rank];
}

/** `hkf_app::rules_form::pile_label`, through the generated `labels.json`. */
export function pileLabel(pile: Pile): string {
  return labels.piles[pile];
}

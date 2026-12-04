import { expect, test } from "vitest";
import { HF } from "../test/fixtures";
import { CATEGORIES, emptyCounts } from "./counter";

test("categories cover every count except red 3s", () => {
  expect(CATEGORIES.map((c) => c.label)).toEqual(["Joker", "2", "A", "8–K", "4–7", "Black 3"]);
  expect(CATEGORIES.map((c) => c.key)).toEqual([
    "jokers",
    "twos",
    "aces",
    "eight_to_king",
    "four_to_seven",
    "black_threes",
  ]);
  // Each category reads and writes its own count.
  const counts = emptyCounts();
  CATEGORIES.forEach((c, i) => {
    counts[c.key] = i + 1;
  });
  expect(CATEGORIES.map((c) => counts[c.key])).toEqual([1, 2, 3, 4, 5, 6]);
  expect(Object.keys(counts).sort()).toEqual(CATEGORIES.map((c) => c.key).sort());
});

test("category values come from the rules", () => {
  expect(CATEGORIES.map((c) => c.value(HF.card_values))).toEqual([50, 20, 20, 10, 5, 5]);
});

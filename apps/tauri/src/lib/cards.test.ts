import { expect, test } from "vitest";
import { RANKS, pileLabel, rankLabel } from "./cards";

test("ranks run 4 to A with their labels", () => {
  expect(RANKS).toEqual(["four", "five", "six", "seven", "eight", "nine", "ten", "jack", "queen", "king", "ace"]);
  expect(RANKS.map(rankLabel)).toEqual(["4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"]);
  expect(pileLabel("knee")).toBe("Knee");
  expect(pileLabel("hand")).toBe("Hand");
  expect(pileLabel("foot")).toBe("Foot");
});

import { expect, test } from "vitest";
import { HF, HKF } from "../test/fixtures";
import type { RuleSet } from "./bindings/RuleSet";
import {
  KINDS,
  PILES,
  addBookType,
  addRequiredBook,
  addRound,
  addSpecialRank,
  kindLabel,
  pileLabel,
  problemsFor,
  removeBookType,
  setPile,
} from "./rulesForm";

const copy = (rules: RuleSet): RuleSet => structuredClone(rules);

test("added rounds keep optional rounds last", () => {
  const rules = copy(HKF);
  addRound(rules);
  expect(rules.rounds.at(-1)).toEqual({ meld_minimum: 210, optional: true });
  rules.rounds = [];
  addRound(rules);
  expect(rules.rounds[0].meld_minimum).toBe(50);
  // Stays a valid u32, so the core can still check the rules.
  rules.rounds[0].meld_minimum = 4294967295;
  addRound(rules);
  expect(rules.rounds[1].meld_minimum).toBe(4294967295);
});

test("piles keep their order", () => {
  const rules = copy(HF);
  setPile(rules, "knee", true);
  expect(rules.piles).toEqual(["hand", "knee", "foot"]);
  setPile(rules, "hand", false);
  expect(rules.piles).toEqual(["knee", "foot"]);
});

test("a new book type is special and needs a rank", () => {
  const rules = copy(HF);
  expect(addSpecialRank(rules)).toBe(false);
  addBookType(rules);
  const added = rules.book_types.at(-1)!;
  expect(added).toEqual({
    id: added.id,
    label: "New book",
    color: "gold",
    points: 1000,
    kind: "special",
    allow_wilds: false,
  });
  expect(added.id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  expect(addSpecialRank(rules)).toBe(true);
  expect(rules.special_ranks[0]).toEqual({ rank: "four", book_type: added.id });
});

test("removing a book type removes what used it", () => {
  const rules = copy(HKF);
  removeBookType(
    rules,
    rules.book_types.findIndex((b) => b.id === "fives"),
  );
  expect(rules.book_types.some((b) => b.id === "fives")).toBe(false);
  expect(rules.special_ranks.every((s) => s.rank !== "five")).toBe(true);
  expect(rules.required_books.every((r) => r.book_type !== "fives")).toBe(true);
});

test("required books are added once per type", () => {
  const rules = copy(HF);
  expect(addRequiredBook(rules)).toBe(true);
  expect(addRequiredBook(rules)).toBe(true);
  expect(addRequiredBook(rules)).toBe(false);
});

test("problems go to their field", () => {
  const problems = [
    { field: "name" as const, message: "a" },
    { field: "rounds" as const, message: "b" },
  ];
  expect(problemsFor(problems, "name")).toEqual(["a"]);
  expect(problemsFor(problems, "piles")).toEqual([]);
});

test("kinds and piles are labelled from the generated labels", () => {
  expect(KINDS.map(kindLabel)).toEqual(["Clean", "Dirty", "Wild card", "Special rank"]);
  expect(PILES.map(pileLabel)).toEqual(["Hand", "Knee", "Foot"]);
});

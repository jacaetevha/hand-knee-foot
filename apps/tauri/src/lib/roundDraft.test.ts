import { expect, test } from "vitest";
import { HF, HKF, TEAM_1, TEAM_2, makeGame } from "../test/fixtures";
import type { RoundEntry } from "./bindings/RoundEntry";
import type { ValidationIssue } from "./bindings/ValidationIssue";
import {
  addBook,
  bookIssue,
  editEntry,
  emptyEntry,
  fromEntries,
  issuesFor,
  newDraft,
  removeBook,
  roundChange,
  setWentDownFirst,
  setWentOut,
} from "./roundDraft";

const teams = [TEAM_1, TEAM_2];

test("new and fromEntries follow team order", () => {
  expect(newDraft(teams).length).toBe(2);
  const existing: RoundEntry[] = [{ ...emptyEntry(TEAM_2), other_table_points: 5 }];
  const draft = fromEntries(teams, existing);
  expect(draft[0]).toEqual(emptyEntry(TEAM_1));
  expect(draft[1].other_table_points).toBe(5);
  expect(draft.map((e) => e.team)).toEqual(teams);
});

test("books are added and removed", () => {
  let draft = newDraft(teams);
  draft = addBook(HKF, draft, TEAM_1, { kind: "rank", rank: "king" });
  draft = addBook(HKF, draft, TEAM_1, { kind: "wild" });
  expect(draft[0].books[0]).toEqual({ face: { kind: "rank", rank: "king" }, twos: 0, jokers: 0 });
  expect(draft[0].books[1]).toEqual({ face: { kind: "wild" }, twos: 7, jokers: 0 });
  const before = draft;
  draft = removeBook(draft, TEAM_1, 0);
  draft = removeBook(draft, TEAM_1, 9); // ignored
  expect(draft[0].books).toEqual([{ face: { kind: "wild" }, twos: 7, jokers: 0 }]);
  expect(before[0].books.length).toBe(2); // a new array each time
  draft = editEntry(draft, TEAM_2, (e) => ({ ...e, held_points: 30 }));
  expect(draft[1].held_points).toBe(30);
  expect(editEntry(draft, "nobody", (e) => ({ ...e, held_points: 1 }))).toEqual(draft);
});

test("going out and down first are exclusive", () => {
  let draft = newDraft(teams);
  draft = setWentOut(draft, TEAM_1, true);
  draft = setWentOut(draft, TEAM_2, true);
  expect(!draft[0].went_out && draft[1].went_out).toBe(true);
  draft = setWentOut(draft, TEAM_2, false);
  expect(draft[1].went_out).toBe(false);
  draft = setWentDownFirst(draft, TEAM_1, true);
  draft = setWentDownFirst(draft, TEAM_2, true);
  expect(!draft[0].went_down_first && draft[1].went_down_first).toBe(true);
});

test("issues are split by team and book", () => {
  const issues: ValidationIssue[] = [
    { team: TEAM_2, field: { kind: "book", index: 0 }, message: "bad book" },
    { team: TEAM_2, field: { kind: "went_out" }, message: "can't go out" },
    { team: null, field: { kind: "entries" }, message: "general" },
  ];
  expect(issuesFor(issues, TEAM_1)).toEqual([]);
  expect(issuesFor(issues, TEAM_2).length).toBe(2);
  expect(bookIssue(issuesFor(issues, TEAM_2), 0)).toBe("bad book");
  expect(bookIssue(issuesFor(issues, TEAM_2), 1)).toBeNull();
});

test("roundChange records the next round and edits earlier ones", () => {
  const entries = newDraft(teams);
  const game = makeGame(HF, { rounds: [{ entries }] });
  expect(roundChange(game, 1, entries)).toEqual({ kind: "record_round", entries });
  expect(roundChange(game, 0, entries)).toEqual({ kind: "edit_round", index: 0, entries });
  expect(roundChange(game, 3, entries)).toEqual({ kind: "edit_round", index: 3, entries });
});

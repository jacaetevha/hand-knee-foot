// The Score Round form's state: one editable `RoundEntry` per team, in team
// order, the twin of Dioxus `model/round_draft.rs`. Every function returns
// a new array. Scoring and validation always come from the core
// (`api.previewRound`).

import type { BookEntry } from "./bindings/BookEntry";
import type { BookFace } from "./bindings/BookFace";
import type { Game } from "./bindings/Game";
import type { GameChange } from "./bindings/GameChange";
import type { RoundEntry } from "./bindings/RoundEntry";
import type { RuleSet } from "./bindings/RuleSet";
import type { TeamId } from "./bindings/TeamId";
import type { ValidationIssue } from "./bindings/ValidationIssue";

/** `RoundEntry::empty`. */
export function emptyEntry(team: TeamId): RoundEntry {
  return {
    team,
    books: [],
    red_threes_laid: 0,
    red_threes_caught: 0,
    other_table_points: 0,
    held_points: 0,
    went_down_first: false,
    went_out: false,
  };
}

/** A blank entry for every team. */
export function newDraft(teams: TeamId[]): RoundEntry[] {
  return teams.map(emptyEntry);
}

/**
 * Start from a recorded round (for editing), in team order; teams without
 * an entry get a blank one.
 */
export function fromEntries(teams: TeamId[], existing: RoundEntry[]): RoundEntry[] {
  return teams.map((t) => {
    const found = existing.find((e) => e.team === t);
    // A plain copy: `existing` may be a `$state` proxy, which structuredClone refuses.
    return found ? (JSON.parse(JSON.stringify(found)) as RoundEntry) : emptyEntry(t);
  });
}

/** Edit one team's entry. Does nothing for an unknown team. */
export function editEntry(entries: RoundEntry[], team: TeamId, change: (e: RoundEntry) => RoundEntry): RoundEntry[] {
  return entries.map((e) => (e.team === team ? change(e) : e));
}

/** Add a book. A wild book starts as all 2s, a rank book as clean. */
export function addBook(rules: RuleSet, entries: RoundEntry[], team: TeamId, face: BookFace): RoundEntry[] {
  const book: BookEntry =
    face.kind === "wild"
      ? { face: { kind: "wild" }, twos: rules.book_size, jokers: 0 }
      : { face: { kind: "rank", rank: face.rank }, twos: 0, jokers: 0 };
  return editEntry(entries, team, (e) => ({ ...e, books: [...e.books, book] }));
}

export function removeBook(entries: RoundEntry[], team: TeamId, index: number): RoundEntry[] {
  return editEntry(entries, team, (e) =>
    index >= 0 && index < e.books.length ? { ...e, books: e.books.filter((_, i) => i !== index) } : e,
  );
}

/** Only one team can go out: turning it on for one turns it off for the rest. */
export function setWentOut(entries: RoundEntry[], team: TeamId, on: boolean): RoundEntry[] {
  return entries.map((e) => ({ ...e, went_out: e.team === team ? on : e.went_out && !on }));
}

/** Only one team can go down first. */
export function setWentDownFirst(entries: RoundEntry[], team: TeamId, on: boolean): RoundEntry[] {
  return entries.map((e) => ({ ...e, went_down_first: e.team === team ? on : e.went_down_first && !on }));
}

/** The issues for one team, e.g. to show under its column. */
export function issuesFor(issues: ValidationIssue[], team: TeamId): ValidationIssue[] {
  return issues.filter((i) => i.team === team);
}

/** The message for one book, if it has a problem. */
export function bookIssue(issues: ValidationIssue[], index: number): string | null {
  return issues.find((i) => i.field.kind === "book" && i.field.index === index)?.message ?? null;
}

/**
 * The change that saves `entries` as round `index`: the next round is
 * recorded, any other is an edit (the core refuses a round not yet played).
 */
export function roundChange(game: Game, index: number, entries: RoundEntry[]): GameChange {
  return index === game.rounds.length ? { kind: "record_round", entries } : { kind: "edit_round", index, entries };
}

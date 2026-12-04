// The rule editor's form mechanics (Dioxus `model/rules_form.rs`, spec §13).
// Validation is the backend's (`check_rules`); the kind and pile labels are
// `hkf_app::rules_form`'s, through the generated `labels.json`. The edits
// below change the draft in place (a `$state` proxy in the editor), so they
// run on every click without a round trip.

import type { BookKind } from "./bindings/BookKind";
import type { Pile } from "./bindings/Pile";
import type { RuleSet } from "./bindings/RuleSet";
import type { RulesField } from "./bindings/RulesField";
import type { RulesProblem } from "./bindings/RulesProblem";
import { RANKS, pileLabel } from "./cards";
import { U32_MAX } from "./inputs";
import labels from "./labels.json";

export { pileLabel };

export const PILES: Pile[] = ["hand", "knee", "foot"];
export const KINDS: BookKind[] = ["clean", "dirty", "wild", "special"];

/** `hkf_app::rules_form::kind_label`. */
export function kindLabel(kind: BookKind): string {
  return labels.kinds[kind];
}

/** The messages that belong next to `field`. */
export function problemsFor(problems: RulesProblem[], field: RulesField): string[] {
  return problems.filter((p) => p.field === field).map((p) => p.message);
}

/** A new last round: 30 more than the last meld minimum, and optional if the
 *  last one is (so optional rounds stay at the end). */
export function addRound(rules: RuleSet): void {
  const last = rules.rounds.at(-1);
  rules.rounds.push(
    last === undefined
      ? { meld_minimum: 50, optional: false }
      : { meld_minimum: Math.min(U32_MAX, last.meld_minimum + 30), optional: last.optional },
  );
}

/** Piles stay in Hand, Knee, Foot order whatever order they're ticked in. */
export function setPile(rules: RuleSet, pile: Pile, on: boolean): void {
  rules.piles = PILES.filter((p) => (p === pile ? on : rules.piles.includes(p)));
}

/** A new special-rank book type with a fresh id (ids are never shown). */
export function addBookType(rules: RuleSet): void {
  rules.book_types.push({
    id: crypto.randomUUID(),
    label: "New book",
    color: "gold",
    points: 1000,
    kind: "special",
    allow_wilds: false,
  });
}

/** Removes the type and every rank mapping and requirement that used it. */
export function removeBookType(rules: RuleSet, index: number): void {
  if (index < 0 || index >= rules.book_types.length) return;
  const [removed] = rules.book_types.splice(index, 1);
  rules.special_ranks = rules.special_ranks.filter((s) => s.book_type !== removed.id);
  rules.required_books = rules.required_books.filter((r) => r.book_type !== removed.id);
}

/** Maps the first unmapped rank to the first special type. `false` if there
 *  is no special type or no rank left. */
export function addSpecialRank(rules: RuleSet): boolean {
  const special = rules.book_types.find((b) => b.kind === "special");
  if (special === undefined) return false;
  const rank = RANKS.find((r) => !rules.special_ranks.some((s) => s.rank === r));
  if (rank === undefined) return false;
  rules.special_ranks.push({ rank, book_type: special.id });
  return true;
}

/** Requires one of the first book type that isn't required yet. `false` if
 *  every type is already required. */
export function addRequiredBook(rules: RuleSet): boolean {
  const type = rules.book_types.find((b) => !rules.required_books.some((r) => r.book_type === b.id));
  if (type === undefined) return false;
  rules.required_books.push({ book_type: type.id, count: 1 });
  return true;
}

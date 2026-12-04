import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import type { BookLine } from "../lib/bindings/BookLine";
import type { BookPreview } from "../lib/bindings/BookPreview";
import type { Game } from "../lib/bindings/Game";
import type { GameChange } from "../lib/bindings/GameChange";
import type { RoundEntry } from "../lib/bindings/RoundEntry";
import type { RoundPreview } from "../lib/bindings/RoundPreview";
import type { RuleSet } from "../lib/bindings/RuleSet";
import type { ValidationIssue } from "../lib/bindings/ValidationIssue";
import { toasts } from "../lib/toasts.svelte";
import { GAME_ID, HF, HKF, TEAM_1, commandError, makeGame, makeView, mockBackend } from "../test/fixtures";
import ScoreRound from "./ScoreRound.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
  location.hash = "";
});

const TOO_MANY = "a book may contain at most 3 wild cards";

/**
 * A stand-in for the core: every book is valid (clean when it has no wild
 * cards, dirty otherwise) unless it has more than 3 wild cards. Totals are
 * not real scores; nothing asserts on them.
 */
function fakePreview({ entries }: { rules: RuleSet; teams: string[]; entries: RoundEntry[] }): RoundPreview {
  const issues: ValidationIssue[] = [];
  const teams = entries.map((entry) => {
    const lines: BookLine[] = [];
    const books: BookPreview[] = [];
    entry.books.forEach((book, index) => {
      const wilds = book.twos + book.jokers;
      if (wilds > 3) {
        lines.push({ status: "invalid", error: { code: "too_many_wilds", max: 3 } });
        books.push({ kind: null, fix: "wilds", error: TOO_MANY });
        issues.push({ team: entry.team, field: { kind: "book", index }, message: TOO_MANY });
      } else {
        const clean = wilds === 0;
        lines.push({
          status: "valid",
          book_type: clean ? "clean" : "dirty",
          label: clean ? "Clean book" : "Dirty book",
          bonus: clean ? 500 : 300,
          card_points: 70,
          total: clean ? 570 : 370,
        });
        books.push({ kind: clean ? "clean" : "dirty", fix: null, error: null });
      }
    });
    const booksTotal = lines.reduce((sum, l) => sum + (l.status === "valid" ? l.total : 0), 0);
    return {
      score: {
        books: lines,
        books_total: booksTotal,
        other_table_points: 0,
        red_threes: 0,
        went_down_first_bonus: 0,
        going_out_bonus: 0,
        held_penalty: 0,
        total: booksTotal,
      },
      books,
    };
  });
  return { teams, issues };
}

function backend(game: Game, handlers: Record<string, (args: any) => unknown> = {}) {
  mockBackend({
    load_game: () => ({ value: game, revision: "r1" }),
    game_view: (args: { game: Game }) => makeView(args.game),
    preview_round: fakePreview,
    ...handlers,
  });
}

const saveButton = () => screen.getByRole("button", { name: "Save round" }) as HTMLButtonElement;

test("a column per team and Save starts enabled", async () => {
  backend(makeGame(HKF));
  const { container } = render(ScoreRound, { props: { id: GAME_ID, index: 0 } });
  expect(await screen.findByRole("heading", { level: 1, name: "Score round 1" })).toBeTruthy();
  expect(container.querySelectorAll("section.team-column").length).toBe(2);
  expect(container.querySelector("section.team-column h3")?.textContent).toContain("Ann & Bo");
  expect(screen.getAllByRole("button", { name: "Wild" })[0].classList.contains("wild")).toBe(true);
  expect(screen.getAllByText("Went down first (+100)").length).toBe(2);
  expect(container.querySelector(".meta-strip")?.textContent).toContain("Meld minimum");
  await waitFor(() => expect(saveButton().disabled).toBe(false));
});

test("a round that isn't next can't be scored", async () => {
  // No `preview_round`: this page must not ask for one.
  const game = makeGame(HF);
  mockBackend({ load_game: () => ({ value: game, revision: "r1" }), game_view: () => makeView(game) });
  render(ScoreRound, { props: { id: GAME_ID, index: 3 } });
  expect(await screen.findByRole("heading", { name: "Round 4 can't be scored" })).toBeTruthy();
  expect(screen.getByText("It isn't the next round of this game.")).toBeTruthy();
  expect(screen.getByRole("link", { name: "Back to the scoreboard" }).getAttribute("href")).toBe(`#/game/${GAME_ID}`);
  // Give a stray preview the chance to fail the run.
  await new Promise((r) => setTimeout(r, 20));
});

test("an invalid book outlines the control to fix", async () => {
  backend(makeGame(HF));
  const { container } = render(ScoreRound, { props: { id: GAME_ID, index: 0 } });
  await waitFor(() => expect(saveButton().disabled).toBe(false));
  const column = () => container.querySelector("section.team-column")!;
  await fireEvent.click(screen.getAllByTitle("Add a book of K")[0]);
  await waitFor(() => expect(column().querySelector(".book")?.classList.contains("clean")).toBe(true));
  for (let i = 0; i < 3; i++) await fireEvent.click(screen.getByRole("button", { name: "More 2s in this book" }));
  await fireEvent.click(screen.getByRole("button", { name: "More jokers in this book" }));

  await waitFor(() => expect(column().querySelector(".book")?.classList.contains("invalid")).toBe(true));
  const book = column().querySelector(".book")!;
  expect(book.querySelector(".kind")?.textContent).toBe("Not a valid book");
  expect(book.querySelector(":scope > .stack:last-child .value")?.textContent).toBe("—");
  expect(book.querySelector(".wilds")?.classList.contains("needs-fix")).toBe(true);
  expect(book.querySelector(".face")?.classList.contains("needs-fix")).toBe(false);
  expect(book.querySelector(".face")?.textContent).toBe("K");
  expect(book.querySelector('[role="alert"]')?.textContent).toBe(TOO_MANY);
  expect(saveButton().disabled).toBe(true);
});

test("saving a new round records it and opens the summary", async () => {
  const game = makeGame(HF);
  const changeGame = vi.fn((args: { game: Game; change: GameChange }) => {
    const change = args.change;
    const entries = change.kind === "record_round" ? change.entries : [];
    return { value: { ...game, rounds: [{ entries }] }, revision: "r2" };
  });
  backend(game, { change_game: changeGame });
  render(ScoreRound, { props: { id: GAME_ID, index: 0 } });
  await waitFor(() => expect(saveButton().disabled).toBe(false));
  await fireEvent.click(saveButton());
  await waitFor(() => expect(location.hash).toBe(`#/game/${GAME_ID}/summary/0`));
  expect(changeGame).toHaveBeenCalledTimes(1);
  const change = changeGame.mock.calls[0][0].change;
  expect(change.kind).toBe("record_round");
  expect(change.kind === "record_round" && change.entries.map((e) => e.team)).toEqual(game.teams.map((t) => t.id));
});

test("a conflict offers the dialog and Overwrite saves ours", async () => {
  const game = makeGame(HF);
  const overwriteGame = vi.fn((args: { game: Game }) => ({ value: args.game, revision: "r3" }));
  backend(game, {
    change_game: (args: { game: Game; change: GameChange }) => {
      const change = args.change;
      const entries = change.kind === "record_round" ? change.entries : [];
      throw commandError("conflict", "The game was changed somewhere else.", {
        pending: { ...game, rounds: [{ entries }] },
      });
    },
    overwrite_game: overwriteGame,
  });
  render(ScoreRound, { props: { id: GAME_ID, index: 0 } });
  await waitFor(() => expect(saveButton().disabled).toBe(false));
  await fireEvent.click(saveButton());
  expect(await screen.findByText("Changed somewhere else")).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Overwrite with mine" }));
  await waitFor(() => expect(location.hash).toBe(`#/game/${GAME_ID}/summary/0`));
  expect(overwriteGame).toHaveBeenCalledTimes(1);
  expect(overwriteGame.mock.calls[0][0].game.rounds.length).toBe(1);
  expect(overwriteGame.mock.calls[0][0].game.rounds[0].entries[0].team).toBe(TEAM_1);
});

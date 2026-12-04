import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import type { Game } from "../lib/bindings/Game";
import type { GameChange } from "../lib/bindings/GameChange";
import { newDraft } from "../lib/roundDraft";
import { toasts } from "../lib/toasts.svelte";
import { GAME_ID, HF, HKF, TEAM_1, TEAM_2, makeGame, makeView, mockBackend } from "../test/fixtures";
import RoundSummary from "./RoundSummary.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
  location.hash = "";
});

const fourRounds = () => Array.from({ length: 4 }, () => ({ entries: newDraft([TEAM_1, TEAM_2]) }));

test("crowns the winner after the last round", async () => {
  const game = makeGame(HF, { rounds: fourRounds(), finished: true });
  const view = makeView(game, {
    phase: { kind: "finished" },
    finished: true,
    progress: "Finished after 4 rounds",
    standings: [
      { team: TEAM_1, total: 2400, rank: 1 },
      { team: TEAM_2, total: 0, rank: 2 },
    ],
    rounds: [
      [600, 0],
      [600, 0],
      [600, 0],
      [-10, 600],
    ],
    totals: [2400, 0],
    winners: [TEAM_1],
  });
  mockBackend({ load_game: () => ({ value: game, revision: "r1" }), game_view: () => view });
  const { container } = render(RoundSummary, { props: { id: GAME_ID, index: 3 } });
  expect(await screen.findByText("Winner: Ann & Bo")).toBeTruthy();
  expect(container.querySelector("section.winner pre.ascii")?.textContent).toContain("'._==_==_=_.'");
  expect(screen.getByText("Hand & Foot · 4 rounds")).toBeTruthy();
  expect(screen.getByRole("heading", { level: 2, name: "Round 4" })).toBeTruthy();
  // Highest first.
  const scores = [...container.querySelectorAll(".grid .card")].map((c) => [
    c.querySelector(".muted")?.textContent,
    c.querySelector(".round-total")?.textContent,
    c.querySelector(".round-total")?.classList.contains("neg"),
  ]);
  expect(scores).toEqual([
    ["Cy & Di", "+600", false],
    ["Ann & Bo", "-10", true],
  ]);
  expect(container.querySelector(".standing.leader .rank")?.textContent).toBe("🏆");
  expect(screen.getByRole("link", { name: "New game" }).getAttribute("href")).toBe("#/new");
  expect(screen.getByRole("link", { name: "Scoreboard" }).getAttribute("href")).toBe(`#/game/${GAME_ID}`);
  expect(screen.getByRole("link", { name: "Home" }).getAttribute("href")).toBe("#/");
});

test("offers the optional round", async () => {
  const game = makeGame(HKF, { rounds: fourRounds() });
  const view = makeView(game, { phase: { kind: "optional_round", index: 4 }, rounds: [[0, 0], [0, 0], [0, 0], [0, 0]] });
  const finished: Game = { ...game, finished_at: "2026-12-01T21:00:00Z" };
  const changeGame = vi.fn((_: { game: Game; change: GameChange }) => ({ value: finished, revision: "r2" }));
  mockBackend({
    load_game: () => ({ value: game, revision: "r1" }),
    game_view: (args: { game: Game }) =>
      args.game.finished_at
        ? { ...view, phase: { kind: "finished" }, finished: true, winners: [TEAM_1, TEAM_2] }
        : view,
    change_game: changeGame,
  });
  render(RoundSummary, { props: { id: GAME_ID, index: 3 } });
  expect(await screen.findByText("The required rounds are done. Play the optional round 5?")).toBeTruthy();
  expect(screen.getByRole("link", { name: "Play round 5" }).getAttribute("href")).toBe(`#/game/${GAME_ID}/round/4`);
  await fireEvent.click(screen.getByRole("button", { name: "Finish the game" }));
  await waitFor(() => expect(changeGame).toHaveBeenCalledTimes(1));
  expect(changeGame.mock.calls[0][0].change).toEqual({ kind: "finish" });
  expect(await screen.findByText("It's a tie: Ann & Bo and Cy & Di")).toBeTruthy();
});

import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import type { Game } from "../lib/bindings/Game";
import type { GameChange } from "../lib/bindings/GameChange";
import { newDraft } from "../lib/roundDraft";
import { toasts } from "../lib/toasts.svelte";
import { GAME_ID, HF, TEAM_1, TEAM_2, commandError, makeGame, makeView, mockBackend } from "../test/fixtures";
import Scoreboard from "./Scoreboard.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
  location.hash = "";
});

const game = makeGame(HF, { rounds: [{ entries: newDraft([TEAM_1, TEAM_2]) }] });
const view = makeView(game, {
  phase: { kind: "needs_round", index: 1 },
  progress: "Round 2 of 4",
  meld_minimum: 90,
  standings: [
    { team: TEAM_2, total: 570, rank: 1 },
    { team: TEAM_1, total: 530, rank: 2 },
  ],
  rounds: [[530, 570]],
  totals: [530, 570],
});

test("shows standings and the next round", async () => {
  mockBackend({ load_game: () => ({ value: game, revision: "r1" }), game_view: () => view });
  const { container } = render(Scoreboard, { props: { id: GAME_ID } });
  const next = await screen.findByRole("link", { name: "Score round 2" });
  expect(next.getAttribute("href")).toBe(`#/game/${GAME_ID}/round/1`);
  expect(next.classList.contains("primary")).toBe(true);
  expect(container.querySelector("h1")?.textContent).toBe("Hand & Foot");
  expect(container.querySelector(".meta-strip")?.textContent).toContain("Meld minimum");
  expect(container.querySelector(".meta-strip span strong")?.textContent).toBe("90");
  const leader = container.querySelector(".standing.leader");
  expect(leader?.querySelector(".team-name")?.textContent).toBe("Cy & Di");
  expect(leader?.querySelector(".total")?.textContent).toBe("570");
  expect(container.querySelectorAll(".standing").length).toBe(2);
  expect(container.querySelectorAll(".standing.leader").length).toBe(1);
  expect(screen.getAllByText("530").length).toBeGreaterThan(0);
  expect(screen.getByRole("button", { name: "Finish game" })).toBeTruthy();
  expect(screen.getByRole("link", { name: "Round 1" }).getAttribute("href")).toBe(`#/game/${GAME_ID}/round/0`);
  const cells = [...container.querySelectorAll("table.rounds tbody td")].map((td) => td.textContent);
  expect(cells).toEqual(["Round 1", "+530", "+570"]);
  const totals = [...container.querySelectorAll("table.rounds tfoot td")].map((td) => td.textContent);
  expect(totals).toEqual(["Total", "530", "570"]);
});

test("finishing asks first and ends on the summary", async () => {
  const finished: Game = { ...game, finished_at: "2026-12-01T21:00:00Z" };
  const changeGame = vi.fn((_: { game: Game; revision: string; change: GameChange }) => ({
    value: finished,
    revision: "r2",
  }));
  mockBackend({
    load_game: () => ({ value: game, revision: "r1" }),
    game_view: (args: { game: Game }) =>
      args.game.finished_at ? { ...view, phase: { kind: "finished" }, finished: true, winners: [TEAM_2] } : view,
    change_game: changeGame,
  });
  render(Scoreboard, { props: { id: GAME_ID } });
  await fireEvent.click(await screen.findByRole("button", { name: "Finish game" }));
  expect(screen.getByText("Finish now?")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Keep playing" })).toBeTruthy();
  const yes = screen.getByRole("button", { name: "Yes, finish" });
  expect(yes.classList.contains("danger")).toBe(true);
  await fireEvent.click(yes);
  await waitFor(() => expect(location.hash).toBe(`#/game/${GAME_ID}/summary/0`));
  expect(changeGame).toHaveBeenCalledTimes(1);
  expect(changeGame.mock.calls[0][0].change).toEqual({ kind: "finish" });
  expect(changeGame.mock.calls[0][0].revision).toBe("r1");
});

test("a missing game fails gently", async () => {
  mockBackend({
    load_game: () => {
      throw commandError("not_found", "Game 1111 was not found.");
    },
  });
  render(Scoreboard, { props: { id: GAME_ID } });
  expect(await screen.findByText("Couldn't open this game")).toBeTruthy();
  expect(screen.getByText("Game 1111 was not found.")).toBeTruthy();
});

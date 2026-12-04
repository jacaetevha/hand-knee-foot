import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import { setRoster } from "../lib/app.svelte";
import type { NewTeam } from "../lib/bindings/NewTeam";
import type { RuleSet } from "../lib/bindings/RuleSet";
import { toasts } from "../lib/toasts.svelte";
import { GAME_ID, HF, HKF, makeGame, makeRoster, mockBackend } from "../test/fixtures";
import NewGame from "./NewGame.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
  location.hash = "";
});

const presets = () => ({ presets: [HF, HKF], notices: [] });

test("lists the rule sets, layouts and seats", async () => {
  setRoster(makeRoster([]));
  mockBackend({ list_presets: presets });
  render(NewGame);
  const hf = await screen.findByRole("button", { name: "Hand & Foot" });
  expect(hf.classList.contains("selected")).toBe(true);
  expect(screen.getByRole("button", { name: "Hand, Knee & Foot" }).classList.contains("selected")).toBe(false);
  expect(screen.getByRole("button", { name: "2 teams of 3" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "2 teams of 2" }).classList.contains("selected")).toBe(true);
  expect(screen.getByRole("button", { name: "＋ Add a team" })).toBeTruthy();
  expect(screen.getByRole("textbox", { name: "Team 2 player 2" })).toBeTruthy();
  expect(screen.getByText("Fill every seat.")).toBeTruthy();
  expect(screen.queryByText("Pick a rule set.")).toBeNull();
  expect((screen.getByRole("button", { name: "Start game" }) as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByRole("link", { name: "Cancel" }).getAttribute("href")).toBe("#/");
});

test("starting a game saves it and opens the scoreboard", async () => {
  const roster = makeRoster(["Ann", "Bo", "Cy", "Di"]);
  setRoster(roster);
  const [ann, bo, cy, di] = roster.players;
  const startGame = vi.fn((args: { rules: RuleSet; teams: NewTeam[] }) => ({
    value: makeGame(args.rules),
    revision: "r1",
  }));
  mockBackend({ list_presets: presets, start_game: startGame });
  render(NewGame);
  await screen.findByRole("button", { name: "Hand & Foot" });

  // Each seat offers the free players as chips; the first chip seats Ann,
  // then Bo, and so on down the seats.
  for (const player of [ann, bo, cy, di]) {
    await fireEvent.click(screen.getAllByRole("button", { name: player.name })[0]);
  }
  expect(screen.getByRole("textbox", { name: "Team 1 name" }).getAttribute("placeholder")).toBe("Ann & Bo");
  const start = screen.getByRole("button", { name: "Start game" }) as HTMLButtonElement;
  expect(start.disabled).toBe(false);
  await fireEvent.click(start);

  await waitFor(() => expect(location.hash).toBe(`#/game/${GAME_ID}`));
  expect(startGame).toHaveBeenCalledTimes(1);
  expect(startGame.mock.calls[0][0]).toEqual({
    rules: HF,
    teams: [
      { name: "Ann & Bo", players: [ann.id, bo.id] },
      { name: "Cy & Di", players: [cy.id, di.id] },
    ],
  });
});

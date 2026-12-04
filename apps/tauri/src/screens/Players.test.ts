import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import { app, setRoster } from "../lib/app.svelte";
import type { Roster } from "../lib/bindings/Roster";
import type { RosterChange } from "../lib/bindings/RosterChange";
import type { StatsRow } from "../lib/bindings/StatsRow";
import type { StatsTable } from "../lib/bindings/StatsTable";
import { toasts } from "../lib/toasts.svelte";
import { commandError, fakeId, makeRoster, mockBackend } from "../test/fixtures";
import Players from "./Players.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
});

const noStats = (): StatsTable => ({ rows: [], rules_played: [], notices: [] });

function statsRow(roster: Roster, i: number): StatsRow {
  const p = roster.players[i];
  return {
    player: p.id,
    name: p.name,
    archived: p.archived,
    games: 1,
    wins: 1,
    win_rate: "100%",
    avg_round: "0",
    books_per_game: "0.0",
    went_out: 0,
    went_down_first: 0,
  };
}

test("lists the roster and finished game stats", async () => {
  setRoster(makeRoster([]));
  mockBackend({ stats: noStats });
  const first = render(Players);
  expect(screen.getByRole("heading", { level: 1, name: "Players & Stats" })).toBeTruthy();
  expect(screen.getByText("No players yet. Add them here or while starting a game.")).toBeTruthy();
  expect(screen.getByText("Stats appear once a game is finished.")).toBeTruthy();
  await new Promise((r) => setTimeout(r, 0));
  first.unmount();

  const roster = makeRoster(["Ann", "Bo", "Cy"]);
  roster.players[2].archived = true;
  setRoster(roster);
  mockBackend({
    stats: (): StatsTable => ({
      rows: [0, 1, 2].map((i) => statsRow(roster, i)),
      rules_played: ["Hand & Foot"],
      notices: [],
    }),
  });
  const { container } = render(Players);
  await screen.findByText("Win rate");
  const active = [...container.querySelectorAll("section.card > .stack > .player-row > span")].map((s) => s.textContent);
  expect(active).toEqual(["Ann", "Bo"]);
  expect(screen.getByText("Archived players (1)")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Restore" })).toBeTruthy();
  expect(screen.getByText("Avg round").getAttribute("title")).toBe("Average points per round");
  expect(screen.getAllByRole("cell", { name: "100%" }).length).toBe(3);
  const faint = container.querySelector("table.stats span.faint");
  expect(faint?.textContent).toBe(" (archived)");
  expect(faint?.parentElement?.textContent).toBe("Cy (archived)");
  const select = screen.getByRole("combobox", { name: "Rules" }) as HTMLSelectElement;
  expect([...select.options].map((o) => [o.value, o.textContent])).toEqual([
    ["", "All rules"],
    ["Hand & Foot", "Hand & Foot"],
  ]);
  expect(screen.queryByText("Stats appear once a game is finished.")).toBeNull();
});

test("adds, renames and archives players", async () => {
  const kept = makeRoster(["Ann", "Bo"]);
  setRoster(structuredClone(kept));
  const changes: RosterChange[] = [];
  const changeRoster = vi.fn(({ change }: { change: RosterChange }) => {
    changes.push(change);
    if (change.kind === "add") {
      kept.players.push({ id: fakeId(kept.players.length + 1), name: change.name, archived: false, created_at: "" });
    } else if (change.kind === "rename") {
      kept.players.find((p) => p.id === change.id)!.name = change.name;
    } else {
      kept.players.find((p) => p.id === change.id)!.archived = change.archived;
    }
    return structuredClone(kept);
  });
  const stats = vi.fn(noStats);
  mockBackend({ stats, change_roster: changeRoster });
  render(Players);
  await waitFor(() => expect(stats).toHaveBeenCalledTimes(1));

  const add = screen.getByRole("button", { name: "Add player" }) as HTMLButtonElement;
  expect(add.disabled).toBe(true);
  const box = screen.getByRole("textbox", { name: "New player's name" }) as HTMLInputElement;
  expect(box.getAttribute("placeholder")).toBe("New player's name");
  await fireEvent.input(box, { target: { value: "Jo" } });
  expect(add.disabled).toBe(false);
  await fireEvent.submit(box.form!);
  await screen.findByText("Jo");
  expect(changes[0]).toEqual({ kind: "add", name: "Jo" });
  expect(box.value).toBe("");
  await waitFor(() => expect(stats).toHaveBeenCalledTimes(2));

  await fireEvent.click(screen.getAllByRole("button", { name: "Rename" })[0]);
  const rename = screen.getByRole("textbox", { name: "New name for Ann" }) as HTMLInputElement;
  expect(rename.value).toBe("Ann");
  await fireEvent.input(rename, { target: { value: "Annie" } });
  await fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText("Annie");
  expect(changes[1]).toEqual({ kind: "rename", id: fakeId(1), name: "Annie" });
  expect(screen.queryByRole("textbox", { name: "New name for Ann" })).toBeNull();
  await waitFor(() => expect(stats).toHaveBeenCalledTimes(3));

  // Sorted by name: Annie, Bo, Jo.
  const archive = screen.getAllByRole("button", { name: "Archive" });
  expect(archive[1].getAttribute("title")).toBe("Hide from new games; stats and history keep them");
  await fireEvent.click(archive[1]);
  await screen.findByText("Archived players (1)");
  expect(changes[2]).toEqual({ kind: "set_archived", id: fakeId(2), archived: true });
  await waitFor(() => expect(stats).toHaveBeenCalledTimes(4));
  expect(changeRoster).toHaveBeenCalledTimes(3);
});

test("a refused name is a toast and the roster is refreshed", async () => {
  setRoster(makeRoster(["Ann"]));
  const roster = vi.fn(() => makeRoster(["Ann"]));
  mockBackend({
    stats: noStats,
    change_roster: () => {
      throw commandError("roster", "there is already a player named ann");
    },
    roster,
  });
  render(Players);
  const box = screen.getByRole("textbox", { name: "New player's name" }) as HTMLInputElement;
  await fireEvent.input(box, { target: { value: "ann" } });
  await fireEvent.click(screen.getByRole("button", { name: "Add player" }));
  await waitFor(() =>
    expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["there is already a player named ann", true]]),
  );
  await waitFor(() => expect(roster).toHaveBeenCalledTimes(1));
  expect(box.value).toBe("ann");
  expect(app.roster.players.map((p) => p.name)).toEqual(["Ann"]);
});

test("the rules filter narrows the stats", async () => {
  setRoster(makeRoster(["Ann"]));
  const stats = vi.fn((): StatsTable => ({ rows: [], rules_played: ["Hand & Foot"], notices: [] }));
  mockBackend({ stats });
  render(Players);
  const select = screen.getByRole("combobox", { name: "Rules" }) as HTMLSelectElement;
  await screen.findByRole("option", { name: "Hand & Foot" });
  expect(stats).toHaveBeenLastCalledWith({ filter: null });

  select.value = "Hand & Foot";
  await fireEvent.change(select);
  await waitFor(() => expect(stats).toHaveBeenLastCalledWith({ filter: "Hand & Foot" }));

  select.value = "";
  await fireEvent.change(select);
  await waitFor(() => expect(stats).toHaveBeenLastCalledWith({ filter: null }));
  expect(stats).toHaveBeenCalledTimes(3);
});

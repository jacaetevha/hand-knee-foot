import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { GAME_ID, HF, commandError, makeGame, makeView, mockBackend } from "../test/fixtures";
import type { Game } from "./bindings/Game";
import type { GameChange } from "./bindings/GameChange";
import { GameHandle } from "./game.svelte";
import { newDraft } from "./roundDraft";
import { router } from "./router.svelte";
import { toasts } from "./toasts.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
});

const game = makeGame(HF);
const view = makeView(game);
const change: GameChange = { kind: "record_round", entries: newDraft(game.teams.map((t) => t.id)) };
const saved: Game = { ...game, rounds: [{ entries: change.kind === "record_round" ? change.entries : [] }] };
const savedView = makeView(saved, { progress: "Round 2 of 4" });

async function loaded(handlers: Record<string, (args: any) => unknown>) {
  mockBackend({
    load_game: () => ({ value: game, revision: "r1" }),
    game_view: (args: { game: Game }) => (args.game.rounds.length ? savedView : view),
    ...handlers,
  });
  const handle = new GameHandle(GAME_ID);
  await handle.load();
  return handle;
}

test("load fills game, revision and view", async () => {
  const handle = await loaded({});
  expect(handle.id).toBe(GAME_ID);
  expect(handle.game).toEqual(game);
  expect(handle.revision).toBe("r1");
  expect(handle.view).toEqual(view);
  expect(handle.error).toBeNull();
});

test("a failed load keeps the message", async () => {
  mockBackend({
    load_game: () => {
      throw commandError("not_found", "x.json not found");
    },
  });
  const handle = new GameHandle(GAME_ID);
  await handle.load();
  expect(handle.error).toBe("x.json not found");
  expect(handle.game).toBeNull();
});

test("apply saves and refreshes the view", async () => {
  const changeGame = vi.fn(() => ({ value: saved, revision: "r2" }));
  const handle = await loaded({ change_game: changeGame });
  expect(await handle.apply(change)).toBe(true);
  expect(changeGame).toHaveBeenCalledWith({ game, revision: "r1", change });
  expect(handle.game).toEqual(saved);
  expect(handle.revision).toBe("r2");
  expect(handle.view).toEqual(savedView);
  expect(handle.pending).toBeNull();
});

test("a conflict waits for the dialog: mine overwrites, theirs reloads", async () => {
  const overwrite = vi.fn(() => ({ value: saved, revision: "r3" }));
  const load = vi.fn(() => ({ value: game, revision: "r9" }));
  const handle = await loaded({
    change_game: () => {
      throw commandError("conflict", "changed elsewhere", { pending: saved });
    },
    overwrite_game: overwrite,
  });

  expect(await handle.apply(change)).toBe(false);
  expect(handle.pending).toEqual({ kind: "changed", game: saved });
  expect(await handle.mine()).toBe(true);
  expect(overwrite).toHaveBeenCalledWith({ game: saved });
  expect(handle.pending).toBeNull();
  expect(handle.revision).toBe("r3");
  expect(handle.view).toEqual(savedView);

  // Again, this time taking theirs.
  mockBackend({
    load_game: load,
    game_view: () => view,
    change_game: () => {
      throw commandError("conflict", "changed elsewhere", { pending: saved });
    },
  });
  expect(await handle.apply(change)).toBe(false);
  await handle.theirs();
  expect(load).toHaveBeenCalledWith({ id: GAME_ID });
  expect(handle.pending).toBeNull();
  expect(handle.revision).toBe("r9");
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["Reloaded the saved version.", false]]);

  // Deleted elsewhere: "Discard" goes Home.
  mockBackend({
    change_game: () => {
      throw commandError("deleted", "deleted elsewhere", { pending: saved });
    },
  });
  router.route = { name: "scoreboard", id: GAME_ID };
  expect(await handle.apply(change)).toBe(false);
  expect(handle.pending?.kind).toBe("deleted");
  await handle.theirs();
  expect(router.route).toEqual({ name: "home" });
  expect(handle.pending).toBeNull();
});

test("other errors become toasts", async () => {
  const handle = await loaded({
    change_game: () => {
      throw commandError("game", "round 3 has not been played");
    },
  });
  expect(await handle.apply(change)).toBe(false);
  expect(handle.pending).toBeNull();
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["round 3 has not been played", true]]);
});

test("a second apply while one is saving is refused, not sent", async () => {
  let release!: () => void;
  const changeGame = vi.fn(
    () => new Promise((resolve) => (release = () => resolve({ value: saved, revision: "r2" }))),
  );
  const handle = await loaded({ change_game: changeGame });
  const first = handle.apply({ kind: "finish" });
  expect(await handle.apply({ kind: "finish" })).toBe(false);
  release();
  expect(await first).toBe(true);
  expect(changeGame).toHaveBeenCalledTimes(1);
  expect(handle.busy).toBe(false);
  expect(handle.pending).toBeNull();
});

test("a view failure after a save keeps the new revision", async () => {
  const handle = await loaded({
    change_game: () => ({ value: saved, revision: "r2" }),
    game_view: (args: { game: Game }) => {
      if (args.game.rounds.length) throw commandError("store", "view failed");
      return view;
    },
  });
  expect(await handle.apply(change)).toBe(true);
  expect(handle.revision).toBe("r2");
  expect(handle.game).toEqual(saved);
  expect(toasts.list.map((t) => t.message)).toEqual(["view failed"]);
});

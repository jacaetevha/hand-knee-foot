// Shared test data and a mocked backend. Nothing here scores: numbers in
// views are hard-coded by each test.

import { mockIPC } from "@tauri-apps/api/mocks";
import presets from "./presets.json";
import type { CommandError } from "../lib/bindings/CommandError";
import type { ErrorDetails } from "../lib/bindings/ErrorDetails";
import type { ErrorKind } from "../lib/bindings/ErrorKind";
import type { Game } from "../lib/bindings/Game";
import type { GameView } from "../lib/bindings/GameView";
import type { Roster } from "../lib/bindings/Roster";
import type { RoundRecord } from "../lib/bindings/RoundRecord";
import type { RuleSet } from "../lib/bindings/RuleSet";
import type { ThemeCard } from "../lib/bindings/ThemeCard";

const [hf, hkf] = presets as unknown as RuleSet[];
/** Hand & Foot. */
export const HF: RuleSet = hf;
/** Hand, Knee & Foot. */
export const HKF: RuleSet = hkf;

export const PRESET_ID = "33333333-3333-4333-8333-333333333333";

/** A custom (editable) copy of Hand, Knee & Foot with id `PRESET_ID`. */
export function customRules(name = "House rules"): RuleSet {
  return { ...structuredClone(HKF), id: PRESET_ID, builtin: false, name };
}

/** The built-in theme (its CSS is the base, so `""`). */
export const MIDNIGHT: ThemeCard = {
  meta: { slug: "midnight-felt", name: "Midnight felt", author: null, builtin: true },
  css: "",
};

/** An uploaded theme. */
export const OCEAN: ThemeCard = {
  meta: { slug: "ocean", name: "Ocean", author: "Kim", builtin: false },
  css: "/* @name Ocean @author Kim */ :root { --accent: #3fa7d6; }",
};

const CREATED = "2026-12-01T19:00:00Z";

/** A fake UUID ending in `n` (1-based). */
export function fakeId(n: number, prefix = "00000000-0000-4000-8000-"): string {
  return prefix + String(n).padStart(12, "0");
}

/** Active players with stable ids `…-000000000001`, `…-000000000002`, … */
export function makeRoster(names: string[]): Roster {
  return {
    players: names.map((name, i) => ({ id: fakeId(i + 1), name, archived: false, created_at: CREATED })),
  };
}

export const GAME_ID = "11111111-1111-4111-8111-111111111111";
export const TEAM_1 = "22222222-2222-4222-8222-222222222221";
export const TEAM_2 = "22222222-2222-4222-8222-222222222222";

/** Teams `Ann & Bo` and `Cy & Di` with fixed ids and timestamps. */
export function makeGame(rules: RuleSet, opts: { rounds?: RoundRecord[]; finished?: boolean } = {}): Game {
  return {
    id: GAME_ID,
    created_at: CREATED,
    updated_at: CREATED,
    finished_at: opts.finished ? "2026-12-01T21:00:00Z" : null,
    rules,
    teams: [
      { id: TEAM_1, name: "Ann & Bo", players: [fakeId(1), fakeId(2)] },
      { id: TEAM_2, name: "Cy & Di", players: [fakeId(3), fakeId(4)] },
    ],
    rounds: opts.rounds ?? [],
  };
}

/** A plausible view of `game`; tests override what they assert on. */
export function makeView(game: Game, overrides: Partial<GameView> = {}): GameView {
  return {
    id: game.id,
    rules_name: game.rules.name,
    phase: { kind: "needs_round", index: game.rounds.length },
    finished: false,
    progress: "Round 1 of 4",
    meld_minimum: game.rules.rounds[game.rounds.length]?.meld_minimum ?? null,
    teams: game.teams.map((t) => ({ id: t.id, label: t.name, players: t.name })),
    standings: game.teams.map((t) => ({ team: t.id, total: 0, rank: 1 })),
    rounds: [],
    totals: game.teams.map(() => 0),
    winners: [],
    ...overrides,
  };
}

type Handler = (args: any) => unknown;

/** Answer IPC commands from `handlers`; any other command throws. */
export function mockBackend(handlers: Record<string, Handler>): void {
  mockIPC((cmd, args) => {
    const h = handlers[cmd];
    if (!h) throw new Error(`unexpected command ${cmd}`);
    return h(args);
  });
}

export function commandError(kind: ErrorKind, message: string, details: ErrorDetails | null = null): CommandError {
  return { kind, message, details };
}

// The New Game form: rule set, team layout and seats (spec §5, §8.2), the
// twin of Dioxus `model/setup.rs`. The class declares its own `$state`
// fields, so a screen holds it as a plain `const draft = new NewGameDraft(2, 2)`.

import type { NewTeam } from "./bindings/NewTeam";
import type { PlayerId } from "./bindings/PlayerId";
import type { PresetId } from "./bindings/PresetId";
import type { Roster } from "./bindings/Roster";
import { playerName } from "./players";

/**
 * Quick layouts offered as buttons: (label, teams, players per team).
 * Anything else (5–6 players, uneven teams) is built with add/remove team
 * and the per-team seat stepper.
 */
export const LAYOUTS: [label: string, teams: number, perTeam: number][] = [
  ["2 teams of 2", 2, 2],
  ["3 teams of 2", 3, 2],
  ["2 teams of 3", 2, 3],
  ["2 players", 2, 1],
  ["3 players", 3, 1],
  ["4 players", 4, 1],
];

export const MAX_TEAMS = 6;
export const MAX_PER_TEAM = 3;

export type TeamDraft = {
  /**
   * Stable for the life of the draft, unlike the team's position: the UI
   * keys each team's inputs by it, so removing a team never moves what was
   * typed into another team's boxes.
   */
  key: number;
  /** Optional; blank means "use the players' names". */
  name: string;
  seats: (PlayerId | null)[];
};

function clamp(n: number, min: number, max: number): number {
  return Math.min(Math.max(n, min), max);
}

function resize(seats: (PlayerId | null)[], n: number): void {
  if (seats.length > n) seats.length = n;
  while (seats.length < n) seats.push(null);
}

export class NewGameDraft {
  preset = $state<PresetId | null>(null);
  teams = $state<TeamDraft[]>([]);
  #nextKey = 0;

  constructor(teams: number, perTeam: number) {
    this.setLayout(teams, perTeam);
  }

  /** `[teams, players per team]` when every team has the same number of seats; `null` for uneven teams. */
  layout(): [number, number] | null {
    const first = this.teams[0];
    if (!first) return null;
    const perTeam = first.seats.length;
    return this.teams.every((t) => t.seats.length === perTeam) ? [this.teams.length, perTeam] : null;
  }

  /** True when every team has exactly one seat (a game of individuals). */
  individuals(): boolean {
    return this.teams.every((t) => t.seats.length === 1);
  }

  /** A team with `seats` empty seats and a key never used before. */
  #newTeam(seats: number): TeamDraft {
    this.#nextKey += 1;
    return { key: this.#nextKey, name: "", seats: Array<PlayerId | null>(seats).fill(null) };
  }

  /** Add a team with as many seats as the last one. Up to `MAX_TEAMS`. */
  addTeam(): void {
    if (this.teams.length < MAX_TEAMS) {
      const seats = this.teams.at(-1)?.seats.length ?? 1;
      this.teams.push(this.#newTeam(seats));
    }
  }

  /** Remove a team (its players are unseated). At least 2 teams stay. */
  removeTeam(team: number): void {
    if (this.teams.length > 2 && team >= 0 && team < this.teams.length) {
      this.teams.splice(team, 1);
    }
  }

  /** Give one team `seats` seats (1..=`MAX_PER_TEAM`), keeping who fits. */
  setSeats(team: number, seats: number): void {
    const t = this.teams[team];
    if (t) resize(t.seats, clamp(seats, 1, MAX_PER_TEAM));
  }

  /** Change the layout, keeping names and seated players that still fit. */
  setLayout(teams: number, perTeam: number): void {
    const n = clamp(teams, 2, MAX_TEAMS);
    const per = clamp(perTeam, 1, MAX_PER_TEAM);
    if (this.teams.length > n) this.teams.length = n;
    while (this.teams.length < n) this.teams.push(this.#newTeam(per));
    for (const team of this.teams) resize(team.seats, per);
  }

  /**
   * Seat a player. A player can only sit in one seat, so seating someone
   * who is already seated elsewhere moves them.
   */
  seat(team: number, seat: number, player: PlayerId | null): void {
    if (player !== null) {
      for (const t of this.teams) {
        t.seats.forEach((s, i) => {
          if (s === player) t.seats[i] = null;
        });
      }
    }
    const t = this.teams[team];
    if (t && seat >= 0 && seat < t.seats.length) t.seats[seat] = player;
  }

  seated(): Set<PlayerId> {
    const ids = new Set<PlayerId>();
    for (const t of this.teams) for (const s of t.seats) if (s !== null) ids.add(s);
    return ids;
  }

  /** What still stops the game from starting. Empty = ready. */
  problems(): string[] {
    const problems: string[] = [];
    if (this.preset === null) problems.push("Pick a rule set.");
    if (this.teams.some((t) => t.seats.some((s) => s === null))) problems.push("Fill every seat.");
    return problems;
  }

  /** The team's name: what was typed, or the players' names joined. */
  teamName(team: number, roster: Roster): string {
    const draft = this.teams[team];
    if (!draft) return "";
    const typed = draft.name.trim();
    if (typed !== "") return typed;
    const names = draft.seats
      .filter((s): s is PlayerId => s !== null)
      .filter((id) => roster.players.some((p) => p.id === id))
      .map((id) => playerName(roster, id));
    return names.length === 0 ? `Team ${team + 1}` : names.join(" & ");
  }

  /** The teams to start the game with, or the first problem. */
  buildTeams(roster: Roster): NewTeam[] | string {
    const problem = this.problems()[0];
    if (problem !== undefined) return problem;
    return this.teams.map((t, i) => ({
      name: this.teamName(i, roster),
      players: t.seats.filter((s): s is PlayerId => s !== null),
    }));
  }
}

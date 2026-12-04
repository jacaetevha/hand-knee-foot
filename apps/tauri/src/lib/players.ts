// Roster lookups, the same rules as `hkf_core::roster`.

import type { Player } from "./bindings/Player";
import type { PlayerId } from "./bindings/PlayerId";
import type { Roster } from "./bindings/Roster";

export function activePlayers(roster: Roster): Player[] {
  return roster.players.filter((p) => !p.archived);
}

/** Type-ahead: active players whose name contains `query` (case-insensitive). */
export function searchPlayers(roster: Roster, query: string): Player[] {
  const q = query.trim().toLowerCase();
  return activePlayers(roster).filter((p) => p.name.toLowerCase().includes(q));
}

export function findActiveByName(roster: Roster, name: string): Player | undefined {
  const n = name.trim().toLowerCase();
  return activePlayers(roster).find((p) => p.name.toLowerCase() === n);
}

/** The player's name, or `""` when they aren't in the roster. */
export function playerName(roster: Roster, id: PlayerId): string {
  return roster.players.find((p) => p.id === id)?.name ?? "";
}

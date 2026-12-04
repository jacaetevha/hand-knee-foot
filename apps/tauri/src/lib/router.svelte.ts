// A tiny hash router: `#/`, `#/new`, `#/game/<id>`, `#/game/<id>/round/<i>`,
// `#/game/<id>/summary/<i>`, `#/history`, `#/players`, `#/rules`,
// `#/rules/<id>`, `#/themes`, `#/settings`. Anything else is `not_found`.

import type { GameId } from "./bindings/GameId";
import type { PresetId } from "./bindings/PresetId";

export type Route =
  | { name: "home" }
  | { name: "new_game" }
  | { name: "scoreboard"; id: GameId }
  | { name: "score_round"; id: GameId; index: number }
  | { name: "round_summary"; id: GameId; index: number }
  | { name: "history" }
  | { name: "players" }
  | { name: "rules" }
  | { name: "rule_editor"; id: PresetId }
  | { name: "themes" }
  | { name: "settings" }
  | { name: "not_found"; path: string };

const UUID = /^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$/;
const INDEX = /^\d+$/;
/** The store's preset id rule (`builtin-hkf`, or a UUID). */
const PRESET_ID = /^[A-Za-z0-9-]+$/;

/** The sections reachable from a single path segment. */
const SECTIONS = {
  "/history": { name: "history" },
  "/players": { name: "players" },
  "/rules": { name: "rules" },
  "/themes": { name: "themes" },
  "/settings": { name: "settings" },
} as const satisfies Record<string, Route>;

/** The route for a `location.hash` (with or without the leading `#`). */
export function parseRoute(hash: string): Route {
  const path = hash.startsWith("#") ? hash.slice(1) : hash;
  if (path === "" || path === "/") return { name: "home" };
  if (path === "/new") return { name: "new_game" };
  if (Object.hasOwn(SECTIONS, path)) return { ...SECTIONS[path as keyof typeof SECTIONS] };
  const parts = path.split("/");
  if (parts.length === 3 && parts[0] === "" && parts[1] === "rules" && PRESET_ID.test(parts[2])) {
    return { name: "rule_editor", id: parts[2] };
  }
  // ["", "game", id, ("round" | "summary", index)?]
  if (parts[0] === "" && parts[1] === "game" && UUID.test(parts[2] ?? "")) {
    const id = parts[2];
    if (parts.length === 3) return { name: "scoreboard", id };
    if (parts.length === 5 && INDEX.test(parts[4])) {
      const index = Number(parts[4]);
      if (Number.isSafeInteger(index)) {
        if (parts[3] === "round") return { name: "score_round", id, index };
        if (parts[3] === "summary") return { name: "round_summary", id, index };
      }
    }
  }
  return { name: "not_found", path };
}

export function href(route: Route): string {
  switch (route.name) {
    case "home":
      return "#/";
    case "new_game":
      return "#/new";
    case "scoreboard":
      return `#/game/${route.id}`;
    case "score_round":
      return `#/game/${route.id}/round/${route.index}`;
    case "round_summary":
      return `#/game/${route.id}/summary/${route.index}`;
    case "history":
      return "#/history";
    case "players":
      return "#/players";
    case "rules":
      return "#/rules";
    case "rule_editor":
      return `#/rules/${route.id}`;
    case "themes":
      return "#/themes";
    case "settings":
      return "#/settings";
    case "not_found":
      return `#${route.path}`;
  }
}

/** Every screen you can reach from anywhere (Dioxus `nav_links`, spec §8.1). */
export const NAV_LINKS: readonly { label: string; route: Route }[] = [
  { label: "History", route: { name: "history" } },
  { label: "Players & Stats", route: { name: "players" } },
  { label: "Rules", route: { name: "rules" } },
  { label: "Themes", route: { name: "themes" } },
  { label: "Settings", route: { name: "settings" } },
];

/** Editing screens have their own Cancel, which asks before discarding; a
 *  nav link there would drop the edits in one click (Dioxus `Shell`). */
export function isEditing(route: Route): boolean {
  return route.name === "score_round" || route.name === "rule_editor";
}

export const router = $state<{ route: Route }>({ route: parseRoute(location.hash) });

/** Go to `route` now, and put it in the address (and history). */
export function navigate(route: Route): void {
  router.route = route;
  const target = href(route);
  if (location.hash !== target) location.hash = target;
}

/** Follow `hashchange` (links, Back); returns the function that stops it. */
export function startRouter(): () => void {
  const update = () => {
    router.route = parseRoute(location.hash);
  };
  update();
  window.addEventListener("hashchange", update);
  return () => window.removeEventListener("hashchange", update);
}

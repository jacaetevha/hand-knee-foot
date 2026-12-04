// A tiny hash router: `#/`, `#/new`, `#/game/<id>`, `#/game/<id>/round/<i>`,
// `#/game/<id>/summary/<i>`. Anything else is `not_found`.

import type { GameId } from "./bindings/GameId";

export type Route =
  | { name: "home" }
  | { name: "new_game" }
  | { name: "scoreboard"; id: GameId }
  | { name: "score_round"; id: GameId; index: number }
  | { name: "round_summary"; id: GameId; index: number }
  | { name: "not_found"; path: string };

const UUID = /^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$/;
const INDEX = /^\d+$/;

/** The route for a `location.hash` (with or without the leading `#`). */
export function parseRoute(hash: string): Route {
  const path = hash.startsWith("#") ? hash.slice(1) : hash;
  if (path === "" || path === "/") return { name: "home" };
  if (path === "/new") return { name: "new_game" };
  const parts = path.split("/");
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
    case "not_found":
      return `#${route.path}`;
  }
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

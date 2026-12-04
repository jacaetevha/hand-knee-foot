import { expect, test } from "vitest";
import { href, parseRoute, type Route } from "./router.svelte";

const ID = "11111111-1111-4111-8111-111111111111";

test("parses every route", () => {
  expect(parseRoute("#/")).toEqual({ name: "home" });
  expect(parseRoute("")).toEqual({ name: "home" });
  expect(parseRoute("#/new")).toEqual({ name: "new_game" });
  expect(parseRoute(`#/game/${ID}`)).toEqual({ name: "scoreboard", id: ID });
  expect(parseRoute(`#/game/${ID.toUpperCase()}`)).toEqual({ name: "scoreboard", id: ID.toUpperCase() });
  expect(parseRoute(`#/game/${ID}/round/2`)).toEqual({ name: "score_round", id: ID, index: 2 });
  expect(parseRoute(`#/game/${ID}/summary/0`)).toEqual({ name: "round_summary", id: ID, index: 0 });
});

test("anything else is not found", () => {
  for (const hash of ["#/game/not-a-uuid", `#/game/${ID}/round/x`, `#/game/${ID}/round/-1`, "#/nope"]) {
    expect(parseRoute(hash)).toEqual({ name: "not_found", path: hash.slice(1) });
  }
});

test("hrefs round-trip", () => {
  const routes: Route[] = [
    { name: "home" },
    { name: "new_game" },
    { name: "scoreboard", id: ID },
    { name: "score_round", id: ID, index: 3 },
    { name: "round_summary", id: ID, index: 0 },
    { name: "not_found", path: "/nope" },
  ];
  for (const r of routes) {
    expect(parseRoute(href(r))).toEqual(r);
  }
  expect(href({ name: "home" })).toBe("#/");
  expect(href({ name: "score_round", id: ID, index: 3 })).toBe(`#/game/${ID}/round/3`);
});

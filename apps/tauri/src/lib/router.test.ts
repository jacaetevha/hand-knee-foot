import { expect, test } from "vitest";
import { NAV_LINKS, href, isEditing, parseRoute, type Route } from "./router.svelte";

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
    { name: "history" },
    { name: "players" },
    { name: "rules" },
    { name: "rule_editor", id: "builtin-hkf" },
    { name: "rule_editor", id: ID },
    { name: "themes" },
    { name: "settings" },
    { name: "not_found", path: "/nope" },
  ];
  for (const r of routes) {
    expect(parseRoute(href(r))).toEqual(r);
  }
  expect(href({ name: "home" })).toBe("#/");
  expect(href({ name: "score_round", id: ID, index: 3 })).toBe(`#/game/${ID}/round/3`);
});

test("parses the section routes", () => {
  expect(parseRoute("#/history")).toEqual({ name: "history" });
  expect(parseRoute("#/players")).toEqual({ name: "players" });
  expect(parseRoute("#/rules")).toEqual({ name: "rules" });
  expect(parseRoute("#/themes")).toEqual({ name: "themes" });
  expect(parseRoute("#/settings")).toEqual({ name: "settings" });
  expect(parseRoute("#/rules/builtin-hkf")).toEqual({ name: "rule_editor", id: "builtin-hkf" });
  expect(parseRoute(`#/rules/${ID}`)).toEqual({ name: "rule_editor", id: ID });
  expect(parseRoute("#/rules/bad id!")).toEqual({ name: "not_found", path: "/rules/bad id!" });
  expect(parseRoute("#/rules/")).toEqual({ name: "not_found", path: "/rules/" });
});

test("the nav covers every section and editing screens are marked", () => {
  expect(NAV_LINKS.map((l) => l.label)).toEqual(["History", "Players & Stats", "Rules", "Themes", "Settings"]);
  expect(NAV_LINKS.map((l) => href(l.route))).toEqual([
    "#/history",
    "#/players",
    "#/rules",
    "#/themes",
    "#/settings",
  ]);
  const routes: Route[] = [
    { name: "home" },
    { name: "new_game" },
    { name: "scoreboard", id: ID },
    { name: "score_round", id: ID, index: 0 },
    { name: "round_summary", id: ID, index: 0 },
    { name: "history" },
    { name: "players" },
    { name: "rules" },
    { name: "rule_editor", id: ID },
    { name: "themes" },
    { name: "settings" },
    { name: "not_found", path: "/x" },
  ];
  expect(routes.filter(isEditing).map((r) => r.name)).toEqual(["score_round", "rule_editor"]);
});

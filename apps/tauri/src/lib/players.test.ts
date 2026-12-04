import { expect, test } from "vitest";
import { makeRoster } from "../test/fixtures";
import { activePlayers, findActiveByName, playerName, searchPlayers } from "./players";

function roster() {
  const r = makeRoster(["Jason", "Jasmine", "Jasper", "Ann"]);
  r.players[2].archived = true;
  return r;
}

test("search is case-insensitive and skips archived players", () => {
  const r = roster();
  expect(searchPlayers(r, "JAS").map((p) => p.name)).toEqual(["Jason", "Jasmine"]);
  expect(searchPlayers(r, "  ").map((p) => p.name)).toEqual(["Jason", "Jasmine", "Ann"]);
  expect(activePlayers(r).map((p) => p.name)).toEqual(["Jason", "Jasmine", "Ann"]);
});

test("exact names are found after trimming", () => {
  const r = roster();
  expect(findActiveByName(r, "  ann ")?.name).toBe("Ann");
  expect(findActiveByName(r, "jasper")).toBeUndefined();
  expect(findActiveByName(r, "jas")).toBeUndefined();
  expect(playerName(r, r.players[0].id)).toBe("Jason");
  expect(playerName(r, "nobody")).toBe("");
});

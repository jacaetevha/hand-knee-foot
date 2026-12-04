import { expect, test } from "vitest";
import { makeRoster } from "../test/fixtures";
import { MAX_PER_TEAM, MAX_TEAMS, NewGameDraft } from "./setup.svelte";

function roster(names: string[]) {
  const r = makeRoster(names);
  return { roster: r, p: r.players.map((x) => x.id) };
}

test("layout resizes and keeps what fits", () => {
  const { p } = roster(["Jason", "Kim"]);
  const draft = new NewGameDraft(2, 2);
  draft.seat(0, 0, p[0]);
  draft.teams[0].name = "Aces";
  draft.setLayout(3, 1);
  expect(draft.layout()).toEqual([3, 1]);
  expect(draft.teams[0].seats).toEqual([p[0]]);
  expect(draft.teams[0].name).toBe("Aces");
  draft.setLayout(1, 9); // clamped
  expect(draft.layout()).toEqual([2, MAX_PER_TEAM]);
});

test("custom layouts allow uneven teams and more players", () => {
  const { roster: r, p } = roster(["A", "B", "C"]);
  const draft = new NewGameDraft(2, 2);
  draft.setSeats(1, 1);
  expect(draft.layout()).toBeNull();
  expect(draft.individuals()).toBe(false);
  draft.seat(0, 0, p[0]);
  draft.seat(0, 1, p[1]);
  draft.seat(1, 0, p[2]);
  draft.preset = "builtin-hf";
  const teams = draft.buildTeams(r);
  if (typeof teams === "string") throw new Error(teams);
  expect([teams[0].players.length, teams[1].players.length]).toEqual([2, 1]);

  const six = new NewGameDraft(4, 1);
  six.addTeam();
  six.addTeam();
  six.addTeam(); // capped
  expect(six.layout()).toEqual([MAX_TEAMS, 1]);
  expect(six.individuals()).toBe(true);
  six.removeTeam(0);
  expect(six.teams.length).toBe(5);
  const two = new NewGameDraft(2, 1);
  two.removeTeam(0); // at least two teams stay
  expect(two.teams.length).toBe(2);
});

test("team keys are unique and survive removing a team", () => {
  const draft = new NewGameDraft(3, 1);
  const keys = draft.teams.map((t) => t.key);
  draft.removeTeam(0);
  expect(draft.teams.map((t) => t.key)).toEqual(keys.slice(1));
  draft.addTeam();
  draft.setLayout(4, 2);
  const all = new Set(draft.teams.map((t) => t.key));
  expect(all.size).toBe(4);
  expect(keys.slice(1).includes(draft.teams[2].key)).toBe(false);
});

test("seating a player again moves them", () => {
  const { p } = roster(["Jason"]);
  const draft = new NewGameDraft(2, 2);
  draft.seat(0, 0, p[0]);
  draft.seat(1, 1, p[0]);
  expect(draft.teams[0].seats[0]).toBeNull();
  expect(draft.teams[1].seats[1]).toBe(p[0]);
  expect(draft.seated().size).toBe(1);
});

test("problems until ready", () => {
  const { p } = roster(["A", "B"]);
  const draft = new NewGameDraft(2, 1);
  expect(draft.problems()).toEqual(["Pick a rule set.", "Fill every seat."]);
  draft.preset = "builtin-hf";
  draft.seat(0, 0, p[0]);
  draft.seat(1, 0, p[1]);
  expect(draft.problems()).toEqual([]);
});

test("team names default to players", () => {
  const { roster: r, p } = roster(["Jason", "Kim", "Pat"]);
  const draft = new NewGameDraft(2, 2);
  draft.preset = "builtin-hf";
  draft.seat(0, 0, p[0]);
  draft.seat(0, 1, p[1]);
  expect(draft.teamName(0, r)).toBe("Jason & Kim");
  expect(draft.teamName(1, r)).toBe("Team 2");
  draft.teams[1].name = "  The Deuces ";
  expect(draft.teamName(1, r)).toBe("The Deuces");
  expect(draft.buildTeams(r)).toBe("Fill every seat.");
});

test("builds teams", () => {
  const { roster: r, p } = roster(["A", "B", "C", "D"]);
  const draft = new NewGameDraft(2, 2);
  draft.preset = "builtin-hf";
  p.forEach((id, i) => draft.seat(Math.floor(i / 2), i % 2, id));
  const teams = draft.buildTeams(r);
  if (typeof teams === "string") throw new Error(teams);
  expect(teams.length).toBe(2);
  expect(teams[1].name).toBe("C & D");
  expect(teams[1].players).toEqual([p[2], p[3]]);
});

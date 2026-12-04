import { clearMocks } from "@tauri-apps/api/mocks";
import { render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { toasts } from "./lib/toasts.svelte";
import {
  GAME_ID,
  HF,
  MIDNIGHT,
  PRESET_ID,
  customRules,
  makeGame,
  makeRoster,
  makeView,
  mockBackend,
} from "./test/fixtures";
import type { Game } from "./lib/bindings/Game";
import App from "./App.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
  location.hash = "";
});

const startup = (notices: string[] = []) => () => ({
  roster: makeRoster(["Ann", "Bo", "Cy", "Di"]),
  theme: { slug: "midnight-felt", css: "" },
  notices,
});

test("unknown pages fail gently", async () => {
  location.hash = "#/no/such/page";
  mockBackend({ startup: startup() });
  render(App);
  expect(screen.getByText("Nothing here")).toBeTruthy();
  await waitFor(() => expect(document.getElementById("active-theme")).not.toBeNull());
});

test("the brand links home and startup notices become toasts", async () => {
  location.hash = "#/";
  mockBackend({ startup: startup(["A saved game was unreadable."]), home: () => ({ resume: null, notices: [] }) });
  const { container } = render(App);
  const brand = container.querySelector("a.brand");
  expect(brand?.getAttribute("href")).toBe("#/");
  expect(brand?.textContent).toContain("Hand, Knee & Foot");
  expect(container.querySelector("nav.topnav")?.getAttribute("aria-label")).toBe("Main");
  await waitFor(() =>
    expect(container.querySelector(".toast.error")?.textContent).toContain("A saved game was unreadable."),
  );
});

test("editing screens hide the brand link", async () => {
  const game = makeGame(HF);
  location.hash = `#/game/${GAME_ID}/round/0`;
  mockBackend({
    startup: startup(),
    load_game: () => ({ value: game, revision: "r1" }),
    game_view: (args: { game: Game }) => makeView(args.game),
    preview_round: ({ entries }: { entries: unknown[] }) => ({
      teams: entries.map(() => ({
        score: {
          books: [],
          books_total: 0,
          other_table_points: 0,
          red_threes: 0,
          went_down_first_bonus: 0,
          going_out_bonus: 0,
          held_penalty: 0,
          total: 0,
        },
        books: [],
      })),
      issues: [],
    }),
  });
  const { container } = render(App);
  await screen.findByRole("heading", { level: 1, name: "Score round 1" });
  expect(container.querySelector("span.brand")?.textContent).toContain("Hand, Knee & Foot");
  expect(container.querySelector("a.brand")).toBeNull();
  expect(container.querySelector("nav.topnav")).toBeNull();

  location.hash = `#/game/${GAME_ID}`;
  await screen.findByRole("heading", { level: 1, name: "Hand & Foot" });
  expect(container.querySelector("a.brand")?.getAttribute("href")).toBe("#/");
  expect(container.querySelector("span.brand")).toBeNull();
  expect(container.querySelector("nav.topnav")).not.toBeNull();
});

test("every page links to every section", async () => {
  location.hash = "#/no/such/page";
  mockBackend({ startup: startup() });
  const { container } = render(App);
  const hrefs = [...container.querySelectorAll("nav.topnav a")].map((a) => a.getAttribute("href"));
  expect(hrefs).toEqual(["#/history", "#/players", "#/rules", "#/themes", "#/settings"]);
  await waitFor(() => expect(document.getElementById("active-theme")).not.toBeNull());
});

test("the current section's link is marked", async () => {
  location.hash = "#/settings";
  mockBackend({
    startup: startup(),
    settings: () => ({ themes: [MIDNIGHT.meta], data_dir: "/tmp/hkf", version: "0.1.0", notices: [] }),
  });
  const { container } = render(App);
  const active = [...container.querySelectorAll("nav.topnav a.active")];
  expect(active.map((a) => a.textContent)).toEqual(["Settings"]);
  await waitFor(() => expect(document.getElementById("active-theme")).not.toBeNull());
});

test("the rule editor hides the nav", async () => {
  location.hash = `#/rules/${PRESET_ID}`;
  mockBackend({
    startup: startup(),
    load_preset: () => ({ value: customRules(), revision: "r1" }),
    check_rules: () => [],
  });
  const { container } = render(App);
  await screen.findByRole("heading", { level: 1, name: "Edit rules" });
  expect(container.querySelector("span.brand")?.textContent).toContain("Hand, Knee & Foot");
  expect(container.querySelector("a.brand")).toBeNull();
  expect(container.querySelector("nav.topnav")).toBeNull();
  await waitFor(() => expect(document.getElementById("active-theme")).not.toBeNull());
});

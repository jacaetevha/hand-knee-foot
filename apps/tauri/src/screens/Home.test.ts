import { clearMocks } from "@tauri-apps/api/mocks";
import { render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { NAV_LINKS, href } from "../lib/router.svelte";
import { toasts } from "../lib/toasts.svelte";
import { GAME_ID, HF, makeGame, makeView, mockBackend } from "../test/fixtures";
import Home from "./Home.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
});

test("without games it offers a new game", async () => {
  mockBackend({ home: () => ({ resume: null, notices: [] }) });
  const { container } = render(Home);
  const link = screen.getByRole("link", { name: "New game" });
  expect(link.getAttribute("href")).toBe("#/new");
  expect(container.querySelector("h1")?.textContent).toBe("Hand, Knee & Foot");
  // Let `home` answer before checking nothing to resume shows up.
  await new Promise((r) => setTimeout(r, 0));
  expect(screen.queryByText("Resume")).toBeNull();
});

test("it resumes the game in progress", async () => {
  const game = makeGame(HF);
  const resume = makeView(game, {
    progress: "Round 1 of 4",
    standings: [
      { team: game.teams[1].id, total: 1240, rank: 1 },
      { team: game.teams[0].id, total: 0, rank: 2 },
    ],
  });
  mockBackend({ home: () => ({ resume, notices: ["1 saved game(s) are from a newer version of the app and are hidden."] }) });
  const { container } = render(Home);
  const link = await screen.findByRole("link", { name: "Resume" });
  expect(link.getAttribute("href")).toBe(`#/game/${GAME_ID}`);
  expect(screen.getByRole("heading", { name: "Resume" })).toBeTruthy();
  expect(screen.getByText("Round 1 of 4")).toBeTruthy();
  expect(screen.getByText("Hand & Foot")).toBeTruthy();
  const rows = [...container.querySelectorAll(".card.hero .stepper-row")].map((r) => [
    r.querySelector("span")?.textContent,
    r.querySelector("strong.num")?.textContent,
  ]);
  expect(rows).toEqual([
    ["Cy & Di", "1,240"],
    ["Ann & Bo", "0"],
  ]);
  await waitFor(() =>
    expect(toasts.list.map((t) => [t.message, t.error])).toEqual([
      ["1 saved game(s) are from a newer version of the app and are hidden.", true],
    ]),
  );
});

test("links to every section as tiles", async () => {
  mockBackend({ home: () => ({ resume: null, notices: [] }) });
  const { container } = render(Home);
  const nav = container.querySelector("nav.row.nav-tiles");
  expect(nav?.getAttribute("aria-label")).toBe("More");
  const tiles = [...(nav?.querySelectorAll("a.button") ?? [])].map((a) => [a.textContent, a.getAttribute("href")]);
  expect(tiles).toEqual(NAV_LINKS.map((l) => [l.label, href(l.route)]));
  await new Promise((r) => setTimeout(r, 0));
});

import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import type { HistoryRow } from "../lib/bindings/HistoryRow";
import { toasts } from "../lib/toasts.svelte";
import { GAME_ID, mockBackend } from "../test/fixtures";
import History from "./History.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
});

const inProgress: HistoryRow = {
  id: GAME_ID,
  date: "Dec 1, 2026",
  rules: "Hand & Foot",
  finished: false,
  status: "Round 1 of 4",
  teams: [
    { name: "Ann & Bo", total: "0", winner: false },
    { name: "Cy & Di", total: "0", winner: false },
  ],
};

const finished: HistoryRow = {
  ...inProgress,
  finished: true,
  status: "Finished",
  teams: [
    { name: "Cy & Di", total: "570", winner: true },
    { name: "Ann & Bo", total: "0", winner: false },
  ],
};

test("lists saved games", async () => {
  mockBackend({ history: () => ({ rows: [inProgress], notices: [] }) });
  const { container } = render(History);
  const resume = await screen.findByRole("link", { name: "Resume" });
  expect(resume.classList.contains("button")).toBe(true);
  expect(resume.classList.contains("primary")).toBe(true);
  expect(resume.getAttribute("href")).toBe(`#/game/${GAME_ID}`);
  expect(screen.getByRole("heading", { level: 3, name: "Hand & Foot" })).toBeTruthy();
  expect(screen.getByText("Dec 1, 2026")).toBeTruthy();
  const tag = container.querySelector(".history-row span.tag");
  expect(tag?.textContent).toBe("Round 1 of 4");
  expect(tag?.classList.contains("success")).toBe(false);
  const teams = [...container.querySelectorAll(".history-teams > span")].map((s) => [
    s.textContent,
    s.querySelector("strong.num")?.textContent,
  ]);
  expect(teams).toEqual([
    ["Ann & Bo 0", "0"],
    ["Cy & Di 0", "0"],
  ]);
  expect(screen.getByRole("button", { name: "Delete…" })).toBeTruthy();
  expect(screen.queryByText("No games yet")).toBeNull();
});

test("without games says so", async () => {
  mockBackend({ history: () => ({ rows: [], notices: [] }) });
  render(History);
  expect(await screen.findByText("No games yet")).toBeTruthy();
  expect(screen.getByText("Finished and in-progress games show up here.")).toBeTruthy();
  expect(screen.getByRole("link", { name: "New game" }).getAttribute("href")).toBe("#/new");
});

test("delete asks first, then removes the game", async () => {
  const deleteGame = vi.fn(() => null);
  mockBackend({ history: () => ({ rows: [finished], notices: [] }), delete_game: deleteGame });
  const { container } = render(History);
  const view = await screen.findByRole("link", { name: "View" });
  expect(view.getAttribute("href")).toBe(`#/game/${GAME_ID}`);
  const tag = container.querySelector(".history-row span.tag");
  expect(tag?.textContent).toBe("Finished");
  expect(tag?.classList.contains("success")).toBe(true);
  const winner = container.querySelector("span.winner-name");
  expect(winner?.textContent).toContain("🏆 Cy & Di");
  expect(winner?.textContent).toContain("570");

  await fireEvent.click(screen.getByRole("button", { name: "Delete…" }));
  expect(screen.getByText("Delete this game for good?")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Delete" })).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Keep" }));
  expect(screen.queryByText("Delete this game for good?")).toBeNull();

  await fireEvent.click(screen.getByRole("button", { name: "Delete…" }));
  await fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  await waitFor(() => expect(container.querySelector(".history-row")).toBeNull());
  expect(deleteGame).toHaveBeenCalledTimes(1);
  expect(deleteGame).toHaveBeenCalledWith({ id: GAME_ID });
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["Game deleted.", false]]);
});

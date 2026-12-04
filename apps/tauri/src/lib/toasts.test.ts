import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { INFO_TOAST_MS, dismiss, error, info, toasts } from "./toasts.svelte";

beforeEach(() => {
  vi.useFakeTimers();
  toasts.list = [];
});
afterEach(() => {
  vi.useRealTimers();
});

test("info toasts clear themselves after 4 s", () => {
  info("Saved.");
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["Saved.", false]]);
  vi.advanceTimersByTime(INFO_TOAST_MS - 1);
  expect(toasts.list.length).toBe(1);
  vi.advanceTimersByTime(1);
  expect(toasts.list.length).toBe(0);
  expect(INFO_TOAST_MS).toBe(4000);
});

test("errors stay until dismissed and only the newest 4 are kept", () => {
  for (const m of ["a", "b", "c", "d", "e"]) error(m);
  expect(toasts.list.map((t) => t.message)).toEqual(["b", "c", "d", "e"]);
  expect(toasts.list.every((t) => t.error)).toBe(true);
  vi.advanceTimersByTime(60_000);
  expect(toasts.list.length).toBe(4);
  dismiss(toasts.list[0].id);
  expect(toasts.list.map((t) => t.message)).toEqual(["c", "d", "e"]);
});

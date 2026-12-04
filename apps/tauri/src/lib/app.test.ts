import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, expect, test } from "vitest";
import { makeRoster, mockBackend } from "../test/fixtures";
import { app, startApp } from "./app.svelte";
import { toasts } from "./toasts.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
});

test("startup applies the theme as text and shows notices", async () => {
  const roster = makeRoster(["Ann"]);
  const css = ":root { --accent: #3fa7d6; }";
  mockBackend({ startup: () => ({ roster, theme: { slug: "ocean", css }, notices: ["x"] }) });
  // Something else in the head, so "at the end" means something.
  document.head.appendChild(document.createElement("meta"));

  await startApp();

  const style = document.getElementById("active-theme");
  expect(style?.tagName).toBe("STYLE");
  expect(style?.parentElement).toBe(document.head);
  expect(document.head.lastElementChild).toBe(style);
  expect(style?.textContent).toBe(css);
  expect(app.roster).toEqual(roster);
  expect(app.activeTheme).toBe("ocean");
  expect(app.ready).toBe(true);
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["x", true]]);
});

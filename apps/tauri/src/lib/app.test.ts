import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, expect, test } from "vitest";
import { OCEAN, commandError, makeRoster, mockBackend } from "../test/fixtures";
import { app, changeRoster, startApp, switchTheme } from "./app.svelte";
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

test("changeRoster saves through the backend; a refusal refreshes the roster", async () => {
  const withJo = makeRoster(["Ann", "Jo"]);
  const reloaded = makeRoster(["Ann", "Jo", "Kim"]);
  let refuse = false;
  let rosterCalls = 0;
  mockBackend({
    change_roster: () => {
      if (refuse) throw commandError("roster", "there is already a player named ann");
      return withJo;
    },
    roster: () => {
      rosterCalls++;
      return reloaded;
    },
  });

  expect(await changeRoster({ kind: "add", name: "Jo" })).toBe(true);
  expect(app.roster).toEqual(withJo);
  expect(toasts.list).toEqual([]);

  refuse = true;
  expect(await changeRoster({ kind: "add", name: "ann" })).toBe(false);
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["there is already a player named ann", true]]);
  expect(rosterCalls).toBe(1);
  expect(app.roster).toEqual(reloaded);
});

test("switchTheme applies the CSS; a failure keeps the theme", async () => {
  mockBackend({
    switch_theme: ({ slug }: { slug: string }) => {
      if (slug === "ocean") return { slug: "ocean", css: OCEAN.css };
      throw commandError("theme", `theme \`${slug}\` not found`);
    },
  });

  expect(await switchTheme("ocean")).toBe(true);
  expect(app.activeTheme).toBe("ocean");
  expect(document.getElementById("active-theme")?.textContent).toBe(OCEAN.css);

  expect(await switchTheme("gone")).toBe(false);
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["Couldn't switch theme: theme `gone` not found", true]]);
  expect(app.activeTheme).toBe("ocean");
  expect(document.getElementById("active-theme")?.textContent).toBe(OCEAN.css);
});

test("theme switches are sent one at a time, and the newest one shows", async () => {
  const sent: string[] = [];
  const release: Array<() => void> = [];
  mockBackend({
    switch_theme: ({ slug }: { slug: string }) => {
      sent.push(slug);
      return new Promise((resolve) => release.push(() => resolve({ slug, css: `/* ${slug} */` })));
    },
  });
  const first = switchTheme("ocean");
  const second = switchTheme("rose");
  await new Promise((r) => setTimeout(r, 0));
  expect(sent).toEqual(["ocean"]);
  release[0]();
  expect(await first).toBe(false);
  await new Promise((r) => setTimeout(r, 0));
  expect(sent).toEqual(["ocean", "rose"]);
  release[1]();
  expect(await second).toBe(true);
  expect(app.activeTheme).toBe("rose");
});

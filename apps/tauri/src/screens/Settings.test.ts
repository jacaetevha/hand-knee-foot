import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import { app, setActiveTheme } from "../lib/app.svelte";
import type { SettingsInfo } from "../lib/bindings/SettingsInfo";
import { toasts } from "../lib/toasts.svelte";
import { MIDNIGHT, OCEAN, commandError, mockBackend } from "../test/fixtures";
import Settings from "./Settings.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
  setActiveTheme({ slug: "midnight-felt", css: "" });
});

const settings = (): SettingsInfo => ({
  themes: [MIDNIGHT.meta, OCEAN.meta],
  data_dir: "/tmp/hkf",
  version: "0.1.0",
  notices: [],
});

function menu(): HTMLSelectElement {
  return screen.getByRole("combobox", { name: "Theme" }) as HTMLSelectElement;
}

test("shows the theme, the data folder and the version", async () => {
  mockBackend({ settings });
  const { container } = render(Settings);
  expect(screen.getByRole("heading", { level: 1, name: "Settings" })).toBeTruthy();
  await screen.findByRole("option", { name: "Ocean" });
  expect(menu().value).toBe("midnight-felt");
  expect([...menu().options].map((o) => [o.value, o.textContent])).toEqual([
    ["midnight-felt", "Midnight felt"],
    ["ocean", "Ocean"],
  ]);
  const reset = screen.getByRole("button", { name: "Reset to Midnight felt" }) as HTMLButtonElement;
  expect(reset.classList.contains("ghost")).toBe(true);
  expect(reset.disabled).toBe(true);
  const manage = screen.getByRole("link", { name: "Manage themes" });
  expect(manage.getAttribute("href")).toBe("#/themes");
  expect(manage.classList.contains("ghost")).toBe(true);
  expect(container.querySelector("p.faint code")?.textContent).toBe("--reset-theme");
  expect(container.querySelector("p.faint")?.textContent).toBe(
    "If a theme ever makes the app unreadable, start it with --reset-theme.",
  );
  expect(container.querySelector("code.path")?.textContent).toBe("/tmp/hkf");
  expect(screen.getByRole("button", { name: "Open data folder" })).toBeTruthy();
  expect(screen.getByText("Hand, Knee & Foot scorer, version 0.1.0.")).toBeTruthy();
});

test("the menu switches theme and a failure puts it back", async () => {
  const switchTheme = vi.fn(({ slug }: { slug: string }) => {
    if (slug === "ocean") return { slug, css: OCEAN.css };
    throw commandError("theme", "the settings file is read-only");
  });
  mockBackend({ settings, switch_theme: switchTheme });
  render(Settings);
  await screen.findByRole("option", { name: "Ocean" });

  await fireEvent.change(menu(), { target: { value: "ocean" } });
  await waitFor(() => expect(document.getElementById("active-theme")?.textContent).toBe(OCEAN.css));
  expect(switchTheme).toHaveBeenCalledWith({ slug: "ocean" });
  expect(app.activeTheme).toBe("ocean");
  expect(menu().value).toBe("ocean");

  await fireEvent.change(menu(), { target: { value: "midnight-felt" } });
  await waitFor(() => expect(toasts.list).toHaveLength(1));
  expect(toasts.list[0]).toMatchObject({ message: "Couldn't switch theme: the settings file is read-only", error: true });
  expect(menu().value).toBe("ocean");
  expect(app.activeTheme).toBe("ocean");
});

test("opens the data folder or says why not", async () => {
  const open = vi.fn(() => null);
  mockBackend({ settings, open_data_folder: open });
  render(Settings);
  await screen.findByRole("option", { name: "Ocean" });
  const button = screen.getByRole("button", { name: "Open data folder" });
  await fireEvent.click(button);
  await waitFor(() => expect(open).toHaveBeenCalledTimes(1));
  // Let the answer arrive: a click while it's on its way is ignored.
  await new Promise((r) => setTimeout(r, 0));
  expect(toasts.list).toHaveLength(0);

  open.mockImplementation(() => {
    throw commandError("store", "no program to open it");
  });
  await fireEvent.click(button);
  await waitFor(() => expect(toasts.list).toHaveLength(1));
  expect(toasts.list[0]).toMatchObject({ message: "Couldn't open the folder: no program to open it", error: true });
});

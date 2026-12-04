import { clearMocks } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import { app, setActiveTheme } from "../lib/app.svelte";
import type { ThemeCard } from "../lib/bindings/ThemeCard";
import type { ThemeList } from "../lib/bindings/ThemeList";
import type { ThemeMeta } from "../lib/bindings/ThemeMeta";
import { toasts } from "../lib/toasts.svelte";
import { MIDNIGHT, OCEAN, commandError, mockBackend } from "../test/fixtures";
import Themes from "./Themes.svelte";

afterEach(() => {
  clearMocks();
  toasts.list = [];
  setActiveTheme({ slug: "midnight-felt", css: "" });
});

const list = (themes: ThemeCard[]) => (): ThemeList => ({ themes, notices: [] });

/** The card whose `h3` is `name`. */
function card(container: HTMLElement, name: string): HTMLElement | undefined {
  return [...container.querySelectorAll<HTMLElement>(".theme-card")].find(
    (c) => c.querySelector("h3")?.textContent === name,
  );
}

function within(element: HTMLElement | undefined, text: string): HTMLButtonElement | undefined {
  return [...(element?.querySelectorAll("button") ?? [])].find((b) => b.textContent?.trim() === text);
}

test("previews each theme and marks the one in use", async () => {
  mockBackend({ themes: list([MIDNIGHT, OCEAN]) });
  const { container } = render(Themes);
  expect(screen.getByRole("heading", { level: 1, name: "Themes" })).toBeTruthy();
  await waitFor(() => expect(container.querySelectorAll("iframe.theme-preview")).toHaveLength(2));
  const frames = [...container.querySelectorAll("iframe.theme-preview")] as HTMLIFrameElement[];
  expect(frames.map((f) => f.getAttribute("title"))).toEqual(["Preview of Midnight felt", "Preview of Ocean"]);
  for (const f of frames) await fireEvent.load(f);
  expect(frames[1].contentDocument?.getElementById("theme")?.textContent).toBe(OCEAN.css);
  expect(frames[0].contentDocument?.getElementById("theme")?.textContent).toBe("");
  expect(screen.getByText("by Kim")).toBeTruthy();
  expect(screen.getAllByText("In use")).toHaveLength(1);
  expect(card(container, "Midnight felt")?.classList.contains("active")).toBe(true);
  expect(within(card(container, "Midnight felt"), "Use")).toBeUndefined();
  expect(within(card(container, "Midnight felt"), "Delete…")).toBeUndefined();
  expect(within(card(container, "Ocean"), "Delete…")).toBeTruthy();
  const upload = screen.getByRole("button", { name: "Upload a theme…" });
  expect(upload.classList.contains("primary")).toBe(true);
  const reset = screen.getByRole("button", { name: "Reset to Midnight felt" }) as HTMLButtonElement;
  expect(reset.classList.contains("ghost")).toBe(true);
  expect(reset.disabled).toBe(true);
  const details = container.querySelector("details.card");
  expect(details?.querySelector("summary")?.textContent).toBe("Make your own theme");
  expect(details?.querySelector("p.muted")?.textContent).toBe(
    "A theme is a CSS file that changes Midnight felt's design tokens. Anything it leaves out keeps its Midnight " +
      "felt value. Themes can't load anything from the internet: use data: URLs for images and fonts.",
  );
  expect(details?.querySelector("pre.code")?.textContent).toBe(
    "/* @name Ocean  @author You */\n:root {\n  --bg: #0d1b2a;\n  --bg-elevated: #14283b;\n" +
      "  --accent: #3fa7d6;\n  --accent-contrast: #04121c;\n}",
  );
});

test("Use switches the app's theme and Reset goes back", async () => {
  const switchTheme = vi.fn(({ slug }: { slug: string }) =>
    slug === "ocean" ? { slug, css: OCEAN.css } : { slug, css: "" },
  );
  mockBackend({ themes: list([MIDNIGHT, OCEAN]), switch_theme: switchTheme });
  const { container } = render(Themes);
  await waitFor(() => expect(card(container, "Ocean")).toBeTruthy());
  await fireEvent.click(within(card(container, "Ocean"), "Use")!);
  await waitFor(() => expect(document.getElementById("active-theme")?.textContent).toBe(OCEAN.css));
  expect(switchTheme).toHaveBeenCalledWith({ slug: "ocean" });
  const ocean = card(container, "Ocean");
  expect(ocean?.classList.contains("active")).toBe(true);
  expect(ocean?.querySelector("span.tag.success")?.textContent).toBe("In use");
  expect(screen.getAllByText("In use")).toHaveLength(1);

  const reset = screen.getByRole("button", { name: "Reset to Midnight felt" }) as HTMLButtonElement;
  expect(reset.disabled).toBe(false);
  await fireEvent.click(reset);
  await waitFor(() => expect(app.activeTheme).toBe("midnight-felt"));
  expect(switchTheme).toHaveBeenLastCalledWith({ slug: "midnight-felt" });
  expect(document.getElementById("active-theme")?.textContent).toBe("");
});

test("upload adds a theme or says why not", async () => {
  const themes = vi.fn(list([MIDNIGHT]));
  let release: () => void = () => {};
  const held = new Promise<void>((r) => (release = r));
  const answers: (() => ThemeMeta | null)[] = [
    () => OCEAN.meta,
    () => {
      throw commandError("theme", "Couldn't add bad.css: themes cannot use @import");
    },
    () => null,
  ];
  const upload = vi.fn(async () => {
    if (upload.mock.calls.length === 1) await held;
    return answers[upload.mock.calls.length - 1]();
  });
  mockBackend({ themes, upload_theme: upload });
  const { container } = render(Themes);
  await waitFor(() => expect(card(container, "Midnight felt")).toBeTruthy());
  const button = screen.getByRole("button", { name: "Upload a theme…" }) as HTMLButtonElement;

  themes.mockImplementation(list([MIDNIGHT, OCEAN]));
  await fireEvent.click(button);
  expect(button.disabled).toBe(true);
  await fireEvent.click(button);
  release();
  await waitFor(() => expect(card(container, "Ocean")).toBeTruthy());
  expect(button.disabled).toBe(false);
  expect(upload).toHaveBeenCalledTimes(1);
  expect(themes).toHaveBeenCalledTimes(2);
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["Added “Ocean”. Choose Use to switch to it.", false]]);

  await fireEvent.click(button);
  await waitFor(() => expect(toasts.list).toHaveLength(2));
  expect(toasts.list[1]).toMatchObject({ message: "Couldn't add bad.css: themes cannot use @import", error: true });

  await fireEvent.click(button);
  await waitFor(() => expect(upload).toHaveBeenCalledTimes(3));
  await waitFor(() => expect(button.disabled).toBe(false));
  expect(toasts.list).toHaveLength(2);
  expect(themes).toHaveBeenCalledTimes(2);
});

test("deleting the theme in use goes back to Midnight felt", async () => {
  setActiveTheme({ slug: "ocean", css: OCEAN.css });
  const deleteTheme = vi.fn(() => ({ slug: "midnight-felt", css: "" }));
  mockBackend({ themes: list([MIDNIGHT, OCEAN]), delete_theme: deleteTheme });
  const { container } = render(Themes);
  await waitFor(() => expect(card(container, "Ocean")).toBeTruthy());
  await fireEvent.click(within(card(container, "Ocean"), "Delete…")!);
  expect(screen.getByText("Delete this theme?")).toBeTruthy();
  expect(within(card(container, "Ocean"), "Keep")).toBeTruthy();
  await fireEvent.click(within(card(container, "Ocean"), "Delete")!);
  await waitFor(() => expect(card(container, "Ocean")).toBeUndefined());
  expect(deleteTheme).toHaveBeenCalledTimes(1);
  expect(deleteTheme).toHaveBeenCalledWith({ slug: "ocean" });
  expect(document.getElementById("active-theme")?.textContent).toBe("");
  expect(app.activeTheme).toBe("midnight-felt");
  expect(card(container, "Midnight felt")?.classList.contains("active")).toBe(true);
  expect(toasts.list.map((t) => [t.message, t.error])).toEqual([["Theme deleted.", false]]);
});

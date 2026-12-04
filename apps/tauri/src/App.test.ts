import { clearMocks } from "@tauri-apps/api/mocks";
import { render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { toasts } from "./lib/toasts.svelte";
import { makeRoster, mockBackend } from "./test/fixtures";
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
  expect(container.querySelector("nav.topnav")).toBeNull();
  await waitFor(() =>
    expect(container.querySelector(".toast.error")?.textContent).toContain("A saved game was unreadable."),
  );
});

import { fireEvent, render } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { error, info, toasts } from "../lib/toasts.svelte";
import Toasts from "./Toasts.svelte";

afterEach(() => {
  toasts.list = [];
});

test("shows toasts and dismisses them", async () => {
  info("Saved.");
  error("Couldn't save.");
  const { container } = render(Toasts);
  expect(container.querySelector(".toasts")?.getAttribute("role")).toBe("status");
  expect(container.querySelectorAll(".toast").length).toBe(2);
  expect(container.querySelectorAll(".toast.error").length).toBe(1);
  expect(container.querySelector(".toast.error .message")?.textContent).toBe("Couldn't save.");
  const dismiss = container.querySelector(".toast.error button[aria-label='Dismiss']") as HTMLButtonElement;
  await fireEvent.click(dismiss);
  expect(container.querySelectorAll(".toast").length).toBe(1);
  expect(container.querySelector(".toast.error")).toBeNull();
});

import { fireEvent, render } from "@testing-library/svelte";
import { expect, test } from "vitest";
import { PREVIEW_DOC } from "../lib/preview";
import { OCEAN } from "../test/fixtures";
import ThemePreview from "./ThemePreview.svelte";

test("gets its theme as text when it loads, and again when it changes", async () => {
  const { container, rerender } = render(ThemePreview, { props: { name: "Ocean", css: OCEAN.css } });
  const frame = container.querySelector("iframe.theme-preview") as HTMLIFrameElement;
  expect(frame.getAttribute("title")).toBe("Preview of Ocean");
  expect(frame.getAttribute("tabindex")).toBe("-1");
  expect(frame.getAttribute("srcdoc")).toBe(PREVIEW_DOC);

  await fireEvent.load(frame);
  expect(frame.contentDocument?.getElementById("theme")?.textContent).toBe(OCEAN.css);

  const pink = ":root { --accent: #c2185b; }";
  await rerender({ css: pink });
  expect(frame.contentDocument?.getElementById("theme")?.textContent).toBe(pink);
});

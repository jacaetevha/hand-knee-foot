import { expect, test } from "vitest";
import { PREVIEW_DOC, applyPreviewTheme } from "./preview";

test("the preview document holds the fonts, the base and no script", () => {
  expect(PREVIEW_DOC).toContain('<style id="theme"></style>');
  expect(PREVIEW_DOC).toContain("Jason &amp; Kim");
  expect(PREVIEW_DOC).toContain("--accent: #d4af37");
  expect(PREVIEW_DOC).toContain("inter-variable");
  expect(PREVIEW_DOC).toContain("playfair-display-variable");
  expect(PREVIEW_DOC).toContain("zoom: 0.6");
  expect(PREVIEW_DOC).not.toContain("<script");
  expect(PREVIEW_DOC).not.toContain("data-css");
});

test("the theme goes in as text", () => {
  const doc = document.implementation.createHTMLDocument("");
  const css = "</style><script>x</script>";
  applyPreviewTheme(doc, css);
  const style = doc.querySelector("head > style#theme");
  expect(style?.textContent).toBe(css);
  expect(doc.querySelectorAll("script").length).toBe(0);
  applyPreviewTheme(doc, ":root { --accent: red; }");
  expect(doc.querySelectorAll("#theme").length).toBe(1);
  expect(doc.getElementById("theme")?.textContent).toBe(":root { --accent: red; }");
});

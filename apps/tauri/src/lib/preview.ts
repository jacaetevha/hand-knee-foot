// The document inside every theme preview `<iframe srcdoc>` (spec §7): the
// bundled fonts, the Midnight felt base and a sample scoreboard.
//
// Unlike the Dioxus `PREVIEW_DOC`, it has no script: a `srcdoc` document
// inherits the app's CSP (`script-src 'self'`), and Tauri only adds hashes
// and nonces to the assets it serves, so an inline script there never runs.
// Instead the parent writes the theme into the preview's `<style id="theme">`
// as text (an about:srcdoc document has the parent's origin, so it can).
// Inline `<style>` is allowed (`style-src 'unsafe-inline'`, and Tauri adds no
// style nonce), and the fonts load from the app's own asset URLs (inside
// `srcdoc`, the base URL is the app's).
//
// The fonts, `base.css` and `preview.html` are our own files, so they are
// concatenated into the markup; theme CSS never is.

import baseCss from "../../../../shared/theme/base.css?raw";
import previewHtml from "../../../../shared/theme/preview.html?raw";
import interUrl from "../../../../shared/theme/fonts/inter-variable.woff2?url";
import playfairUrl from "../../../../shared/theme/fonts/playfair-display-variable.woff2?url";

function face(family: string, url: string): string {
  return (
    `@font-face { font-family: "${family}"; font-style: normal; font-weight: 100 900; ` +
    `font-display: swap; src: url("${url}") format("woff2"); }\n`
  );
}

/** `@font-face` rules for the bundled fonts, at the app's own asset URLs. */
export const FONT_FACES: string = face("Inter", interUrl) + face("Playfair Display", playfairUrl);

/** The document in every theme preview `<iframe srcdoc>`: the fonts, the base,
 *  `html { zoom: 0.6; overflow: hidden; } body { pointer-events: none; }`, an empty
 *  `<style id="theme">`, and `preview.html`'s sample scoreboard. No script. */
export const PREVIEW_DOC: string =
  `<!DOCTYPE html><html><head><meta charset="utf-8">` +
  `<style>${FONT_FACES}</style><style>${baseCss}</style>` +
  `<style>html { zoom: 0.6; overflow: hidden; } body { pointer-events: none; }</style>` +
  `<style id="theme"></style>` +
  `</head><body>${previewHtml}</body></html>`;

/** Put `css` in the preview's `<style id="theme">` (made at the end of `<head>` if
 *  missing) as text, never as markup. */
export function applyPreviewTheme(doc: Document, css: string): void {
  let style = doc.getElementById("theme");
  if (style === null) {
    style = doc.createElement("style");
    style.id = "theme";
    doc.head.appendChild(style);
  }
  style.textContent = css;
}

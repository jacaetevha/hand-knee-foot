// App-wide state: the roster every screen shares, and the active theme.

import { api, errorMessage } from "./api";
import type { Roster } from "./bindings/Roster";
import { error } from "./toasts.svelte";

export const app = $state({
  roster: { players: [] } as Roster,
  activeTheme: "midnight-felt",
  ready: false,
});

export function setRoster(roster: Roster): void {
  app.roster = roster;
}

/**
 * Put the theme CSS in `<style id="active-theme">` at the end of `<head>`,
 * as text (never parsed as markup, spec §7). The element is made here, not
 * in `index.html`: Tauri gives every `<style>` in an asset a CSP nonce,
 * which would then block this one.
 */
export function applyThemeCss(css: string): void {
  let style = document.getElementById("active-theme");
  if (!(style instanceof HTMLStyleElement)) {
    style?.remove();
    style = document.createElement("style");
    style.id = "active-theme";
  }
  // (Re)appending moves it last, so the theme wins over everything before it.
  document.head.appendChild(style);
  style.textContent = css;
}

/** Load what the first screen needs; nothing here is fatal. */
export async function startApp(): Promise<void> {
  try {
    const startup = await api.startup();
    setRoster(startup.roster);
    app.activeTheme = startup.theme.slug;
    applyThemeCss(startup.theme.css);
    for (const notice of startup.notices) error(notice);
  } catch (e) {
    error(errorMessage(e));
  }
  app.ready = true;
}

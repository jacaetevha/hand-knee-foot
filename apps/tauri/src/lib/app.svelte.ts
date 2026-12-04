// App-wide state: the roster every screen shares, and the active theme.

import { api, errorMessage } from "./api";
import type { ActiveTheme } from "./bindings/ActiveTheme";
import type { Roster } from "./bindings/Roster";
import type { RosterChange } from "./bindings/RosterChange";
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

/** Dioxus `AppState::change_roster`: true if saved. A refusal is an error toast,
 *  and the roster is fetched again (the backend may have reloaded a newer one). */
export async function changeRoster(change: RosterChange): Promise<boolean> {
  try {
    setRoster(await api.changeRoster(change));
    return true;
  } catch (e) {
    error(errorMessage(e));
    try {
      setRoster(await api.roster());
    } catch {
      // The toast already explains the refusal.
    }
    return false;
  }
}

/** Make `theme` the active one: `app.activeTheme` and the `<style id="active-theme">` text. */
export function setActiveTheme(theme: ActiveTheme): void {
  app.activeTheme = theme.slug;
  applyThemeCss(theme.css);
}

/** Bumped per `switchTheme` call, so only the latest call's answer counts. */
let switchCalls = 0;
/** Switches are sent one at a time: the backend runs commands on a thread
 *  pool, so two in flight could be saved in the other order, leaving
 *  settings.json on a theme other than the one shown. */
let switchQueue: Promise<unknown> = Promise.resolve();

/** Dioxus `AppState::switch_theme`: true if switched; else `Couldn't switch theme: {message}`.
 *  Latest wins: a reply (or failure) for an older call is ignored (returns
 *  false, no toast, no theme change). */
export async function switchTheme(slug: string): Promise<boolean> {
  const call = ++switchCalls;
  try {
    const send = switchQueue.then(() => api.switchTheme(slug));
    switchQueue = send.catch(() => undefined);
    const theme = await send;
    if (call !== switchCalls) return false;
    setActiveTheme(theme);
    return true;
  } catch (e) {
    if (call === switchCalls) error(`Couldn't switch theme: ${errorMessage(e)}`);
    return false;
  }
}

/** Load what the first screen needs; nothing here is fatal. */
export async function startApp(): Promise<void> {
  try {
    const startup = await api.startup();
    setRoster(startup.roster);
    setActiveTheme(startup.theme);
    for (const notice of startup.notices) error(notice);
  } catch (e) {
    error(errorMessage(e));
  }
  app.ready = true;
}

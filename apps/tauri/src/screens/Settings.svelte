<!-- Settings: the theme and the data folder (Dioxus `screens/settings.rs`, spec §8.10). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorMessage } from "../lib/api";
  import { app, switchTheme } from "../lib/app.svelte";
  import type { SettingsInfo } from "../lib/bindings/SettingsInfo";
  import { href } from "../lib/router.svelte";
  import { error } from "../lib/toasts.svelte";

  const BUILTIN = "midnight-felt";

  let info = $state.raw<SettingsInfo | null>(null);
  // A Reset or an open is on its way: another click is ignored.
  let switching = false;
  let opening = false;

  onMount(async () => {
    try {
      info = await api.settings();
      for (const notice of info.notices) error(notice);
    } catch (e) {
      error(errorMessage(e));
    }
  });

  async function choose(select: HTMLSelectElement): Promise<void> {
    // A failed switch leaves the theme as it was, so the menu shows it again.
    if (!(await switchTheme(select.value))) select.value = app.activeTheme;
  }

  async function reset(): Promise<void> {
    if (switching) return;
    switching = true;
    await switchTheme(BUILTIN);
    switching = false;
  }

  async function openFolder(): Promise<void> {
    if (opening) return;
    opening = true;
    try {
      await api.openDataFolder();
    } catch (e) {
      error(`Couldn't open the folder: ${errorMessage(e)}`);
    } finally {
      opening = false;
    }
  }
</script>

<main class="page">
  <div class="page-header"><h1>Settings</h1></div>

  <section class="card">
    <h2>Theme</h2>
    <div class="row">
      <select aria-label="Theme" value={app.activeTheme} onchange={(e) => choose(e.currentTarget)}>
        {#each info?.themes ?? [] as theme (theme.slug)}
          <option value={theme.slug}>{theme.name}</option>
        {/each}
      </select>
      <button class="ghost" disabled={app.activeTheme === BUILTIN} onclick={reset}>Reset to Midnight felt</button>
      <a class="button ghost" href={href({ name: "themes" })}>Manage themes</a>
    </div>
    <p class="faint">If a theme ever makes the app unreadable, start it with <code>--reset-theme</code>.</p>
  </section>

  <section class="card">
    <h2>Your data</h2>
    <p class="muted">Games, players, rules and themes are plain files in this folder. Back it up or sync it like any other folder.</p>
    <code class="path">{info?.data_dir ?? ""}</code>
    <div class="row">
      <button onclick={openFolder}>Open data folder</button>
    </div>
  </section>

  <section class="card">
    <h2>About</h2>
    <p class="muted">Hand, Knee & Foot scorer, version {info?.version ?? ""}.</p>
  </section>
</main>

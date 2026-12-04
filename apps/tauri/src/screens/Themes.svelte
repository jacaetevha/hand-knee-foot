<!-- Themes: a live preview of each, switch, upload and delete (Dioxus `screens/themes.rs`, spec §7, §8.9). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorMessage } from "../lib/api";
  import { app, setActiveTheme, switchTheme } from "../lib/app.svelte";
  import type { ThemeCard } from "../lib/bindings/ThemeCard";
  import { error, info } from "../lib/toasts.svelte";
  import ThemeTile from "./ThemeTile.svelte";

  const BUILTIN = "midnight-felt";
  // Braces can't be written as Svelte text, so the example lives here.
  const EXAMPLE =
    "/* @name Ocean  @author You */\n:root {\n  --bg: #0d1b2a;\n  --bg-elevated: #14283b;\n" +
    "  --accent: #3fa7d6;\n  --accent-contrast: #04121c;\n}";

  let themes = $state.raw<ThemeCard[]>([]);
  // The theme whose Delete was clicked, waiting for "Delete" / "Keep".
  let confirming = $state<string | null>(null);
  // The system file dialog is open (or its file is being added).
  let uploading = $state(false);
  // A switch or a delete is on its way: further clicks are ignored.
  let switching = false;
  let deleting = false;

  const active = $derived(app.activeTheme);

  async function load(): Promise<void> {
    try {
      const list = await api.themes();
      themes = list.themes;
      for (const notice of list.notices) error(notice);
    } catch (e) {
      error(errorMessage(e));
    }
  }

  onMount(load);

  async function use(slug: string): Promise<void> {
    if (switching) return;
    switching = true;
    await switchTheme(slug);
    switching = false;
  }

  // The dialog is the system's, opened by the backend; it answers with the
  // added theme, `null` if nothing was chosen, or why the file was refused.
  async function upload(): Promise<void> {
    if (uploading) return;
    uploading = true;
    try {
      const meta = await api.uploadTheme();
      if (meta !== null) {
        await load();
        info(`Added “${meta.name}”. Choose Use to switch to it.`);
      }
    } catch (e) {
      // It already says "Couldn't add {file}: …".
      error(errorMessage(e));
    } finally {
      uploading = false;
    }
  }

  async function remove(slug: string): Promise<void> {
    if (deleting) return;
    deleting = true;
    try {
      // The backend switches back to Midnight felt if this one was in use.
      setActiveTheme(await api.deleteTheme(slug));
      themes = themes.filter((t) => t.meta.slug !== slug);
      info("Theme deleted.");
    } catch (e) {
      error(`Couldn't delete the theme: ${errorMessage(e)}`);
    } finally {
      deleting = false;
      confirming = null;
    }
  }
</script>

<main class="page">
  <div class="page-header">
    <h1>Themes</h1>
    <div class="row">
      <button class="ghost" disabled={active === BUILTIN} onclick={() => use(BUILTIN)}>Reset to Midnight felt</button>
      <!-- Dioxus wraps a file input in a label; here the backend opens the system's file dialog. -->
      <button class="primary" disabled={uploading} onclick={upload}>Upload a theme…</button>
    </div>
  </div>
  <div class="grid themes">
    {#each themes as card (card.meta.slug)}
      <ThemeTile
        {card}
        active={card.meta.slug === active}
        confirming={confirming === card.meta.slug}
        onUse={use}
        onDelete={(slug) => {
          if (confirming === slug) void remove(slug);
          else confirming = slug;
        }}
        onKeep={() => (confirming = null)}
      />
    {/each}
  </div>
  <details class="card">
    <summary>Make your own theme</summary>
    <p class="muted">A theme is a CSS file that changes Midnight felt's design tokens. Anything it leaves out keeps its Midnight felt value. Themes can't load anything from the internet: use data: URLs for images and fonts.</p>
    <pre class="code">{EXAMPLE}</pre>
  </details>
</main>

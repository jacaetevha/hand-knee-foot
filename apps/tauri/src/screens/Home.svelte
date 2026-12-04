<!-- Home: Resume card, New Game and the section tiles (Dioxus `screens/home.rs`, spec §8.1). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorMessage } from "../lib/api";
  import type { GameView } from "../lib/bindings/GameView";
  import { points } from "../lib/format";
  import { NAV_LINKS, href } from "../lib/router.svelte";
  import { error } from "../lib/toasts.svelte";

  const CARDS =
    "┌─────┐┌─────┐┌─────┐\n│A    ││K    ││Q    │\n│  ♠  ││  ♥  ││  ♣  │\n│    A││    K││    Q│\n└─────┘└─────┘└─────┘";

  let resume = $state<GameView | null>(null);

  onMount(async () => {
    try {
      const home = await api.home();
      resume = home.resume;
      for (const notice of home.notices) error(notice);
    } catch (e) {
      error(errorMessage(e));
    }
  });

  function label(view: GameView, team: string): string {
    return view.teams.find((t) => t.id === team)?.label ?? "";
  }
</script>

<main class="page">
  <section class="home-hero">
    <pre class="ascii" aria-hidden="true">{CARDS}</pre>
    <h1>Hand, Knee &amp; Foot</h1>
    <p class="muted">Score Hand &amp; Foot and Hand, Knee &amp; Foot without the scratch pad.</p>
  </section>
  <div class="columns">
    {#if resume}
      <div class="card hero">
        <div class="card-title">
          <h2>Resume</h2>
          <span class="tag">{resume.progress}</span>
        </div>
        <p class="muted">{resume.rules_name}</p>
        <div class="stack">
          {#each resume.standings as standing (standing.team)}
            <div class="stepper-row">
              <span>{label(resume, standing.team)}</span>
              <strong class="num">{points(standing.total)}</strong>
            </div>
          {/each}
        </div>
        <div class="row">
          <a class="button primary big" href={href({ name: "scoreboard", id: resume.id })}>Resume</a>
        </div>
      </div>
    {/if}
    <div class="card">
      <h2>New game</h2>
      <p class="muted">Pick the rules, seat the players, and deal.</p>
      <div class="row">
        <a class="button primary big" href={href({ name: "new_game" })}>New game</a>
      </div>
    </div>
  </div>
  <nav class="row nav-tiles" aria-label="More">
    {#each NAV_LINKS as link (link.label)}
      <a class="button" href={href(link.route)}>{link.label}</a>
    {/each}
  </nav>
</main>

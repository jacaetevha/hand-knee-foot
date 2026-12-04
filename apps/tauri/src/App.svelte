<!-- The shell around every screen (Dioxus `app.rs` `Shell`). -->
<script lang="ts">
  import { onMount } from "svelte";
  import Brand from "./components/Brand.svelte";
  import NotFound from "./components/NotFound.svelte";
  import Toasts from "./components/Toasts.svelte";
  import { startApp } from "./lib/app.svelte";
  import { NAV_LINKS, href, isEditing, router, startRouter } from "./lib/router.svelte";
  import History from "./screens/History.svelte";
  import Home from "./screens/Home.svelte";
  import NewGame from "./screens/NewGame.svelte";
  import Players from "./screens/Players.svelte";
  import RoundSummary from "./screens/RoundSummary.svelte";
  import RuleEditor from "./screens/RuleEditor.svelte";
  import Rules from "./screens/Rules.svelte";
  import ScoreRound from "./screens/ScoreRound.svelte";
  import Scoreboard from "./screens/Scoreboard.svelte";
  import Settings from "./screens/Settings.svelte";
  import Themes from "./screens/Themes.svelte";

  onMount(() => {
    const stop = startRouter();
    void startApp();
    return stop;
  });

  // Editing screens have their own Cancel, which asks before discarding;
  // a link there would drop the edits in one click.
  const editing = $derived(isEditing(router.route));
</script>

<div class="app">
  <header class="topbar">
    {#if editing}
      <span class="brand"><Brand /></span>
    {:else}
      <a class="brand" href={href({ name: "home" })}><Brand /></a>
    {/if}
    <div class="spacer"></div>
    {#if !editing}
      <nav class="topnav" aria-label="Main">
        {#each NAV_LINKS as link (link.label)}
          <a href={href(link.route)} class:active={href(router.route) === href(link.route)}>{link.label}</a>
        {/each}
      </nav>
    {/if}
  </header>
  <!-- Each route mounts fresh, so a game screen loads once per visit (spec §10). -->
  {#key href(router.route)}
    {@const route = router.route}
    {#if route.name === "home"}
      <Home />
    {:else if route.name === "new_game"}
      <NewGame />
    {:else if route.name === "scoreboard"}
      <Scoreboard id={route.id} />
    {:else if route.name === "score_round"}
      <ScoreRound id={route.id} index={route.index} />
    {:else if route.name === "round_summary"}
      <RoundSummary id={route.id} index={route.index} />
    {:else if route.name === "history"}
      <History />
    {:else if route.name === "players"}
      <Players />
    {:else if route.name === "rules"}
      <Rules />
    {:else if route.name === "rule_editor"}
      <RuleEditor id={route.id} />
    {:else if route.name === "themes"}
      <Themes />
    {:else if route.name === "settings"}
      <Settings />
    {:else}
      <NotFound />
    {/if}
  {/key}
  <Toasts />
</div>

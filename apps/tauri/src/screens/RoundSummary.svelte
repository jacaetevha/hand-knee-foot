<!--
  Round summary: animated round scores and new standings → Continue, the
  optional-round prompt, or the winner (Dioxus `screens/round_summary.rs`, spec §8.5).
-->
<script lang="ts">
  import { onMount } from "svelte";
  import ConflictResolver from "../components/ConflictResolver.svelte";
  import LoadFailed from "../components/LoadFailed.svelte";
  import type { GameId } from "../lib/bindings/GameId";
  import type { GameView } from "../lib/bindings/GameView";
  import { signed } from "../lib/format";
  import { GameHandle } from "../lib/game.svelte";
  import { href } from "../lib/router.svelte";
  import Standings from "./Standings.svelte";

  let { id, index }: { id: GameId; index: number } = $props();

  const TROPHY = [
    "   ___________",
    "  '._==_==_=_.'",
    "  .-\\:      /-.",
    " | (|:.     |) |",
    "  '-|:.     |-'",
    "    \\::.    /",
    "     '::. .'",
    "       ) (",
    "     _.' '._",
    '    `"""""""`',
  ].join("\n");

  // The route mounts this screen afresh for each game, so `id` never changes here.
  // svelte-ignore state_referenced_locally
  const handle = new GameHandle(id);

  onMount(() => {
    void handle.load();
  });

  /** Round `index`'s scores, highest first (ties keep team order). */
  function roundScores(view: GameView): { team: string; name: string; total: number }[] {
    const round = view.rounds[index] ?? [];
    return view.teams
      .map((t, i) => ({ team: t.id, name: t.label, total: round[i] ?? 0 }))
      .sort((a, b) => b.total - a.total);
  }

  function headline(view: GameView): string {
    const winners = view.winners.flatMap((id) => view.teams.find((t) => t.id === id)?.label ?? []);
    return winners.length === 1 ? `Winner: ${winners[0]}` : `It's a tie: ${winners.join(" and ")}`;
  }

  function finish(): void {
    void handle.apply({ kind: "finish" });
  }
</script>

{#if handle.error !== null}
  <LoadFailed message={handle.error} />
{:else if handle.game === null || handle.view === null}
  <main class="page"></main>
{:else if index >= handle.game.rounds.length}
  <LoadFailed message="Round {index + 1} hasn't been played yet." />
{:else}
  {@const view = handle.view}
  {@const phase = view.phase}
  <main class="page">
    {#if view.finished}
      <section class="card hero winner reveal">
        <pre class="ascii" aria-hidden="true">{TROPHY}</pre>
        <h1>{headline(view)}</h1>
        <p class="muted">{view.rules_name} · {handle.game.rounds.length} rounds</p>
      </section>
    {/if}
    <div class="page-header">
      <h2>Round {index + 1}</h2>
    </div>
    <div class="grid">
      {#each roundScores(view) as row (row.team)}
        <div class="card reveal">
          <span class="muted">{row.name}</span>
          <span class={row.total < 0 ? "round-total num neg" : "round-total num"}>{signed(row.total)}</span>
        </div>
      {/each}
    </div>
    <h3>Standings</h3>
    <Standings {view} animate />
    <div class="row">
      {#if phase.kind === "needs_round"}
        <a class="button primary big" href={href({ name: "score_round", id, index: phase.index })}
          >Score round {phase.index + 1}</a
        >
        <a class="button" href={href({ name: "scoreboard", id })}>Scoreboard</a>
      {:else if phase.kind === "optional_round"}
        <p class="muted">The required rounds are done. Play the optional round {phase.index + 1}?</p>
        <a class="button primary big" href={href({ name: "score_round", id, index: phase.index })}
          >Play round {phase.index + 1}</a
        >
        <button class="big" onclick={finish}>Finish the game</button>
      {:else}
        <a class="button primary big" href={href({ name: "new_game" })}>New game</a>
        <a class="button" href={href({ name: "scoreboard", id })}>Scoreboard</a>
        <a class="button" href={href({ name: "home" })}>Home</a>
      {/if}
    </div>
    <ConflictResolver {handle} onResolved={() => {}} />
  </main>
{/if}

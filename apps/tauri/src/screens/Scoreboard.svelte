<!-- Scoreboard: standings, round grid, next round, finish (Dioxus `screens/scoreboard.rs`, spec §8.3). -->
<script lang="ts">
  import { onMount } from "svelte";
  import ConflictResolver from "../components/ConflictResolver.svelte";
  import LoadFailed from "../components/LoadFailed.svelte";
  import type { GameId } from "../lib/bindings/GameId";
  import { points, signed } from "../lib/format";
  import { GameHandle } from "../lib/game.svelte";
  import { href, navigate } from "../lib/router.svelte";
  import Standings from "./Standings.svelte";

  let { id }: { id: GameId } = $props();

  // The route mounts this screen afresh for each game, so `id` never changes here.
  // svelte-ignore state_referenced_locally
  const handle = new GameHandle(id);
  let confirmFinish = $state(false);

  onMount(() => {
    void handle.load();
  });

  function lastRound(): number {
    return Math.max((handle.game?.rounds.length ?? 0) - 1, 0);
  }

  async function finish(): Promise<void> {
    confirmFinish = false;
    if (await handle.apply({ kind: "finish" })) {
      // Finishing early still ends on the winner screen (spec §8.5).
      navigate({ name: "round_summary", id, index: lastRound() });
    }
  }

  // "Overwrite with mine" after a Finish conflict still ends on the winner screen.
  function resolved(mine: boolean): void {
    if (mine && handle.view?.finished) navigate({ name: "round_summary", id, index: lastRound() });
  }
</script>

{#if handle.error !== null}
  <LoadFailed message={handle.error} />
{:else if handle.game === null || handle.view === null}
  <main class="page"></main>
{:else}
  {@const view = handle.view}
  {@const phase = view.phase}
  <main class="page">
    <div class="page-header">
      <div class="stack">
        <h1>{view.rules_name}</h1>
        <div class="meta-strip">
          <strong>{view.progress}</strong>
          {#if view.meld_minimum !== null}
            <span>Meld minimum <strong>{points(view.meld_minimum)}</strong></span>
          {/if}
        </div>
      </div>
      <div class="row">
        {#if phase.kind === "needs_round"}
          <a class="button primary big" href={href({ name: "score_round", id, index: phase.index })}
            >Score round {phase.index + 1}</a
          >
        {:else if phase.kind === "optional_round"}
          <a class="button primary big" href={href({ name: "score_round", id, index: phase.index })}
            >Play round {phase.index + 1} (optional)</a
          >
        {:else}
          <span class="tag success">Finished</span>
        {/if}
        {#if phase.kind !== "finished" && view.rounds.length > 0}
          {#if confirmFinish}
            <span class="muted">Finish now?</span>
            <button class="danger" onclick={finish}>Yes, finish</button>
            <button onclick={() => (confirmFinish = false)}>Keep playing</button>
          {:else}
            <button onclick={() => (confirmFinish = true)}>Finish game</button>
          {/if}
        {/if}
      </div>
    </div>
    <Standings {view} />
    {#if view.rounds.length > 0}
      <section class="card">
        <div class="card-title">
          <h3>Rounds</h3>
          <span class="faint">Click a round to fix it.</span>
        </div>
        <table class="rounds">
          <thead>
            <tr>
              <th>Round</th>
              {#each view.teams as team (team.id)}
                <th>{team.label}</th>
              {/each}
            </tr>
          </thead>
          <tbody>
            {#each view.rounds as round, index (index)}
              <!-- The row is a click target for the mouse; its first cell's link is the keyboard's way in. -->
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
              <tr title="Edit round {index + 1}" onclick={() => navigate({ name: "score_round", id, index })}>
                <!-- It stops the click so the row doesn't navigate twice. -->
                <td
                  ><a href={href({ name: "score_round", id, index })} onclick={(e) => e.stopPropagation()}
                    >Round {index + 1}</a
                  ></td
                >
                {#each view.teams as team, t (team.id)}
                  {@const total = round[t] ?? 0}
                  <td class={total < 0 ? "neg" : ""}>{signed(total)}</td>
                {/each}
              </tr>
            {/each}
          </tbody>
          <tfoot>
            <tr>
              <td>Total</td>
              {#each view.teams as team, t (team.id)}
                <td>{points(view.totals[t] ?? 0)}</td>
              {/each}
            </tr>
          </tfoot>
        </table>
      </section>
    {/if}
    <ConflictResolver {handle} onResolved={resolved} />
  </main>
{/if}

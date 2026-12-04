<!-- History: every saved game, newest first; open or delete (Dioxus `screens/history.rs`, spec §8.6). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorMessage } from "../lib/api";
  import type { GameId } from "../lib/bindings/GameId";
  import type { HistoryRow } from "../lib/bindings/HistoryRow";
  import { href } from "../lib/router.svelte";
  import { error, info } from "../lib/toasts.svelte";

  let rows = $state<HistoryRow[]>([]);
  let loaded = $state(false);
  // The game whose Delete was clicked, waiting for "Delete" / "Keep".
  let confirming = $state<GameId | null>(null);
  // A delete is on its way: a second click on Delete is ignored.
  let deleting = $state(false);

  onMount(async () => {
    try {
      const list = await api.history();
      rows = list.rows;
      for (const notice of list.notices) error(notice);
    } catch (e) {
      error(errorMessage(e));
    }
    loaded = true;
  });

  async function remove(id: GameId): Promise<void> {
    if (deleting) return;
    deleting = true;
    try {
      await api.deleteGame(id);
      rows = rows.filter((r) => r.id !== id);
      info("Game deleted.");
    } catch (e) {
      error(`Couldn't delete the game: ${errorMessage(e)}`);
    } finally {
      deleting = false;
      confirming = null;
    }
  }
</script>

<main class="page">
  <div class="page-header">
    <h1>History</h1>
    <a class="button primary" href={href({ name: "new_game" })}>New game</a>
  </div>
  {#if loaded && rows.length === 0}
    <div class="card">
      <h2>No games yet</h2>
      <p class="muted">Finished and in-progress games show up here.</p>
    </div>
  {/if}
  {#each rows as row (row.id)}
    <div class="card history-row">
      <div class="card-title">
        <div>
          <h3>{row.rules}</h3>
          <span class="muted">{row.date}</span>
        </div>
        <span class={row.finished ? "tag success" : "tag"}>{row.status}</span>
      </div>
      <div class="history-teams">
        {#each row.teams as team, i (i)}
          <span class={team.winner ? "winner-name" : ""}
            >{#if team.winner}{"🏆 "}{/if}{team.name} <strong class="num">{team.total}</strong></span
          >
        {/each}
      </div>
      <div class="row">
        <a class="button primary" href={href({ name: "scoreboard", id: row.id })}>{row.finished ? "View" : "Resume"}</a>
        {#if confirming === row.id}
          <span class="error">Delete this game for good?</span>
          <button class="danger" onclick={() => remove(row.id)}>Delete</button>
          <button class="ghost" onclick={() => (confirming = null)}>Keep</button>
        {:else}
          <button class="ghost" onclick={() => (confirming = row.id)}>Delete…</button>
        {/if}
      </div>
    </div>
  {/each}
</main>

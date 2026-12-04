<!-- Players & Stats: the roster and the stats table (Dioxus `screens/players.rs`, spec §6, §8.7). -->
<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import { app, changeRoster } from "../lib/app.svelte";
  import type { Player } from "../lib/bindings/Player";
  import type { PlayerId } from "../lib/bindings/PlayerId";
  import type { RosterChange } from "../lib/bindings/RosterChange";
  import type { StatsTable } from "../lib/bindings/StatsTable";
  import { error } from "../lib/toasts.svelte";

  let newName = $state("");
  // The player being renamed, and the name typed so far.
  let renaming = $state<{ id: PlayerId; name: string } | null>(null);
  let rulesFilter = $state("");
  // A roster change is on its way: Add, Save, Archive and Restore wait for it.
  let pending = $state(false);
  let stats = $state<StatsTable>({ rows: [], rules_played: [], notices: [] });

  /** By lower-cased name, compared as Dioxus does (code points, not locale). */
  function byName(players: Player[]): Player[] {
    const key = (p: Player) => p.name.toLowerCase();
    return [...players].sort((a, b) => (key(a) < key(b) ? -1 : key(a) > key(b) ? 1 : 0));
  }

  const active = $derived(byName(app.roster.players.filter((p) => !p.archived)));
  const archived = $derived(byName(app.roster.players.filter((p) => p.archived)));

  // Stats follow the filter and the roster (names, archived); the latest answer wins.
  let asked = 0;
  $effect(() => {
    const filter = rulesFilter;
    void app.roster;
    const call = ++asked;
    api.stats(filter || null).then(
      (table) => {
        if (call !== asked) return;
        stats = table;
        for (const notice of table.notices) error(notice);
      },
      (e) => {
        if (call === asked) error(errorMessage(e));
      },
    );
  });

  async function change(edit: RosterChange): Promise<boolean> {
    if (pending) return false;
    pending = true;
    try {
      return await changeRoster(edit);
    } finally {
      pending = false;
    }
  }

  async function add(): Promise<void> {
    const name = newName.trim();
    if (name === "") return;
    if (await change({ kind: "add", name })) newName = "";
  }

  async function saveRename(): Promise<void> {
    if (renaming === null) return;
    const { id, name } = renaming;
    if (await change({ kind: "rename", id, name })) renaming = null;
  }
</script>

<main class="page">
  <div class="page-header"><h1>Players &amp; Stats</h1></div>

  <section class="card">
    <h2>Players</h2>
    <form
      class="row"
      onsubmit={(e) => {
        e.preventDefault();
        void add();
      }}
    >
      <input aria-label="New player's name" placeholder="New player's name" bind:value={newName} />
      <button class="primary" type="submit" disabled={newName.trim() === "" || pending}>Add player</button>
    </form>
    {#if active.length === 0}
      <p class="muted">No players yet. Add them here or while starting a game.</p>
    {/if}
    <div class="stack">
      {#each active as player (player.id)}
        <div class="stepper-row player-row">
          {#if renaming !== null && renaming.id === player.id}
            <form
              class="row"
              onsubmit={(e) => {
                e.preventDefault();
                void saveRename();
              }}
            >
              <input aria-label="New name for {player.name}" bind:value={renaming.name} />
              <button class="primary" type="submit">Save</button>
              <button class="ghost" type="button" onclick={() => (renaming = null)}>Cancel</button>
            </form>
          {:else}
            <span>{player.name}</span>
            <div class="row">
              <button class="ghost" onclick={() => (renaming = { id: player.id, name: player.name })}>Rename</button>
              <button
                class="ghost"
                title="Hide from new games; stats and history keep them"
                onclick={() => change({ kind: "set_archived", id: player.id, archived: true })}>Archive</button
              >
            </div>
          {/if}
        </div>
      {/each}
    </div>
    {#if archived.length > 0}
      <details>
        <summary class="muted">Archived players ({archived.length})</summary>
        <div class="stack">
          {#each archived as player (player.id)}
            <div class="stepper-row player-row">
              <span class="muted">{player.name}</span>
              <button class="ghost" onclick={() => change({ kind: "set_archived", id: player.id, archived: false })}
                >Restore</button
              >
            </div>
          {/each}
        </div>
      </details>
    {/if}
  </section>

  <section class="card">
    <div class="card-title">
      <h2>Stats</h2>
      <select aria-label="Rules" bind:value={rulesFilter}>
        <option value="">All rules</option>
        {#each stats.rules_played as name (name)}
          <option value={name}>{name}</option>
        {/each}
      </select>
    </div>
    {#if stats.rows.length === 0}
      <p class="muted">Stats appear once a game is finished.</p>
    {:else}
      <div class="table-scroll">
        <table class="stats">
          <thead>
            <tr>
              <th>Player</th>
              <th>Games</th>
              <th>Wins</th>
              <th>Win rate</th>
              <th title="Average points per round">Avg round</th>
              <th>Books / game</th>
              <th>Went out</th>
              <th>Down first</th>
            </tr>
          </thead>
          <tbody>
            {#each stats.rows as row (row.player)}
              <tr>
                <td>{row.name}{#if row.archived}<span class="faint">{" (archived)"}</span>{/if}</td>
                <td>{row.games}</td>
                <td>{row.wins}</td>
                <td>{row.win_rate}</td>
                <td>{row.avg_round}</td>
                <td>{row.books_per_game}</td>
                <td>{row.went_out}</td>
                <td>{row.went_down_first}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </section>
</main>

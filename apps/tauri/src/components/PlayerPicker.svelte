<!-- A seat: type-ahead over the roster, or add a new player on the spot. -->
<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import { app, setRoster } from "../lib/app.svelte";
  import type { PlayerId } from "../lib/bindings/PlayerId";
  import { activePlayers, findActiveByName, playerName, searchPlayers } from "../lib/players";
  import { error } from "../lib/toasts.svelte";

  let {
    label,
    selected,
    taken,
    onSelect,
  }: {
    label: string;
    selected: PlayerId | null;
    /** Players already seated elsewhere (hidden from suggestions). */
    taken: PlayerId[];
    onSelect: (id: PlayerId | null) => void;
  } = $props();

  let query = $state("");

  const text = $derived(query.trim());
  const matches = $derived(
    (text === "" ? activePlayers(app.roster) : searchPlayers(app.roster, text))
      .filter((p) => !taken.includes(p.id))
      .slice(0, 6),
  );
  const exactPlayer = $derived(findActiveByName(app.roster, text));
  // An exact name match that is free to seat.
  const exact = $derived(exactPlayer && !taken.includes(exactPlayer.id) ? exactPlayer.id : null);
  const firstMatch = $derived(text === "" ? null : (exact ?? matches[0]?.id ?? null));

  function pick(id: PlayerId): void {
    query = "";
    onSelect(id);
  }

  async function add(name: string): Promise<void> {
    try {
      const added = await api.findOrAddPlayer(name);
      setRoster(added.roster);
      pick(added.id);
    } catch (e) {
      error(errorMessage(e));
    }
  }

  // Enter takes the first suggestion; it only creates a player when nothing
  // matches (a typo shouldn't add "Jas" for good).
  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== "Enter" || text === "") return;
    if (firstMatch !== null) pick(firstMatch);
    else void add(text);
  }
</script>

{#if selected !== null}
  <div class="row">
    <span class="tag">{playerName(app.roster, selected)}</span>
    <button class="ghost" aria-label="Clear {label}" onclick={() => onSelect(null)}>✕</button>
  </div>
{:else}
  <div class="stack">
    <input placeholder="{label}: type a name" aria-label={label} bind:value={query} {onkeydown} />
    <div class="chips">
      {#each matches as player (player.id)}
        <button class="chip" onclick={() => pick(player.id)}>{player.name}</button>
      {/each}
      {#if text !== "" && exactPlayer === undefined}
        <button class="chip selected" onclick={() => add(text)}>＋ Add “{text}”</button>
      {/if}
    </div>
  </div>
{/if}

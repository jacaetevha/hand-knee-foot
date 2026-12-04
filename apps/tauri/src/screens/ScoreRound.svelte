<!--
  Score Round: one column per team (Dioxus `screens/score_round.rs`, spec §8.4).
  The draft lives here; the core scores and validates every change through
  `preview_round`, and Save stays disabled until the latest preview is clean.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import ConflictResolver from "../components/ConflictResolver.svelte";
  import LoadFailed from "../components/LoadFailed.svelte";
  import { api, errorMessage } from "../lib/api";
  import type { GameId } from "../lib/bindings/GameId";
  import type { RoundEntry } from "../lib/bindings/RoundEntry";
  import type { RoundPreview } from "../lib/bindings/RoundPreview";
  import { points } from "../lib/format";
  import { GameHandle } from "../lib/game.svelte";
  import { fromEntries, issuesFor, newDraft, roundChange } from "../lib/roundDraft";
  import { href, navigate } from "../lib/router.svelte";
  import { error, info } from "../lib/toasts.svelte";
  import TeamColumn from "./TeamColumn.svelte";

  let { id, index }: { id: GameId; index: number } = $props();

  // The route mounts this screen afresh for each round, so `id` never changes here.
  // svelte-ignore state_referenced_locally
  const handle = new GameHandle(id);

  let entries = $state<RoundEntry[]>([]);
  // Set once, when the game first loads (Dioxus `use_hook`): what the form
  // started as (to warn before Cancel throws changes away), and whether we
  // opened it to record a new round (vs. edit an old one).
  let started = $state(false);
  let initialJson = "";
  let openedNew = false;
  let confirmCancel = $state(false);
  // Ignore clicks while a save is on its way.
  let saving = false;

  // The latest preview, and which request it answered: Save waits for the
  // answer to the latest change.
  let preview = $state.raw<RoundPreview | null>(null);
  let asked = $state(0);
  let answered = $state(0);
  let requests = 0;

  onMount(async () => {
    await handle.load();
    const game = handle.game;
    if (game === null) return;
    const teams = game.teams.map((t) => t.id);
    const round = game.rounds[index];
    entries = round ? fromEntries(teams, round.entries) : newDraft(teams);
    initialJson = JSON.stringify(entries);
    openedNew = index >= game.rounds.length;
    started = true;
  });

  const editing = $derived(handle.game !== null && index < handle.game.rounds.length);
  const scorable = $derived(
    handle.game !== null && handle.view !== null && (editing || (index === handle.game.rounds.length && !handle.view.finished)),
  );

  $effect(() => {
    const game = handle.game;
    if (!started || !scorable || game === null) return;
    const draft = $state.snapshot(entries);
    const n = ++requests;
    asked = n;
    api.previewRound($state.snapshot(game.rules), game.teams.map((t) => t.id), draft).then(
      (answer) => {
        if (n === requests) {
          preview = answer;
          answered = n;
        }
      },
      (e) => {
        if (n === requests) error(errorMessage(e));
      },
    );
  });

  const issues = $derived(preview?.issues ?? []);
  const general = $derived(issues.filter((i) => i.team === null));
  const canSave = $derived(preview !== null && answered === asked && preview.issues.length === 0);
  const dirty = $derived(started && JSON.stringify(entries) !== initialJson);

  function update(change: (entries: RoundEntry[]) => RoundEntry[]): void {
    entries = change($state.snapshot(entries));
  }

  function afterSave(): void {
    if (openedNew) navigate({ name: "round_summary", id, index });
    else navigate({ name: "scoreboard", id });
  }

  async function save(): Promise<void> {
    const game = handle.game;
    if (game === null || saving) return;
    saving = true;
    // Record vs. edit is decided from the game as it is now, not as it was
    // when the screen opened: after a reload, saving edits round `index`
    // instead of adding another round.
    const saved = await handle.apply(roundChange($state.snapshot(game), index, $state.snapshot(entries)));
    saving = false;
    if (saved) afterSave();
  }

  // "Reload theirs" keeps what was typed here, unless the round we were
  // recording now exists (someone else recorded it): then saving would
  // overwrite their round, so go back to the scoreboard instead.
  function reloaded(): void {
    const taken = handle.game === null || (openedNew && index < handle.game.rounds.length);
    if (taken) {
      error(`Round ${index + 1} was recorded somewhere else, so your entries weren't saved.`);
      navigate({ name: "scoreboard", id });
    } else if (openedNew) {
      info("Your entries are still here. Save again to keep them.");
    } else {
      error(
        `Round ${index + 1} may have been changed elsewhere too. Your entries are still here; saving replaces their version.`,
      );
    }
  }

  function cancel(): void {
    if (dirty) confirmCancel = true;
    else navigate({ name: "scoreboard", id });
  }
</script>

{#if handle.error !== null}
  <LoadFailed message={handle.error} />
{:else if handle.game === null || handle.view === null || !started}
  <main class="page"></main>
{:else if !scorable}
  <main class="page">
    <div class="card">
      <h2>Round {index + 1} can't be scored</h2>
      <p class="muted">It isn't the next round of this game.</p>
      <a class="button primary" href={href({ name: "scoreboard", id })}>Back to the scoreboard</a>
    </div>
  </main>
{:else}
  {@const game = handle.game}
  {@const view = handle.view}
  {@const rules = game.rules}
  {@const roundRule = rules.rounds[index]}
  <main class="page">
    <div class="page-header sticky">
      <div class="stack">
        <h1>{editing ? `Edit round ${index + 1}` : `Score round ${index + 1}`}</h1>
        <div class="meta-strip">
          <span>{rules.name}</span>
          {#if roundRule}
            <span>Meld minimum <strong>{points(roundRule.meld_minimum)}</strong></span>
            {#if roundRule.optional}
              <span class="tag">Optional round</span>
            {/if}
          {/if}
        </div>
      </div>
      <div class="row spread">
        {#if confirmCancel}
          <span class="muted">Discard this round's entries?</span>
          <button class="danger" onclick={() => navigate({ name: "scoreboard", id })}>Discard</button>
          <button onclick={() => (confirmCancel = false)}>Keep editing</button>
        {:else}
          <button class="ghost" onclick={cancel}>Cancel</button>
        {/if}
        <button class="primary big" disabled={!canSave} onclick={save}>Save round</button>
      </div>
    </div>
    {#if rules.notes !== ""}
      <p class="muted">{rules.notes}</p>
    {/if}
    <div class="columns">
      {#each game.teams as team, t (team.id)}
        {@const entry = entries[t]}
        {#if entry}
          <TeamColumn
            name={view.teams[t]?.label ?? team.name}
            {entry}
            preview={preview?.teams[t] ?? null}
            issues={issuesFor(issues, team.id)}
            {rules}
            onChange={update}
          />
        {/if}
      {/each}
    </div>
    {#if general.length > 0}
      <ul class="issues">
        {#each general as issue, i (i)}
          <li>{issue.message}</li>
        {/each}
      </ul>
    {/if}
    <ConflictResolver {handle} onResolved={(mine) => (mine ? afterSave() : reloaded())} />
  </main>
{/if}

<!-- New Game: rule set → team layout → seats → Start (Dioxus `screens/new_game.rs`, spec §8.2). -->
<script lang="ts">
  import { onMount } from "svelte";
  import PlayerPicker from "../components/PlayerPicker.svelte";
  import Stepper from "../components/Stepper.svelte";
  import { api, errorMessage } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import type { RuleSet } from "../lib/bindings/RuleSet";
  import { href, navigate } from "../lib/router.svelte";
  import { LAYOUTS, MAX_PER_TEAM, MAX_TEAMS, NewGameDraft } from "../lib/setup.svelte";
  import { error } from "../lib/toasts.svelte";

  let presets = $state.raw<RuleSet[]>([]);
  const draft = new NewGameDraft(2, 2);
  // Set on the first click so a double click can't create two games.
  let starting = $state(false);

  onMount(async () => {
    try {
      const listed = await api.listPresets();
      presets = listed.presets;
      draft.preset = listed.presets[0]?.id ?? null;
      for (const notice of listed.notices) error(notice);
    } catch (e) {
      error(errorMessage(e));
    }
  });

  const layout = $derived(draft.layout());
  const individuals = $derived(draft.individuals());
  const problems = $derived(draft.problems());
  const ready = $derived(problems.length === 0 && !starting);
  const seated = $derived([...draft.seated()]);
  const teamCount = $derived(draft.teams.length);

  async function start(): Promise<void> {
    if (starting) return;
    starting = true;
    const rules = presets.find((p) => p.id === draft.preset);
    if (rules === undefined) {
      starting = false;
      return;
    }
    const teams = draft.buildTeams($state.snapshot(app.roster));
    if (typeof teams === "string") {
      starting = false;
      error(teams);
      return;
    }
    try {
      const loaded = await api.startGame($state.snapshot(rules), $state.snapshot(teams));
      navigate({ name: "scoreboard", id: loaded.value.id });
    } catch (e) {
      starting = false;
      error(errorMessage(e));
    }
  }
</script>

<main class="page">
  <div class="page-header">
    <h1>New game</h1>
    <a class="button ghost" href={href({ name: "home" })}>Cancel</a>
  </div>

  <section class="card">
    <h3>1. Rules</h3>
    <div class="row">
      {#each presets as preset (preset.id)}
        <button class={draft.preset === preset.id ? "selected" : ""} onclick={() => (draft.preset = preset.id)}
          >{preset.name}</button
        >
      {/each}
    </div>
  </section>

  <section class="card">
    <h3>2. Teams</h3>
    <div class="row">
      {#each LAYOUTS as [label, teams, perTeam] (label)}
        <button
          class={layout !== null && layout[0] === teams && layout[1] === perTeam ? "selected" : ""}
          onclick={() => draft.setLayout(teams, perTeam)}>{label}</button
        >
      {/each}
    </div>
    <div class="row">
      <button disabled={teamCount >= MAX_TEAMS} onclick={() => draft.addTeam()}
        >{individuals ? "＋ Add a player" : "＋ Add a team"}</button
      >
      <span class="faint">Change a team's size below for uneven teams.</span>
    </div>
  </section>

  <section class="card">
    <h3>3. Players</h3>
    <p class="muted">Type to find someone, or add a new player right here.</p>
    <div class="columns">
      {#each draft.teams as team, teamIndex (team.key)}
        <div class="stack">
          <div class="stepper-row">
            <input
              aria-label="Team {teamIndex + 1} name"
              placeholder={draft.teamName(teamIndex, app.roster)}
              value={team.name}
              oninput={(e) => (draft.teams[teamIndex].name = e.currentTarget.value)}
            />
            {#if teamCount > 2}
              <button class="ghost" aria-label="Remove team {teamIndex + 1}" onclick={() => draft.removeTeam(teamIndex)}
                >✕</button
              >
            {/if}
          </div>
          <div class="stepper-row">
            <span class="muted">Players</span>
            <Stepper
              value={team.seats.length}
              min={1}
              max={MAX_PER_TEAM}
              label="players on team {teamIndex + 1}"
              onChange={(n) => draft.setSeats(teamIndex, n)}
            />
          </div>
          {#each team.seats as seat, seatIndex (`${team.key}-${seatIndex}`)}
            <PlayerPicker
              label={individuals ? `Player ${teamIndex + 1}` : `Team ${teamIndex + 1} player ${seatIndex + 1}`}
              selected={seat}
              taken={seated}
              onSelect={(player) => draft.seat(teamIndex, seatIndex, player)}
            />
          {/each}
        </div>
      {/each}
    </div>
  </section>

  <div class="row">
    <button class="primary big" disabled={!ready} onclick={start}>{starting ? "Starting…" : "Start game"}</button>
    {#each problems as problem (problem)}
      <span class="muted">{problem}</span>
    {/each}
  </div>
</main>

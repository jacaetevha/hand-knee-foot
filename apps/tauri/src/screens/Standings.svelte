<!--
  Ranked teams, leader glowing (Dioxus `scoreboard.rs` `Standings`). Shared
  with the round summary, which animates them in (`animate`).
-->
<script lang="ts">
  import type { GameView } from "../lib/bindings/GameView";
  import { points } from "../lib/format";

  let { view, animate = false }: { view: GameView; animate?: boolean } = $props();

  const hasScores = $derived(view.rounds.length > 0);
</script>

<div class="standings">
  {#each view.standings as standing (standing.team)}
    {@const team = view.teams.find((t) => t.id === standing.team)}
    {#if team}
      <div
        class="standing{hasScores && standing.rank === 1 ? ' leader' : ''}{animate ? ' reveal' : ''}"
      >
        <span class="rank">{view.finished && standing.rank === 1 ? "🏆" : standing.rank}</span>
        <div>
          <div class="team-name">{team.label}</div>
          {#if team.players !== team.label}
            <div class="players">{team.players}</div>
          {/if}
        </div>
        <span class="total num">{points(standing.total)}</span>
      </div>
    {/if}
  {/each}
</div>

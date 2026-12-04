<!--
  Renders the conflict dialog while a save is waiting on it.
  `onResolved(true)`: our version was saved after all (carry on as if the
  save succeeded). `onResolved(false)`: we took the version on disk.
-->
<script lang="ts">
  import type { GameHandle } from "../lib/game.svelte";
  import ConflictDialog from "./ConflictDialog.svelte";

  let { handle, onResolved }: { handle: GameHandle; onResolved: (mine: boolean) => void } = $props();

  async function theirs(): Promise<void> {
    const kind = handle.pending?.kind;
    await handle.theirs();
    // "Discard" on a deleted game has already gone Home.
    if (kind === "changed") onResolved(false);
  }

  async function mine(): Promise<void> {
    if (await handle.mine()) onResolved(true);
  }
</script>

{#if handle.pending}
  <ConflictDialog kind={handle.pending.kind} onTheirs={theirs} onMine={mine} />
{/if}

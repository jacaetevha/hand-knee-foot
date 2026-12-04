<!-- The dialog for a save that hit a conflict or a deleted file (spec §9). -->
<script lang="ts">
  import { onMount } from "svelte";

  let {
    kind,
    onTheirs,
    onMine,
  }: {
    /** "changed": Reload or Overwrite. "deleted": Discard or Keep (save it again). */
    kind: "changed" | "deleted";
    /** Reload (changed) or Discard (deleted). */
    onTheirs: () => void;
    /** Overwrite (changed) or Keep (deleted). */
    onMine: () => void;
  } = $props();

  const TEXT = {
    changed: {
      title: "Changed somewhere else",
      body: "This was saved from another window or app since you opened it.",
      theirs: "Reload theirs",
      mine: "Overwrite with mine",
    },
    deleted: {
      title: "Deleted somewhere else",
      body: "This was deleted from another window or app.",
      theirs: "Discard",
      mine: "Keep it",
    },
  };
  const text = $derived(TEXT[kind]);

  let primary: HTMLButtonElement | undefined = $state();
  // Take focus so the keyboard is in the dialog, not on the page behind it.
  onMount(() => primary?.focus());
</script>

<div class="backdrop">
  <div class="card dialog" role="alertdialog" aria-modal="true">
    <h3>{text.title}</h3>
    <p class="muted">{text.body}</p>
    <div class="row">
      <button onclick={() => onTheirs()}>{text.theirs}</button>
      <button class="primary" bind:this={primary} onclick={() => onMine()}>{text.mine}</button>
    </div>
  </div>
</div>

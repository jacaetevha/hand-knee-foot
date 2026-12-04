<!-- One theme on the Themes screen: its live preview, Use and Delete (Dioxus `ThemeTile`). -->
<script lang="ts">
  import ThemePreview from "../components/ThemePreview.svelte";
  import type { ThemeCard } from "../lib/bindings/ThemeCard";

  let {
    card,
    active,
    confirming,
    onUse,
    onDelete,
    onKeep,
  }: {
    card: ThemeCard;
    active: boolean;
    /** Its "Delete…" was clicked: "Delete" / "Keep" show. */
    confirming: boolean;
    onUse: (slug: string) => void;
    /** "Delete…" (asks first) and "Delete" (deletes). */
    onDelete: (slug: string) => void;
    onKeep: () => void;
  } = $props();

  const meta = $derived(card.meta);
</script>

<div class={active ? "card theme-card active" : "card theme-card"}>
  <ThemePreview name={meta.name} css={card.css} />
  <div class="card-title">
    <div>
      <h3>{meta.name}</h3>
      {#if meta.author !== null}
        <span class="muted">by {meta.author}</span>
      {/if}
    </div>
    {#if active}
      <span class="tag success">In use</span>
    {/if}
  </div>
  <div class="row">
    {#if !active}
      <button class="primary" onclick={() => onUse(meta.slug)}>Use</button>
    {/if}
    {#if !meta.builtin}
      {#if confirming}
        <span class="error">Delete this theme?</span>
        <button class="danger" onclick={() => onDelete(meta.slug)}>Delete</button>
        <button class="ghost" onclick={() => onKeep()}>Keep</button>
      {:else}
        <button class="ghost" onclick={() => onDelete(meta.slug)}>Delete…</button>
      {/if}
    {/if}
  </div>
</div>

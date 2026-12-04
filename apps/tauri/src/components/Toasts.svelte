<script lang="ts">
  import { dismiss, toasts } from "../lib/toasts.svelte";
</script>

<div class="toasts" role="status">
  {#each toasts.list as toast (toast.id)}
    <div class={toast.error ? "toast error" : "toast"}>
      <span class="message">{toast.message}</span>
      <button class="ghost" aria-label="Dismiss" onclick={() => dismiss(toast.id)}>✕</button>
    </div>
  {/each}
</div>

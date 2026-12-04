<!-- The core's messages for one section of the rule editor, if any (Dioxus `Problems`). -->
<script lang="ts">
  let { messages }: { messages: string[] } = $props();
</script>

{#if messages.length > 0}
  <!-- Announced as it appears, so a screen reader hears what broke. -->
  <ul class="issues" role="alert">
    {#each messages as message, i (i)}
      <li>{message}</li>
    {/each}
  </ul>
{/if}

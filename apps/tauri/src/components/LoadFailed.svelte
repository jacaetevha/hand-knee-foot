<!-- Shown when a game can't be opened. -->
<script lang="ts">
  import { href } from "../lib/router.svelte";

  let { message }: { message: string } = $props();
</script>

<main class="page">
  <div class="card">
    <h2>Couldn't open this game</h2>
    <p class="error">{message}</p>
    <a class="button primary" href={href({ name: "home" })}>Home</a>
  </div>
</main>

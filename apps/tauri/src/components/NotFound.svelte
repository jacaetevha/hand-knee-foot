<script lang="ts">
  import { href } from "../lib/router.svelte";
</script>

<main class="page">
  <div class="card">
    <h2>Nothing here</h2>
    <p class="muted">That page doesn't exist.</p>
    <a class="button primary" href={href({ name: "home" })}>Home</a>
  </div>
</main>

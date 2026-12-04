<!-- Rules: every rule set; duplicate any, edit or delete custom ones (Dioxus `screens/rules.rs`, spec §8.8). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorMessage } from "../lib/api";
  import type { PresetCard } from "../lib/bindings/PresetCard";
  import type { PresetId } from "../lib/bindings/PresetId";
  import type { RuleSet } from "../lib/bindings/RuleSet";
  import { href, navigate } from "../lib/router.svelte";
  import { error, info } from "../lib/toasts.svelte";

  let presets = $state<PresetCard[]>([]);
  // The rules whose Delete was clicked, waiting for "Delete" / "Keep".
  let confirming = $state<PresetId | null>(null);
  // A copy or a delete is on its way: one copy per click, one toast per delete.
  let busy = false;

  onMount(async () => {
    try {
      const list = await api.rulesList();
      presets = list.presets;
      for (const notice of list.notices) error(notice);
    } catch (e) {
      error(errorMessage(e));
    }
  });

  // A copy is saved at once and opened in the editor.
  async function duplicate(rules: RuleSet): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      const copy = await api.duplicatePreset(rules);
      navigate({ name: "rule_editor", id: copy.id });
    } catch (e) {
      error(`Couldn't copy the rules: ${errorMessage(e)}`);
    } finally {
      busy = false;
    }
  }

  async function remove(id: PresetId): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      await api.deletePreset(id);
      presets = presets.filter((p) => p.rules.id !== id);
      info("Rules deleted. Games played with them keep their own copy.");
    } catch (e) {
      error(`Couldn't delete the rules: ${errorMessage(e)}`);
    } finally {
      busy = false;
      confirming = null;
    }
  }
</script>

<main class="page">
  <div class="page-header">
    <h1>Rules</h1>
    <p class="muted">Built-in rules can't be changed: duplicate them to make your own.</p>
  </div>
  <div class="columns">
    {#each presets as preset (preset.rules.id)}
      {@const rules = preset.rules}
      <div class="card">
        <div class="card-title">
          <h2>{rules.name}</h2>
          {#if rules.builtin}<span class="tag">Built in</span>{/if}
        </div>
        <p class="muted">{preset.summary}</p>
        {#if rules.notes !== ""}
          <p class="faint">{rules.notes}</p>
        {/if}
        <div class="row">
          {#if !rules.builtin}
            <a class="button primary" href={href({ name: "rule_editor", id: rules.id })}>Edit</a>
          {/if}
          <button onclick={() => duplicate($state.snapshot(rules))}>Duplicate</button>
          {#if !rules.builtin}
            {#if confirming === rules.id}
              <span class="error">Delete these rules?</span>
              <button class="danger" onclick={() => remove(rules.id)}>Delete</button>
              <button class="ghost" onclick={() => (confirming = null)}>Keep</button>
            {:else}
              <button class="ghost" onclick={() => (confirming = rules.id)}>Delete…</button>
            {/if}
          {/if}
        </div>
      </div>
    {/each}
  </div>
</main>

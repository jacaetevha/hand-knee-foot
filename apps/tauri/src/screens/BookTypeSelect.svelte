<!-- A book type menu in the rule editor (Dioxus `BookTypeSelect`). A choice
     that isn't allowed here still shows, as `missing`, so the problem message
     next to it makes sense. -->
<script lang="ts">
  import type { BookTypeId } from "../lib/bindings/BookTypeId";

  let {
    choices,
    selected,
    label,
    missing,
    onChange,
  }: {
    choices: { id: BookTypeId; name: string }[];
    selected: BookTypeId;
    label: string;
    /** What to show when `selected` isn't one of `choices`. */
    missing: string;
    onChange: (id: BookTypeId) => void;
  } = $props();

  const known = $derived(choices.some((c) => c.id === selected));
</script>

<select aria-label={label} value={selected} onchange={(e) => onChange(e.currentTarget.value)}>
  {#if !known}
    <option value={selected}>{missing}</option>
  {/if}
  {#each choices as choice (choice.id)}
    <option value={choice.id}>{choice.name}</option>
  {/each}
</select>

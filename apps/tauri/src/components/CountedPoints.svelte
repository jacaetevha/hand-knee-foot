<!--
  A points field with the card-counter helper (spec §4.5). "Use" writes the
  counted total into the field and clears the counts. `piles` are the column
  names: one ("Table") for table points, one per pile (Hand / Knee / Foot)
  for held cards. The total always comes from the core.
-->
<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import type { CardCounts } from "../lib/bindings/CardCounts";
  import type { CardValues } from "../lib/bindings/CardValues";
  import { CATEGORIES, emptyCounts, type CardCategory } from "../lib/counter";
  import { error } from "../lib/toasts.svelte";
  import PointsInput from "./PointsInput.svelte";
  import Stepper from "./Stepper.svelte";

  let {
    label,
    value,
    values,
    piles,
    onChange,
  }: { label: string; value: number; values: CardValues; piles: string[]; onChange: (n: number) => void } = $props();

  let open = $state(false);
  // Sized once, like the Dioxus `use_signal`: the piles don't change.
  // svelte-ignore state_referenced_locally
  let counts = $state<CardCounts[]>(piles.map(() => emptyCounts()));
  let counted = $state(0);
  // Only the latest answer counts.
  let asked = 0;

  async function recount(): Promise<void> {
    const n = ++asked;
    try {
      const total = await api.countPoints($state.snapshot(values), $state.snapshot(counts));
      if (n === asked) counted = total;
    } catch (e) {
      if (n === asked) error(errorMessage(e));
    }
  }

  function set(pile: number, category: CardCategory, n: number): void {
    counts[pile][category.key] = n;
    void recount();
  }

  // Counting never overwrites the field by itself: the number already there
  // may have been typed on purpose.
  function use(): void {
    onChange(counted);
    open = false;
    asked++;
    counts = piles.map(() => emptyCounts());
    counted = 0;
  }
</script>

<div class="stack">
  <div class="stepper-row">
    <span>{label}</span>
    <div class="row">
      <PointsInput {value} {label} {onChange} />
      <button
        class={open ? "ghost selected" : "ghost"}
        title="Count cards"
        aria-expanded={open}
        onclick={() => (open = !open)}>Count</button
      >
    </div>
  </div>
  {#if open}
    <div class="counter-panel">
      <div class="counter-grid" style="grid-template-columns: auto repeat({piles.length}, auto)">
        <span></span>
        {#each piles as pile, i (i)}
          <strong class="muted">{pile}</strong>
        {/each}
        {#each CATEGORIES as category (category.key)}
          <span>{category.label} <span class="faint">({category.value(values)})</span></span>
          {#each piles as pile, i (i)}
            <Stepper
              value={counts[i]?.[category.key] ?? 0}
              label="{category.label} in {pile}"
              onChange={(n) => set(i, category, n)}
            />
          {/each}
        {/each}
      </div>
      <div class="stepper-row">
        <span class="muted">Counted <strong class="num">{counted}</strong></span>
        <button class="primary" onclick={use}>Use {counted}</button>
      </div>
    </div>
  {/if}
</div>

<!-- A text box for a signed number (Dioxus `SignedInput`). It keeps what was
     typed while it still means the same number, so "-" on the way to "-100"
     isn't replaced by "0". -->
<script lang="ts">
  import { untrack } from "svelte";
  import { parseSigned } from "../lib/inputs";

  let { value, label, onChange }: { value: number; label: string; onChange: (n: number) => void } = $props();

  let text = $state(untrack(() => String(value)));
  const shown = $derived(parseSigned(text) === value ? text : String(value));
</script>

<input
  class="number"
  type="text"
  inputmode="numeric"
  aria-label={label}
  value={shown}
  oninput={(e) => {
    const typed = e.currentTarget.value;
    onChange(parseSigned(typed));
    text = typed;
  }}
/>

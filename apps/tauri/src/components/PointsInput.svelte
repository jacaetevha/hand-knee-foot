<!-- A whole number ≥ 0. Blank or junk reads as 0. -->
<script lang="ts">
  import { parsePoints } from "../lib/inputs";

  let { value, label, onChange }: { value: number; label: string; onChange: (n: number) => void } = $props();
</script>

<input
  type="number"
  min="0"
  step="5"
  inputmode="numeric"
  aria-label={label}
  {value}
  oninput={(e) => onChange(parsePoints(e.currentTarget.value))}
/>

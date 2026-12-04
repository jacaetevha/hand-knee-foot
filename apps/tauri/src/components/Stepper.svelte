<!-- − value + with bounds. Steppers are easier than typing at a card table. -->
<script lang="ts">
  let {
    value,
    min = 0,
    max = 4294967295,
    label,
    onChange,
  }: { value: number; min?: number; max?: number; label: string; onChange: (n: number) => void } = $props();
</script>

<span class="stepper" role="group" aria-label={label}>
  <button aria-label="Fewer {label}" disabled={value <= min} onclick={() => onChange(Math.max(value - 1, min))}
    >−</button
  >
  <span class="value num">{value}</span>
  <button aria-label="More {label}" disabled={value >= max} onclick={() => onChange(Math.min(value + 1, max))}
    >+</button
  >
</span>

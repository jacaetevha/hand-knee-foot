<!-- A labelled signed number in the rule editor's Scoring grid (Dioxus `ValueField`). -->
<script lang="ts">
  import SignedInput from "../components/SignedInput.svelte";

  let { label, value, onChange }: { label: string; value: number; onChange: (n: number) => void } = $props();
</script>

<label class="stepper-row">
  <span>{label}</span>
  <SignedInput {value} {label} {onChange} />
</label>

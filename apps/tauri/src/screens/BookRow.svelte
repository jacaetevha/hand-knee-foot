<!--
  One book in a team's column (Dioxus `score_round.rs` `BookRow`). Before the
  first preview, or while the preview has fewer books than the draft, `line`
  and `info` are null: a plain row with no value yet.
-->
<script lang="ts">
  import Stepper from "../components/Stepper.svelte";
  import type { BookEntry } from "../lib/bindings/BookEntry";
  import type { BookLine } from "../lib/bindings/BookLine";
  import type { BookPreview } from "../lib/bindings/BookPreview";
  import { rankLabel } from "../lib/cards";
  import { points } from "../lib/format";

  let {
    book,
    line,
    info,
    problem,
    bookSize,
    onChange,
    onRemove,
  }: {
    book: BookEntry;
    line: BookLine | null;
    info: BookPreview | null;
    problem: string | null;
    bookSize: number;
    onChange: (book: BookEntry) => void;
    onRemove: () => void;
  } = $props();

  const KIND_CLASS: Record<string, string> = { clean: "book clean", wild: "book wild", special: "book special" };

  const wild = $derived(book.face.kind === "wild");
  const face = $derived(book.face.kind === "rank" ? rankLabel(book.face.rank) : "★");
  const invalid = $derived(line?.status === "invalid");
  const shown = $derived.by(() => {
    if (line?.status === "valid") {
      return { cls: KIND_CLASS[info?.kind ?? ""] ?? "book", label: line.label, value: points(line.total) };
    }
    if (line?.status === "invalid") return { cls: "book invalid", label: "Not a valid book", value: "—" };
    return { cls: "book", label: "", value: "—" };
  });
  // Outline the control to fix: the face, or the 2s / Jokers steppers.
  const faceClass = $derived(invalid && info?.fix === "face" ? "face needs-fix" : "face");
  const wildsClass = $derived(invalid && info?.fix !== "face" ? "wilds needs-fix" : "wilds");
  const message = $derived(problem ?? (invalid ? (info?.error ?? null) : null));

  // A wild book is all wild cards: pick the jokers and the rest are 2s, so
  // the book always stays full.
  function setWildJokers(n: number): void {
    const jokers = Math.min(n, bookSize);
    onChange({ face: { kind: "wild" }, twos: Math.max(bookSize - n, 0), jokers });
  }
</script>

<div class={shown.cls}>
  <div class={faceClass}>{face}</div>
  <div class="stack">
    <div class="kind">{shown.label}</div>
    {#if wild}
      <div class={wildsClass}>
        <span
          >Jokers <Stepper value={book.jokers} max={bookSize} label="jokers in this wild book" onChange={setWildJokers} /></span
        >
        <span class="faint">2s: {book.twos}</span>
      </div>
    {:else}
      <div class={wildsClass}>
        <span
          >2s <Stepper
            value={book.twos}
            max={bookSize}
            label="2s in this book"
            onChange={(n) => onChange({ ...book, twos: n })}
          /></span
        >
        <span
          >Jokers <Stepper
            value={book.jokers}
            max={bookSize}
            label="jokers in this book"
            onChange={(n) => onChange({ ...book, jokers: n })}
          /></span
        >
      </div>
    {/if}
    {#if message !== null}
      <span class="error" role="alert">{message}</span>
    {/if}
  </div>
  <div class="stack">
    <span class="value num">{shown.value}</span>
    <button class="ghost" aria-label="Remove this book" onclick={() => onRemove()}>✕</button>
  </div>
</div>

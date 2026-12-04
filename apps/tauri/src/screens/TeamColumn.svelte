<!--
  One team's column on Score Round (Dioxus `score_round.rs` `TeamColumn`).
  Every edit goes through `lib/roundDraft.ts` and reaches the screen as an
  update of all the entries (going out and down first are exclusive across
  teams). Scores come from the core's preview.
-->
<script lang="ts">
  import CountedPoints from "../components/CountedPoints.svelte";
  import Stepper from "../components/Stepper.svelte";
  import type { BookEntry } from "../lib/bindings/BookEntry";
  import type { RoundEntry } from "../lib/bindings/RoundEntry";
  import type { RuleSet } from "../lib/bindings/RuleSet";
  import type { TeamPreview } from "../lib/bindings/TeamPreview";
  import type { ValidationIssue } from "../lib/bindings/ValidationIssue";
  import { RANKS, pileLabel, rankLabel } from "../lib/cards";
  import { points, signed } from "../lib/format";
  import {
    addBook,
    bookIssue,
    editEntry,
    removeBook,
    setWentDownFirst,
    setWentOut,
  } from "../lib/roundDraft";
  import BookRow from "./BookRow.svelte";

  let {
    name,
    entry,
    preview,
    issues,
    rules,
    onChange,
  }: {
    name: string;
    entry: RoundEntry;
    preview: TeamPreview | null;
    issues: ValidationIssue[];
    rules: RuleSet;
    /** Apply an update to every team's entries. */
    onChange: (update: (entries: RoundEntry[]) => RoundEntry[]) => void;
  } = $props();

  const team = $derived(entry.team);
  const hasWildBooks = $derived(rules.book_types.some((t) => t.kind === "wild"));
  const piles = $derived(rules.piles.map(pileLabel));
  const fieldIssues = $derived(issues.filter((i) => i.field.kind !== "book").map((i) => i.message));

  function edit(change: (e: RoundEntry) => RoundEntry): void {
    const t = team;
    onChange((entries) => editEntry(entries, t, change));
  }

  function setBook(index: number, next: BookEntry): void {
    edit((e) => ({ ...e, books: e.books.map((b, i) => (i === index ? next : b)) }));
  }
</script>

<section class="card team-column">
  <h3>
    <span>{name}</span>
    <span class="subtotal">{signed(preview?.score.total ?? 0)}</span>
  </h3>

  <div class="stack">
    <strong>Books</strong>
    <div class="chips">
      {#each RANKS as rank (rank)}
        <button
          class="chip"
          title="Add a book of {rankLabel(rank)}"
          onclick={() => onChange((entries) => addBook(rules, entries, team, { kind: "rank", rank }))}
          >{rankLabel(rank)}</button
        >
      {/each}
      {#if hasWildBooks}
        <button
          class="chip wild"
          title="Add a book of wild cards"
          onclick={() => onChange((entries) => addBook(rules, entries, team, { kind: "wild" }))}>Wild</button
        >
      {/if}
    </div>
    <div class="books">
      {#each entry.books as book, bookIndex (bookIndex)}
        <BookRow
          {book}
          line={preview?.score.books[bookIndex] ?? null}
          info={preview?.books[bookIndex] ?? null}
          problem={bookIssue(issues, bookIndex)}
          bookSize={rules.book_size}
          onChange={(next) => setBook(bookIndex, next)}
          onRemove={() => onChange((entries) => removeBook(entries, team, bookIndex))}
        />
      {/each}
    </div>
    {#if entry.books.length > 0}
      <div class="stepper-row">
        <span class="muted">Books</span>
        <strong class="num">{points(preview?.score.books_total ?? 0)}</strong>
      </div>
    {/if}
  </div>

  <div class="stack">
    <strong>Red 3s</strong>
    <div class="stepper-row">
      <span>Laid down</span>
      <Stepper
        value={entry.red_threes_laid}
        max={255}
        label="red 3s laid down"
        onChange={(n) => edit((e) => ({ ...e, red_threes_laid: n }))}
      />
    </div>
    <div class="stepper-row">
      <span>Caught in hand</span>
      <Stepper
        value={entry.red_threes_caught}
        max={255}
        label="red 3s caught"
        onChange={(n) => edit((e) => ({ ...e, red_threes_caught: n }))}
      />
    </div>
  </div>

  <div class="stack">
    <CountedPoints
      label="Other cards on the table"
      value={entry.other_table_points}
      values={rules.card_values}
      piles={["Table"]}
      onChange={(n) => edit((e) => ({ ...e, other_table_points: n }))}
    />
    <CountedPoints
      label="Cards left in hand"
      value={entry.held_points}
      values={rules.card_values}
      {piles}
      onChange={(n) => edit((e) => ({ ...e, held_points: n }))}
    />
  </div>

  <div class="stack">
    {#if rules.going_down_first_bonus !== 0}
      <label class="check"
        ><input
          type="checkbox"
          checked={entry.went_down_first}
          onchange={(e) => {
            const on = e.currentTarget.checked;
            onChange((entries) => setWentDownFirst(entries, team, on));
          }}
        />Went down first ({signed(rules.going_down_first_bonus)})</label
      >
    {/if}
    <label class="check"
      ><input
        type="checkbox"
        checked={entry.went_out}
        onchange={(e) => {
          const on = e.currentTarget.checked;
          onChange((entries) => setWentOut(entries, team, on));
        }}
      />Went out ({signed(rules.going_out_bonus)})</label
    >
  </div>

  {#if fieldIssues.length > 0}
    <ul class="issues">
      {#each fieldIssues as message, i (i)}
        <li>{message}</li>
      {/each}
    </ul>
  {/if}
</section>

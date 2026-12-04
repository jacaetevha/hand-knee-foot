<!--
  Rule editor: every `RuleSet` field, with the core's problems shown next to
  the section they belong to (Dioxus `screens/rule_editor.rs`, spec §3.1,
  §8.8). Custom rule sets only. The core validates every change through
  `check_rules`, and Save waits for the answer for the latest draft.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import ConflictDialog from "../components/ConflictDialog.svelte";
  import PointsInput from "../components/PointsInput.svelte";
  import SignedInput from "../components/SignedInput.svelte";
  import Stepper from "../components/Stepper.svelte";
  import { api, errorMessage, isCommandError } from "../lib/api";
  import type { BookKind } from "../lib/bindings/BookKind";
  import type { Loaded } from "../lib/bindings/Loaded";
  import type { PresetId } from "../lib/bindings/PresetId";
  import type { RuleSet } from "../lib/bindings/RuleSet";
  import type { RulesProblem } from "../lib/bindings/RulesProblem";
  import { RANKS, rankLabel } from "../lib/cards";
  import { href, navigate } from "../lib/router.svelte";
  import {
    KINDS,
    PILES,
    addBookType,
    addRequiredBook,
    addRound,
    addSpecialRank,
    kindLabel,
    pileLabel,
    problemsFor,
    removeBookType,
    setPile,
  } from "../lib/rulesForm";
  import { error, info } from "../lib/toasts.svelte";
  import BookTypeSelect from "./BookTypeSelect.svelte";
  import RuleProblems from "./RuleProblems.svelte";
  import ValueField from "./ValueField.svelte";

  let { id }: { id: PresetId } = $props();

  // The rules as saved, with their revision; the edits; or why they can't be edited.
  let stored = $state<Loaded<RuleSet> | null>(null);
  let draft = $state<RuleSet | null>(null);
  let failed = $state<string | null>(null);
  let confirmCancel = $state(false);
  // A save that hit a change or delete made elsewhere.
  let conflict = $state<"changed" | "deleted" | null>(null);
  // A save is on its way: a second click is refused.
  let saving = $state(false);

  // The core's problems with the latest draft, and which request they answer:
  // Save waits for the answer to the latest change.
  let problems = $state.raw<RulesProblem[]>([]);
  let asked = $state(0);
  let answered = $state(0);
  let requests = 0;

  /** Dioxus `load`: custom rules with their revision, or why they can't be edited. */
  function loadFailure(e: unknown): string {
    if (isCommandError(e) && e.kind === "builtin_read_only") {
      return "Built-in rules can't be changed. Duplicate them to make your own.";
    }
    if (isCommandError(e) && e.kind === "not_found") return "These rules don't exist any more.";
    return errorMessage(e);
  }

  onMount(async () => {
    try {
      const loaded = await api.loadPreset(id);
      stored = loaded;
      draft = structuredClone(loaded.value);
    } catch (e) {
      failed = loadFailure(e);
    }
  });

  $effect(() => {
    if (draft === null) return;
    const rules = $state.snapshot(draft);
    const n = ++requests;
    asked = n;
    api.checkRules(rules).then(
      (answer) => {
        if (n === requests) {
          problems = answer;
          answered = n;
        }
      },
      (e) => {
        if (n === requests) error(errorMessage(e));
      },
    );
  });

  const checked = $derived(answered === asked);
  const dirty = $derived(draft !== null && stored !== null && JSON.stringify(draft) !== JSON.stringify(stored.value));
  const canSave = $derived(checked && problems.length === 0 && dirty && !saving);

  const specialTypes = $derived(
    (draft?.book_types ?? []).filter((b) => b.kind === "special").map((b) => ({ id: b.id, name: b.label })),
  );
  const allTypes = $derived((draft?.book_types ?? []).map((b) => ({ id: b.id, name: b.label })));

  /** What a special rank's menu shows when its type isn't a special one. */
  function notSpecial(bookType: string): string {
    const known = allTypes.find((t) => t.id === bookType);
    return known === undefined ? "(missing)" : `${known.name} (not special)`;
  }

  // `overwrite`: the conflict dialog's "Overwrite with mine" or "Keep it".
  async function save(overwrite: boolean): Promise<void> {
    if (draft === null || stored === null || saving) return;
    saving = true;
    const rules = $state.snapshot(draft);
    try {
      if (overwrite) await api.savePresetOverwrite(rules);
      else await api.savePreset(rules, stored.revision);
    } catch (e) {
      saving = false;
      if (isCommandError(e) && e.kind === "conflict") conflict = "changed";
      else if (isCommandError(e) && e.kind === "deleted") conflict = "deleted";
      else error(`Couldn't save the rules: ${errorMessage(e)}`);
      return;
    }
    // Saved: `saving` stays set, so nothing more is sent on the way out.
    info(`Saved “${rules.name}”.`);
    navigate({ name: "rules" });
  }

  // "Reload theirs" (the edits are dropped) or "Discard".
  async function theirs(): Promise<void> {
    const kind = conflict;
    conflict = null;
    if (kind === "changed" && draft !== null) {
      try {
        const loaded = await api.loadPreset(draft.id);
        draft = structuredClone(loaded.value);
        stored = loaded;
        info("Reloaded the saved version.");
      } catch (e) {
        error(`Couldn't reload the rules: ${errorMessage(e)}`);
      }
    } else if (kind === "deleted") {
      navigate({ name: "rules" });
    }
  }

  function mine(): void {
    conflict = null;
    void save(true);
  }

  function setKind(index: number, value: string): void {
    const kind: BookKind | undefined = KINDS[Number(value)];
    if (draft !== null && kind !== undefined) draft.book_types[index].kind = kind;
  }

  function setRank(index: number, value: string): void {
    const rank = RANKS[Number(value)];
    if (draft !== null && rank !== undefined) draft.special_ranks[index].rank = rank;
  }
</script>

{#if failed !== null}
  <main class="page">
    <div class="card">
      <h2>Can't edit these rules</h2>
      <p class="muted">{failed}</p>
      <a class="button primary" href={href({ name: "rules" })}>All rules</a>
    </div>
  </main>
{:else if draft === null}
  <main class="page"></main>
{:else}
  {@const rules = draft}
  <main class="page rule-editor">
    {#if conflict !== null}
      <ConflictDialog kind={conflict} onTheirs={theirs} onMine={mine} />
    {/if}
    <div class="page-header sticky">
      <div>
        <h1>Edit rules</h1>
        <span class="muted">Games already started keep the rules they began with.</span>
      </div>
      <div class="row">
        {#if confirmCancel}
          <span class="error">Discard your changes?</span>
          <a class="button danger" href={href({ name: "rules" })}>Discard</a>
          <button class="ghost" onclick={() => (confirmCancel = false)}>Keep editing</button>
        {:else}
          {#if dirty}
            <button class="ghost" onclick={() => (confirmCancel = true)}>Cancel</button>
          {:else}
            <a class="button ghost" href={href({ name: "rules" })}>Cancel</a>
          {/if}
          {#if problems.length > 0}
            <span class="error"
              >{problems.length === 1 ? "1 problem to fix" : `${problems.length} problems to fix`}</span
            >
          {/if}
          <button class="primary big" disabled={!canSave} onclick={() => save(false)}>Save rules</button>
        {/if}
      </div>
    </div>

    <section class="card">
      <h2>Name and notes</h2>
      <label class="field">
        Name
        <input value={rules.name} oninput={(e) => (rules.name = e.currentTarget.value)} />
      </label>
      <RuleProblems messages={problemsFor(problems, "name")} />
      <label class="field">
        Notes (shown while scoring; not enforced)
        <textarea value={rules.notes} oninput={(e) => (rules.notes = e.currentTarget.value)}></textarea>
      </label>
    </section>

    <section class="card">
      <h2>Rounds</h2>
      <p class="muted">Optional rounds come last; players decide at the table whether to play them.</p>
      <div class="stack">
        {#each rules.rounds as round, i (i)}
          <div class="row">
            <strong class="round-label">Round {i + 1}</strong>
            <label class="row muted">
              Meld minimum
              <PointsInput
                value={round.meld_minimum}
                label="Meld minimum for round {i + 1}"
                onChange={(n) => (rules.rounds[i].meld_minimum = n)}
              />
            </label>
            <label class="check">
              <input
                type="checkbox"
                checked={round.optional}
                onchange={(e) => (rules.rounds[i].optional = e.currentTarget.checked)}
              />
              Optional
            </label>
            <button class="ghost" aria-label="Remove round {i + 1}" onclick={() => rules.rounds.splice(i, 1)}>✕</button>
          </div>
        {/each}
      </div>
      <div class="row">
        <button onclick={() => addRound(rules)}>＋ Add a round</button>
      </div>
      <RuleProblems messages={problemsFor(problems, "rounds")} />
    </section>

    <section class="card">
      <h2>Piles</h2>
      <p class="muted">Each player's piles of cards, played in this order.</p>
      <div class="row">
        {#each PILES as pile (pile)}
          <label class="check">
            <input
              type="checkbox"
              checked={rules.piles.includes(pile)}
              onchange={(e) => setPile(rules, pile, e.currentTarget.checked)}
            />
            {pileLabel(pile)}
          </label>
        {/each}
      </div>
      <RuleProblems messages={problemsFor(problems, "piles")} />
    </section>

    <section class="card">
      <h2>Books</h2>
      <div class="stepper-row">
        <span>Cards in a book</span>
        <Stepper
          value={rules.book_size}
          min={3}
          max={13}
          label="cards in a book"
          onChange={(n) => (rules.book_size = n)}
        />
      </div>
      <RuleProblems messages={problemsFor(problems, "book_size")} />
      <div class="stepper-row">
        <span>Most wild cards in a dirty book</span>
        <Stepper
          value={rules.max_wilds_in_dirty}
          max={12}
          label="wild cards allowed in a dirty book"
          onChange={(n) => (rules.max_wilds_in_dirty = n)}
        />
      </div>
      <RuleProblems messages={problemsFor(problems, "max_wilds_in_dirty")} />
    </section>

    <section class="card">
      <h2>Book types</h2>
      <p class="muted">
        A book's bonus is added to the value of its cards. Every rule set has one Clean and one Dirty type; a Wild card
        type and special-rank types (like 7s) are optional.
      </p>
      <div class="stack">
        {#each rules.book_types as book, i (book.id)}
          <div class="row book-type">
            <input
              aria-label="Book type name"
              value={book.label}
              oninput={(e) => (rules.book_types[i].label = e.currentTarget.value)}
            />
            <select
              aria-label="Kind of book"
              value={String(KINDS.indexOf(book.kind))}
              onchange={(e) => setKind(i, e.currentTarget.value)}
            >
              {#each KINDS as kind, k (kind)}
                <option value={String(k)}>{kindLabel(kind)}</option>
              {/each}
            </select>
            <label class="row muted">
              Bonus
              <SignedInput
                value={book.points}
                label="Bonus for a {book.label} book"
                onChange={(n) => (rules.book_types[i].points = n)}
              />
            </label>
            <label class="row muted">
              Color
              <input
                class="short"
                aria-label="Color hint for {book.label}"
                value={book.color}
                oninput={(e) => (rules.book_types[i].color = e.currentTarget.value)}
              />
            </label>
            {#if book.kind === "special"}
              <label class="check">
                <input
                  type="checkbox"
                  checked={book.allow_wilds}
                  onchange={(e) => (rules.book_types[i].allow_wilds = e.currentTarget.checked)}
                />
                Wild cards allowed
              </label>
            {/if}
            <button class="ghost" aria-label="Remove {book.label}" onclick={() => removeBookType(rules, i)}>✕</button>
          </div>
        {/each}
      </div>
      <div class="row">
        <button onclick={() => addBookType(rules)}>＋ Add a book type</button>
      </div>
      <RuleProblems messages={problemsFor(problems, "book_types")} />
    </section>

    <section class="card">
      <h2>Special ranks</h2>
      <p class="muted">A book of one of these ranks counts as its special type instead of clean or dirty.</p>
      <div class="stack">
        {#each rules.special_ranks as special, i (i)}
          <div class="row">
            <select
              aria-label="Rank"
              value={String(RANKS.indexOf(special.rank))}
              onchange={(e) => setRank(i, e.currentTarget.value)}
            >
              {#each RANKS as rank, r (rank)}
                <option value={String(r)}>{rankLabel(rank)}s</option>
              {/each}
            </select>
            <span class="muted">make a</span>
            <BookTypeSelect
              choices={specialTypes}
              selected={special.book_type}
              missing={notSpecial(special.book_type)}
              label="Book type for this rank"
              onChange={(bookType) => (rules.special_ranks[i].book_type = bookType)}
            />
            <span class="muted">book</span>
            <button class="ghost" aria-label="Remove this rank" onclick={() => rules.special_ranks.splice(i, 1)}
              >✕</button
            >
          </div>
        {/each}
      </div>
      <div class="row">
        <button
          disabled={specialTypes.length === 0}
          title={specialTypes.length === 0 ? "Add a special-rank book type first" : ""}
          onclick={() => addSpecialRank(rules)}>＋ Add a special rank</button
        >
      </div>
      <RuleProblems messages={problemsFor(problems, "special_ranks")} />
    </section>

    <section class="card">
      <h2>Making book</h2>
      <p class="muted">Books a team must have before it may go out. Leave empty for no requirement.</p>
      <div class="stack">
        {#each rules.required_books as required, i (i)}
          <div class="row">
            <Stepper
              value={required.count}
              min={1}
              max={9}
              label="books needed"
              onChange={(n) => (rules.required_books[i].count = n)}
            />
            <span class="muted">×</span>
            <BookTypeSelect
              choices={allTypes}
              selected={required.book_type}
              missing="(missing)"
              label="Required book type"
              onChange={(bookType) => (rules.required_books[i].book_type = bookType)}
            />
            <button
              class="ghost"
              aria-label="Remove this requirement"
              onclick={() => rules.required_books.splice(i, 1)}>✕</button
            >
          </div>
        {/each}
      </div>
      <div class="row">
        <button
          disabled={rules.required_books.length >= rules.book_types.length}
          onclick={() => addRequiredBook(rules)}>＋ Require a book</button
        >
      </div>
      <RuleProblems messages={problemsFor(problems, "required_books")} />
    </section>

    <section class="card">
      <h2>Scoring</h2>
      <div class="score-grid">
        <ValueField label="Joker" value={rules.card_values.joker} onChange={(n) => (rules.card_values.joker = n)} />
        <ValueField label="2 (wild)" value={rules.card_values.two} onChange={(n) => (rules.card_values.two = n)} />
        <ValueField label="Ace" value={rules.card_values.ace} onChange={(n) => (rules.card_values.ace = n)} />
        <ValueField
          label="8 to King"
          value={rules.card_values.eight_to_king}
          onChange={(n) => (rules.card_values.eight_to_king = n)}
        />
        <ValueField
          label="4 to 7"
          value={rules.card_values.four_to_seven}
          onChange={(n) => (rules.card_values.four_to_seven = n)}
        />
        <ValueField
          label="Black 3"
          value={rules.card_values.black_three}
          onChange={(n) => (rules.card_values.black_three = n)}
        />
        <ValueField
          label="Red 3 laid down"
          value={rules.red_three.laid_down}
          onChange={(n) => (rules.red_three.laid_down = n)}
        />
        <ValueField
          label="Red 3 caught in hand"
          value={rules.red_three.caught}
          onChange={(n) => (rules.red_three.caught = n)}
        />
        <ValueField
          label="Going out bonus"
          value={rules.going_out_bonus}
          onChange={(n) => (rules.going_out_bonus = n)}
        />
        <ValueField
          label="Going down first bonus"
          value={rules.going_down_first_bonus}
          onChange={(n) => (rules.going_down_first_bonus = n)}
        />
      </div>
    </section>
  </main>
{/if}

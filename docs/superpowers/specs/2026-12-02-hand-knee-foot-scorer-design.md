# Hand & Foot / Hand, Knee & Foot Scorer — Design

Date: 2026-12-02
Status: Approved in brainstorming; spec review passed

## 1. Purpose

A desktop app (macOS, Linux, Windows) for **scoring** the card games *Hand & Foot* (HF) and
*Hand, Knee & Foot* (HKF). It is a scorekeeper, not a playable card game: players play with
real cards and enter results at the end of each round.

The app is built **twice**, with two UI stacks sharing one Rust core:

- **Dioxus** desktop app (all Rust, CSS styling)
- **Tauri 2** app (Rust backend + Svelte 5 / TypeScript frontend)

Both must look and behave the same and share the same data on disk.

### Goals

- Configurable rules with built-in and user-defined presets.
- Fast, low-mental-math round entry: books entered by face, with card values summed by the app.
- Teams or individuals, chosen per game.
- Autosave/resume, game history, and per-player stats.
- A modern look ("Midnight felt" default theme) with user-uploadable CSS themes.

### Non-goals (YAGNI)

- Playing the card game itself, dealing, or enforcing play rules beyond what affects scoring.
- Mobile builds, cloud sync, multi-device networking, accounts.
- Players joining a game already in progress.
- Code signing and notarization (basic unsigned bundles only).

## 2. Architecture

```
hand-knee-foot/                  Cargo workspace, git repo
├── crates/
│   └── hkf-core/                pure Rust library, no UI deps
│       ├── rules.rs             RuleSet, BookType, built-in presets
│       ├── book.rs              BookEntry → derived book type + value
│       ├── scoring.rs           RoundEntry → RoundScore (pure functions)
│       ├── validate.rs          field-level validation of round entries & rule sets
│       ├── game.rs              Game, Team, Round, state transitions, standings
│       ├── roster.rs            Player (persistent identity)
│       ├── stats.rs             per-player stats derived from finished games
│       ├── theme.rs             theme metadata parsing & validation
│       └── store.rs             JSON/CSS persistence in the OS data dir
├── apps/
│   ├── dioxus/                  Dioxus (latest stable, 0.7+) desktop app → hkf-core
│   └── tauri/
│       ├── src-tauri/           thin #[tauri::command] wrappers → hkf-core
│       └── src/                 Svelte 5 + TypeScript + Vite
└── shared/theme/
    ├── base.css                 "Midnight felt": design tokens + component styles
    ├── preview.html             sample mini-scoreboard used for theme previews
    └── fonts/                   Inter, Playfair Display (OFL), bundled for offline use
```

Principles:

- **`hkf-core` owns all logic and state transitions.** UIs never compute scores; they send
  inputs to the core and render what it returns. Scoring logic is tested once.
- **One data directory shared by both apps**, resolved with the `directories` crate
  (`ProjectDirs::from("", "", "HandKneeFoot")`). A game started in one app is visible in the other.
  The `HKF_DATA_DIR` environment variable points either app at another folder (trying things out,
  manual testing) without touching real games.
- **One shared stylesheet** (`shared/theme/base.css`) used by both frontends, so they look identical.
  Components style themselves only through CSS custom properties (tokens), which is what makes
  themes possible.
- Scores (`Points`) are `i64` in Rust. In the generated TypeScript they must map to `number`
  (`#[ts(type = "number")]`), not `bigint`, because serde_json writes JSON numbers. Real scores
  are far below 2^53, so precision is not a concern in practice.
- TypeScript types for the Tauri frontend are generated from core structs with `ts-rs`
  (behind a `ts` cargo feature on `hkf-core`), so the two sides cannot drift.

## 3. Rules model

### 3.1 RuleSet

A preset is a named, saved `RuleSet`. Games store a **snapshot** of the RuleSet they were started
with, so editing or deleting a preset never changes existing games.

```rust
struct RuleSet {
    id: PresetId,                        // built-ins use fixed ids: "builtin-hf", "builtin-hkf"
    name: String,
    builtin: bool,                       // built-ins are read-only; "Duplicate" to customize
    rounds: Vec<RoundRule>,
    piles: Vec<Pile>,                    // HF: [Hand, Foot]; HKF: [Hand, Knee, Foot]
    card_values: CardValues,
    red_three: RedThree,                 // laid_down: +100, caught: −100 (signed values)
    book_size: u8,                       // cards in a completed book; default 7
    max_wilds_in_dirty: u8,              // default 3
    book_types: Vec<BookType>,
    special_ranks: Vec<(Rank, BookTypeId)>, // HKF: 5 → fives, 7 → sevens
    required_books: Vec<(BookTypeId, u8)>,  // "making book"; empty = no requirement
    going_out_bonus: i32,                // default 100
    going_down_first_bonus: i32,         // HF default 0, HKF default 100
    notes: String,                       // play-rule reminders shown in the UI (not enforced)
}

struct RoundRule { meld_minimum: u32, optional: bool }

struct CardValues {                      // defaults
    joker: i32,       // 50
    two: i32,         // 20  (2s are wild)
    ace: i32,         // 20
    eight_to_king: i32, // 10
    four_to_seven: i32, // 5
    black_three: i32,   // 5
}

struct BookType {
    id: BookTypeId,
    label: String,
    color: String,        // display hint, e.g. "red", "black", "gold"
    points: i32,          // the book bonus
    kind: BookKind,       // Clean | Dirty | Wild | Special
    allow_wilds: bool,    // only meaningful for Special; default false
}
```

`Rank` is one of `4 5 6 7 8 9 10 J Q K A` (the bookable ranks; 3s are not bookable and 2s are wild).

A RuleSet must contain exactly one `Clean` and one `Dirty` book type, at most one `Wild`, and any
number of `Special` types. Every `special_ranks` entry must reference a `Special` type.
`RulesError` is returned when these invariants are broken or values are invalid
(e.g. `book_size` < 3, `max_wilds_in_dirty` ≥ `book_size`, no rounds, a required book type that
doesn't exist, the first round optional, or an optional round followed by a required one:
optional rounds must all come at the end).

### 3.2 Built-in presets

| | Hand & Foot | Hand, Knee & Foot |
|---|---|---|
| Rounds (meld minimum) | 50, 90, 120, 150 | 50, 90, 120, 150, 180 (**round 5 optional**) |
| Piles | Hand, Foot | Hand, Knee, Foot |
| Book types | Clean 500, Dirty 300 | Clean 500, Dirty 300, Wild 1500, 5s 1000, 7s 1000 |
| Special ranks | — | 5 → 5s book, 7 → 7s book (no wilds allowed) |
| Required books ("making book") | none | 1 each of Clean, Dirty, Wild, 5s, 7s |
| Going out bonus | 100 | 100 |
| Going down first bonus | 0 | 100 |
| Red 3s | +100 laid down / −100 caught | same |
| Book size / max wilds in dirty | 7 / 3 | 7 / 3 |
| Card values | defaults above | defaults above |

Point values for Wild/5s/7s books are reasonable defaults and are editable in custom presets.

## 4. Round entry and scoring

### 4.1 Entities

A **scoring unit** is a team (1+ players). "Individuals" mode is simply teams of one.

```rust
struct RoundEntry {               // one per team per round
    team: TeamId,
    books: Vec<BookEntry>,
    red_threes_laid: u8,
    red_threes_caught: u8,
    other_table_points: u32,      // melds that are not completed books (entered positive)
    held_points: u32,             // cards left in hand/knee/foot (entered positive, subtracted)
    went_down_first: bool,
    went_out: bool,
}

struct BookEntry {
    face: BookFace,               // Rank(r) or Wild
    twos: u8,                     // wild 2s in the book
    jokers: u8,                   // jokers in the book
}
```

### 4.2 Book value

For a book with face `Rank(r)`: `naturals = book_size − twos − jokers`.
For `Wild`: `twos + jokers` must equal `book_size` and `naturals = 0`.
Arithmetic is done in `i32` (or checked), so out-of-range input produces a validation issue, never
an underflow or panic.

Derived book type:

1. Face `Wild` → the RuleSet's `Wild` type (error if the RuleSet has none).
2. Face `Rank(r)` where `r` is in `special_ranks` → that Special type. If it has wilds and
   `allow_wilds` is false → validation error. If `allow_wilds` is true, the same
   `max_wilds_in_dirty` limit applies.
3. Otherwise, no wilds → `Clean`; any wilds → `Dirty` (wilds ≤ `max_wilds_in_dirty`, else error).

`card_points = naturals × value(r) + twos × card_values.two + jokers × card_values.joker`

`book_value = book_type.points + card_points`

Example (defaults): dirty K book with two 2s → 300 + (5×10 + 2×20) = 390.

### 4.3 Round score

```
round_score = Σ book_value
            + other_table_points
            + red_threes_laid × red_three.laid_down
            + red_threes_caught × red_three.caught        (caught is negative)
            + (went_down_first ? going_down_first_bonus : 0)
            + (went_out ? going_out_bonus : 0)
            − held_points
```

The core returns a `RoundScore` with an itemized breakdown (per-book values, each bonus, subtotal
lines) so the UI can show live subtotals. Scores may be negative.

### 4.4 Validation (core, field-level)

`validate_round(&rules, &team_ids, &[RoundEntry], decks) -> Vec<ValidationIssue>` where each issue names the team,
the field (or the book index), and a human-readable message. Rules:

- There is exactly one entry per team in the game: no duplicates, no unknown `TeamId`s.
- A rank book has `naturals ≥ 1`. A wild book has `twos + jokers == book_size`.
- Dirty book wilds ≤ `max_wilds_in_dirty`; Special books respect `allow_wilds`.
- A `Wild` face is only allowed if the RuleSet has a Wild book type.
- At most one team per round has `went_out`; at most one has `went_down_first`.
- **Cards in play (added 2026-12-04):** both games use one more deck than there are players
  (`Game::decks()`; `cards::decks_for_players`), and a deck holds four of each rank, four 2s and
  two Jokers. Across every team's books in the round, the naturals of a rank (each rank book is
  `book_size` cards: its 2s and Jokers, the rest naturals), the 2s and the Jokers can't exceed
  what the decks hold. Every book involved gets the issue, e.g. "too many Kings: this round's
  books need 21, but 5 decks have only 20". Books are counted at `book_size`, so this catches
  impossible rounds rather than counting every card exactly. Scoreboard and Score Round show
  the deck count.
- `went_out` is only valid if the team's books satisfy `required_books`
  (counts by derived book type). The toggle stays usable (a team may tick it before entering
  its last book); while the requirement isn't met the UI shows what's missing, e.g.
  "needs: 7s book", and Save stays disabled.
- A round can be saved only when there are no issues. The core rejects invalid saves even if a UI
  doesn't check first.

### 4.5 Card-counter helper

A UI popover available on `other_table_points` and `held_points`. It shows +/− steppers per card
category (Joker, 2, A, 8–K, 4–7, black 3; red 3 is excluded since it has its own fields). For
`held_points`, it has one column per pile in the RuleSet (Hand / Knee / Foot). The total (computed
by a core function `count_points(&card_values, &counts)`) is written back into the field. Counts
are not persisted; only the resulting number is.

## 5. Game lifecycle

```rust
struct Game {
    id: GameId,
    created_at, updated_at, finished_at: Option<_>,
    rules: RuleSet,                       // snapshot
    teams: Vec<Team>,                     // Team { id, name, players: Vec<PlayerId> }
    rounds: Vec<RoundRecord>,             // RoundRecord { entries: Vec<RoundEntry> }; index = position
}
```

The schema version lives in the file envelope (§9), not in `Game`.

- **New game:** pick a preset, choose a layout (2×2, 3×2, N individuals, or custom), and fill slots
  from the roster. Team names are optional; the default is players' names joined ("Jason & Kim").
  Each player can appear in only one team. Every team needs at least one player, and there must be at
  least 2 teams.
- **Record round:** valid only for the next round index, and only if the game isn't finished.
- **Edit round:** any recorded round can be edited, including in finished games; totals recompute
  (they are always derived, never stored).
- **Advancing:** after the last *required* round, the app asks "Play round N or finish?" for each
  remaining optional round. This choice is not stored: resuming a game whose required rounds are all
  recorded shows the prompt again. After the final round, the game finishes. A game can also be
  finished early from the scoreboard (with confirmation) once at least one round is recorded; it is
  then a normal finished game with fewer rounds and counts in stats. A game with zero rounds can
  only be deleted, not finished.
- **Standings:** totals = Σ round scores, ranked descending; ties share a rank. The winners are all
  teams at rank 1.
- **Autosave:** every state change is persisted immediately. Home shows the most recent unfinished
  game as "Resume". Several unfinished games may exist; History lists them with an "in progress" tag.

## 6. Roster and stats

```rust
struct Player { id: PlayerId, name: String, archived: bool, created_at }
```

- Players are created anywhere a name is typed (team builder type-ahead: Enter on a new name creates
  the player), or from the Players screen. Names are trimmed, non-empty, and unique
  case-insensitively among non-archived players.
- Rename and archive are supported. Archived players are hidden from pickers but stay in history.
  Players are never hard-deleted while referenced by a game.
- **Stats** (finished games only, computed on demand from game files). Team results are attributed
  to each player on the team: games played, wins (rank 1, ties count), win rate, average round score,
  books per game, times went out, and times went down first. Optionally filtered by preset name.

## 7. Themes

- A theme is a single CSS file that overrides design tokens declared on `:root` in `base.css`
  (`--bg`, `--bg-elevated`, `--text`, `--text-muted`, `--accent`, `--accent-contrast`, `--danger`,
  `--success`, `--font-body`, `--font-display`, `--radius`, `--shadow`, `--leader-glow`, and so on;
  the full list lives in `base.css`).
- `base.css` (Midnight felt) is **always loaded first**; the active theme is layered on top.
  A partial theme is valid: missing tokens fall back to the base values. A theme that parses but
  looks bad (e.g. `--text` equal to `--bg`) can't be prevented, so Settings and the Themes screen
  always offer "Reset to Midnight felt", and the app can be started with `--reset-theme`.
- **Built-in themes (added 2026-12-04):** Midnight felt (the default; `base.css` itself), Ocean
  (navy and sea blue) and Daylight (light: cream and navy; sets `--color-scheme: light`). Ocean and
  Daylight are ordinary theme files in `shared/theme`, compiled into the core
  (`theme::BUILTIN_THEMES`) and layered like an upload. Built-in slugs are reserved: an upload
  named "Ocean" gets `ocean-2`, and an uploaded `themes/ocean.css` from before is moved to a free
  slug when the store opens. Built-in themes can't be deleted.
- Optional metadata header: `/* @name Harbor  @author Jason */`. Without it, the name comes from the
  filename.
- **Upload:** a file picker (Dioxus desktop's `<input type="file">`, which uses `rfd`; the dialog
  plugin in Tauri) chooses a file, and the
  core validates it with `lightningcss`. It rejects files that fail to parse, use `@import`,
  contain `</style`, or reference anything other than `data:` URLs and relative paths (themes must
  work offline and not fetch remote content). Valid files are copied to `themes/<slug>.css`.
  Errors show the parser message.
- **Content-Security-Policy (both apps, including preview iframes):** no remote hosts, e.g.
  `default-src 'self'; img-src 'self' data: <asset>; font-src 'self' data: <asset>;
  style-src 'self' 'unsafe-inline'`. The CSP is the real enforcement point; the core's theme
  validation (decoded CSS tokens, allowlist of `data:` URLs and relative paths, checked in
  every `url()` and every string) is a friendly first check.
- **Theme manager:** a grid of previews. Each preview is an `<iframe srcdoc>` containing
  `preview.html` (a sample mini-scoreboard) + `base.css` + that theme, so previews are isolated from
  each other and from the app. Theme CSS is inserted into preview documents and the app with
  `textContent` (or the DOM), never by string concatenation into HTML. Relative URLs don't resolve
  inside `srcdoc`, so the CSS is inlined and the bundled fonts are referenced with `data:` URLs (or
  each app's asset protocol). Clicking a theme swaps the active `<style>` element immediately and
  persists `active_theme` in settings. Custom themes can be deleted; built-in themes cannot. The other
  app can delete the active theme at any time, so a `ThemeError::NotFound` from `theme_css` means
  "fall back to Midnight felt".

## 8. Screens

1. **Home:** Resume card, New Game, plus links to History, Players & Stats, Rules, Themes, Settings.
2. **New Game:** preset picker → team layout → roster type-ahead slots → Start.
3. **Scoreboard:** ranked teams with leader highlight, round X of Y, the current meld minimum,
   a "Score Round N" button, an expandable round-by-round grid (click a cell to edit that round),
   and Finish Game.
4. **Score Round:** a tab or column per team with the book builder (a fanned row of small playing cards 4–A + a
   Wild card if available, drawn in HTML/CSS with a decorative suit per rank; each book shows
   its card too; per-book 2s/Jokers steppers; derived type and value shown on each book), red 3
   steppers, other table points and held points (each with a counter popover), and went-down-first
   and went-out toggles. Live subtotals; inline validation messages; Save disabled until valid.
5. **Round summary:** an animated reveal of round scores and new standings → Continue, or the
   optional-round prompt, or Finish → a winner screen.
6. **History:** games (date, preset, teams, scores, in-progress tag). A finished game opens a
   read-only scoreboard (rounds still editable); an in-progress game opens the live scoreboard.
   Delete with confirmation.
7. **Players & Stats:** roster management and the stats table.
8. **Rules:** preset list; duplicate; edit form covering every RuleSet field with live `RulesError`
   feedback; delete custom presets (games keep their snapshots).
9. **Themes:** as in §7.
10. **Settings:** active theme, "open data folder" button.

Responsive down to about 768 px wide; narrow layouts stack vertically. Visual default: Midnight felt
(background ≈ `#0f1f1a`, gold accent ≈ `#d4af37`, Inter body, Playfair Display headings, suit motifs,
soft gold glow on the leader).

## 9. Persistence

```
<data_dir>/
├── settings.json        { "schema_version": 1, "data": { active_theme } }
├── roster.json          { "schema_version": 1, "data": { players: [...] } }
├── presets/<id>.json    custom presets only (built-ins live in code)
├── games/<id>.json      one file per game
├── themes/<slug>.css    uploaded themes
└── quarantine/          unreadable files moved here
```

- JSON via `serde`. IDs are UUIDv4 (except the fixed built-in preset ids). Every JSON file is an
  envelope `{ "schema_version": N, "data": ... }` (starting at 1). The loader reads `schema_version` first, before the full
  parse: older versions are migrated, and newer versions return `UnsupportedSchema` and leave the
  file in place (another app on the same data folder may be newer). Saves never overwrite a file
  with a newer schema version. The v1 format is pinned by fixture tests; changing it means bumping
  `SCHEMA_VERSION` and adding a migration.
- **Atomic writes:** write a uniquely named temp file in the same folder, fsync it, then rename it
  over the target (retrying briefly on Windows file locks). The parent folder is not fsynced: a
  power cut can roll back to the previous version, never a torn file.
- **Concurrent apps:** loads return the value plus a `Revision` (a hash of the exact bytes loaded;
  "absent" if there was no file). The UI keeps the revision next to its copy and passes it back
  when saving. If the file's current content differs, the save returns `StoreError::Conflict`
  (offer Reload or Overwrite); if the file was deleted, `StoreError::Deleted` (offer keep or
  discard). Reloading replaces both the copy and its revision. This covers the roster, games and
  custom presets (`load_preset`, `save_preset(rules, expected)`, `save_preset_overwrite`; a new
  preset is saved with `Revision::absent()`). Settings are last-write-wins.
- **Corrupt files:** a file whose version is supported but that fails to parse (including invalid
  UTF-8) is moved to `quarantine/` (with a timestamp prefix) and reported to the UI, which shows a
  toast. Listings return `{ items, quarantined, newer }`, skip files that vanish mid-scan, and the
  app keeps running.

## 10. Error handling

`hkf-core` uses `thiserror` enums:

- `ValidationIssue` — one field-addressable round-entry problem. `validate_round` returns
  `Vec<ValidationIssue>`; a rejected save returns `ValidationError(Vec<ValidationIssue>)`.
- `RulesError` — invalid RuleSet. `validate` returns the first problem, `validate_all` every
  one; `field()` names the part of the RuleSet it belongs to (`RulesField`).
- `BookError` — why a book is invalid (no natural card, too many wilds, …); `field()` says
  whether the face or the wild-card counts need fixing (`BookField`).
- `GameError` — invalid teams, finished game, no such round, `Rules(..)`, `Validation(..)`.
- `RosterError` — `EmptyName`, `DuplicateName`, `NotFound`.
- `StoreError` — `Io`, `Parse`, `Conflict`, `Deleted`, `UnsupportedSchema`, `NotFound`,
  `BuiltinReadOnly` (presets), `InvalidId`, `NoDataDir`, `Rules(..)`, `Theme(..)`.
- `ThemeError` — `Parse`, `ForbiddenImport`, `RemoteUrl`, `ClosesStyleElement`, `BuiltinReadOnly`,
  `NotFound` (I/O failures surface as `StoreError::Io`; store operations wrap theme errors as
  `StoreError::Theme`).

The UIs never panic on these: they show inline messages (validation), toasts (store/theme), or a
conflict dialog. Tauri commands map errors to a serializable `{ kind, message, details }`.

### Known follow-ups for the UI phases

Done in phase 2b: `RuleSet::validate_all()` with `RulesError::field()` → `RulesField`; the
structured `BookError` with `field()` → `BookField` (`Face` or `Wilds`); stable team keys in
New Game; roster and theme changes go through `AppState` (`change_roster`, `switch_theme`);
the rule editor keeps the preset's revision and uses the conflict dialog.

Still open:

- `Game::new` could apply `default_team_name` to blank team names so both apps agree.
- **Tauri error mapping:** `BookLine::Invalid { error }` serializes as the bare code
  (`{"code": "too_many_wilds", "max": 3}`; tagged `code` because `NoBookOfKind` has a `kind`
  field), and `RulesError` isn't `Serialize`. Commands must send each with its `Display` text,
  e.g. `{ field, message }` for rules problems, so the frontend doesn't re-implement the English.
- **Dioxus:** while scoring a round or editing rules the nav and brand links are hidden (their
  Cancel asks first). New Game's team draft can still be left by a nav link without asking.
- **Dioxus:** game screens load their game once per mount (`use_game`). No route in phase 2
  goes from one game or round to another on the same screen; anything that does (e.g.
  next/previous round) must key the screen by `id`/`index` or reload on change.

## 11. Delivery phases

1. `hkf-core` with full tests (no UI).
2. Dioxus app on top of the finished core, in two plans:
   - **2a, playable scorer:** Home (Resume), New Game, Scoreboard, Score Round with the card
     counter, Round summary and winner; Midnight felt; conflict dialog.
   - **2b, the rest:** History, Players & Stats, the Rules editor (with `RuleSet::validate_all`
     and the structured `BookError` from the known follow-ups), the Themes manager, Settings.
3. Tauri app on top of the same core, in two plans (design in §13):
   - **3a, playable scorer:** the shared `hkf-app` crate, `ts-rs` bindings, the command layer,
     and the same screens as 2a.
   - **3b, the rest:** the same screens as 2b, plus CI for both apps.

   **Update 2026-12-04:** Dioxus is the app going forward. The finished Tauri app is kept,
   unchanged, on the `tauri` branch. On master, `apps/tauri`, the `ts` feature and its
   bindings tests, and the Tauri CI job are gone; `hkf-app` stays as the Dioxus app's
   UI-independent logic. §13 describes the Tauri app as it is on that branch.

Each phase gets its own implementation plan.

## 12. Testing

- **Core unit tests:** book type derivation and values (clean, dirty, wild, special, wild limits,
  `allow_wilds`), round score composition, red 3s, both bonuses, held points, required books and the
  went-out check, uniqueness of went-out / went-down-first, optional-round flow, editing a past round
  then recomputing totals, standings with ties, the RuleSet invariants, `count_points`.
- **Golden tests:** a full sample game for each built-in preset with hand-checked totals.
- **Property tests (`proptest`):** totals == Σ round scores; scoring and validation never panic on
  arbitrary entries.
- **Store tests (tempdir):** round-trip for every file type, atomic write, conflict detection,
  quarantine, schema version handling.
- **Theme tests:** metadata parsing; rejection of `@import`, remote URLs, and invalid CSS.
- **Tauri:** integration tests for the command layer (error mapping, round trip through the store).
- **UIs:** a manual smoke checklist per platform; a CI workflow (GitHub Actions) that builds both
  apps and runs all tests on macOS, Linux, and Windows.

## 13. Tauri app design (phase 3; on the `tauri` branch)

Decided when phase 3 started (2026-12-03), after both Dioxus plans shipped.

- **Shared app logic: `crates/hkf-app`.** The UI-independent Rust that the Dioxus app grew in
  `apps/dioxus/src/model/` and that the Tauri app needs as well moves there: `format`, `history`,
  `stats`, `players` (`RosterSession`), `session` (`GameSession`, `SessionError` and the game
  helpers) and, in 3b, the read-only parts of `rules_form` (`summary`, `kind_label`). It depends
  only on `hkf-core` (and its dependencies). `apps/dioxus/src/model/mod.rs` re-exports the moved
  modules, so Dioxus code keeps its `crate::model::…` paths. Form-state helpers that only drive a
  Dioxus widget (`round_draft`, `setup`, `counter`, the rule-editing half of `rules_form`) stay in
  the Dioxus app; the Svelte frontend has its own equivalents in TypeScript, and both send the
  result to the same core functions.
- **Types:** `ts-rs` behind a `ts` feature on `hkf-core` and `hkf-app` (and always on in
  `hkf-tauri`). Bindings are written to `apps/tauri/src/lib/bindings/` and committed; a check
  fails when they are stale. `Points`/`i64` map to `number`.
- **Backend: `apps/tauri/src-tauri` (crate `hkf-tauri`), its own Cargo workspace.** Tauri 2
  (2.13). It can't be a member of the root workspace: Dioxus 0.7 (wry 0.53) needs
  `webkit2gtk-sys` 2.0 and Tauri 2.13 (wry 0.58) needs 3.x, and both declare
  `links = "web_kit2"`, so Cargo refuses to put them in one lockfile. The root `Cargo.toml`
  excludes it; it has its own `Cargo.lock` and `target/`, and uses `hkf-core` and `hkf-app` as
  path dependencies. Its commands run with `--manifest-path apps/tauri/src-tauri/Cargo.toml`.
  Thin `#[tauri::command]` functions over `hkf-core`/`hkf-app`; managed state is the `Store` and
  the `RosterSession` (behind a `Mutex`). Commands are plain functions of
  (state, arguments) so integration tests call them directly against a temp store, without a
  window.
- **Games: the frontend holds the copy and its revision** (spec §9). `load_game(id)` returns
  `Loaded<Game>`. `change_game(game, revision, change)` applies one `GameChange`
  (`RecordRound`, `EditRound`, `Finish`, … one variant per mutation the Dioxus screens make)
  through the core, saves with the revision and returns the new `Loaded<Game>`. A conflict or
  delete comes back as an error whose `details` carry the changed game, so the conflict dialog
  can Overwrite (`overwrite_game`) or Reload (`load_game`). Scoring never runs in TypeScript:
  `preview_round(rules, entries)` returns the live scores and validation issues, and
  `count_points` serves the card counter.
- **Errors:** every command returns `Result<T, CommandError>`, serialized as
  `{ kind, message, details }`. `kind` is a snake_case code (`conflict`, `deleted`, `not_found`,
  `validation`, `rules`, `roster`, `game`, `theme`, `unsupported_schema`, `builtin_read_only`,
  `store`); `message` is the `Display` text (so the frontend never re-implements English);
  `details` is optional structured data (validation issues; rules problems as
  `{ field, message }`; the pending game for `conflict`/`deleted`).
- **Frontend: `apps/tauri/` — Svelte 5 (runes) + TypeScript 6 + Vite 8**, no SvelteKit. A small
  hash router (no dependency). Screens copy the Dioxus app's markup, class names and wording, so
  `shared/theme/base.css` (imported by Vite from `shared/theme/`) styles both apps identically,
  and the Dioxus screen is the reference for behaviour. Fonts are the same bundled woff2 files.
  Unit and component tests use Vitest + jsdom + `@testing-library/svelte`, with Tauri's
  `mockIPC` standing in for the backend.
- **CSP** in `tauri.conf.json`, equivalent to the Dioxus one (no remote hosts; Tauri adds its
  own IPC and asset sources).
- **Live check:** like the Dioxus `live_check` example, a `live-check` cargo feature makes the
  app run a script in the real window, report fonts, CSP violations and a click-through, and exit.
- **Toolchain:** npm (lockfile committed); the Tauri CLI is an npm dev dependency
  (`@tauri-apps/cli`), not a `cargo install`. `cargo build` of `hkf-tauri` needs the built
  frontend (`npm run build` in `apps/tauri`) because Tauri embeds it.


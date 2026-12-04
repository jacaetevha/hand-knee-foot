# Tauri app, part 1 (playable scorer) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Tasks are grouped into four **batches**; one implementer subagent does a whole batch, task by task, committing after each.

**Goal:** A Tauri 2 desktop app that scores a whole game exactly like the Dioxus app's part 1: Home with Resume and New game, New Game, Scoreboard, Score Round with the card counter, Round summary and winner, the conflict dialog and toasts, in Midnight felt plus the active theme, on the same data folder as the Dioxus app.

**Architecture:** The UI-independent Rust that the Dioxus app grew (`format`, `history`, `stats`, `players`, `session`, plus the theme helpers) moves into a new crate `crates/hkf-app`; Dioxus re-exports it and keeps its paths. `hkf-core` (and `hkf-app`) gain a `ts` feature that derives `ts_rs::TS`, so the TypeScript types are generated, committed, and checked for staleness. `apps/tauri/src-tauri` (crate `hkf-tauri`) is a thin command layer: plain functions of `(&AppState, args)` in `api.rs`, wrapped by `#[tauri::command]`s in `commands.rs`, every one returning `Result<T, CommandError>` (`{ kind, message, details }`). The frontend (`apps/tauri/src`) is Svelte 5 (runes) + TypeScript 6 + Vite 8 with a tiny hash router; it holds each game and its revision, sends one `GameChange` at a time, and never scores anything itself (`preview_round`, `count_points` and `game_view` do). Screens copy the Dioxus markup, class names and wording, so `shared/theme/base.css` styles both apps identically.

**Tech Stack:** Rust 2024; Tauri 2.13.0 + tauri-build 2.8.0 (MSRV 1.92); ts-rs 12.0.1; Svelte 5.60.1, @sveltejs/vite-plugin-svelte 7.3.3, Vite 8.4.1, TypeScript 6.0.3, svelte-check 4.7.9, @tsconfig/svelte 5.0.9; Vitest 5.1.2, jsdom 31.0.1, @testing-library/svelte 5.4.2; @tauri-apps/api and @tauri-apps/cli 2.13.0. Node ≥ 22.22.2 (or ≥ 24.15) with npm.

**Spec:** `docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md` (§2, §4, §5, §7, §8.1–§8.5, §9, §10, §11, **§13**). The behavioural and visual reference is the Dioxus app: `apps/dioxus/src` (part 1 screens). Part 3b (History, Players & Stats, Rules, Themes, Settings, CI for both apps) gets its own plan.

---

## Before you start

- Work on the plan's branch: `git switch phase3a-tauri` (it exists; it holds this plan). Check with `git branch --show-current`.
- **Linux** needs the webview libraries the Dioxus app already needs: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev`. If the Tauri build asks for more, Tauri's documented list is `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`. macOS and Windows need nothing extra.
- **Node.js 22.22.2 or newer** (24.x from 24.15) with npm: jsdom 31.0.1 needs `^22.22.2 || ^24.15.0 || >=26` (Vite 8 and Vitest 5 need less). All frontend commands run in `apps/tauri`.
- **This plan gives signatures, shapes and behaviour, not finished code.** Where a file mirrors a Dioxus file, the Dioxus file is the reference: same markup structure, same class names, same user-visible wording, character for character (including `…`, `“ ”`, `＋`, `−`, `✕`). Where this plan quotes wording, it is copied from the Dioxus source.
- **Tests first.** Each task names its tests and what they assert. Write them, watch them fail, then implement.
- Stage files **by explicit path** as each Commit step shows. Never `git add -A` or `git add .`. Every commit message ends with a blank line and `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; the Commit steps use a second `-m` for that.
- **Two Cargo workspaces** (see the first surprise below). The root one (`hkf-core`, `hkf-app`, `hkf-dioxus`) is checked with the usual commands; the Tauri one with `--manifest-path apps/tauri/src-tauri/Cargo.toml`, spelled out in full in every command below.
- On a **fresh clone with no `npm install`**, all of these pass (the Tauri build writes a placeholder page when the frontend hasn't been built, see the surprises):
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`
  - `cargo test --workspace --locked`
  - `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check`
  - `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings`
  - `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`
- Frontend commands (in `apps/tauri`): `npm ci` (install from the lockfile), `npm run check` (svelte-check, types and Svelte warnings, `--fail-on-warnings`), `npm test` (Vitest, once), `npm run build` (Vite → `apps/tauri/dist`).
- **Build order for a real run:** `npm ci` and `npm run build` in `apps/tauri`, then `cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml`. **For the live check:** the same `npm run build`, then `cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml --features live-check`. Cargo rebuilds the app when `dist` changes (Tauri's codegen `include_bytes!`s every asset it embeds).
- After the last task: the root workspace runs **186** tests (1 ignored), `hkf-tauri` runs **33**, and `npm test` runs **56**.

## Things that will surprise you

- **Dioxus and Tauri can't share one Cargo workspace.** Dioxus 0.7.10 pulls `wry 0.53` → `webkit2gtk-sys =2.0.1`; Tauri 2.13 pulls `wry 0.58` → `webkit2gtk-sys ^3`. Both declare `links = "web_kit2"`, so Cargo refuses to resolve one lockfile with both ("only one package in the dependency graph may specify the same links value"), on every platform. Spec §13 says "a workspace member"; this plan makes `apps/tauri/src-tauri` **its own workspace** (a `[workspace]` table in its `Cargo.toml`, its own committed `Cargo.lock`, its own `target/`), and the root `Cargo.toml` lists it under `exclude`. `hkf-core` and `hkf-app` are path dependencies of both. Root `cargo fmt/clippy/test --workspace` never see `hkf-tauri`; use the `--manifest-path` commands. (`cargo fmt --manifest-path … --all` also checks the path dependencies, which is harmless.)
- **Tauri 2.13 needs Rust 1.92** (`rust-version` in its manifest), so `hkf-tauri` says `rust-version = "1.92"`; the root crates stay at 1.89. Its lockfile resolves "to highest Rust 1.92 compatible versions".
- **`tauri::generate_context!()` fails to compile when `frontendDist` is missing**: the proc macro panics with "The `frontendDist` configuration is set to `"../dist"` but this path doesn't exist" (`tauri-codegen` 2.8.0, `context.rs`). In a build without the `custom-protocol` feature (every `cargo build/test/run` here) and with **no `devUrl`** configured, it embeds `frontendDist` and serves it at `tauri://localhost` (checked in a real window). So `build.rs` writes a placeholder `apps/tauri/dist/index.html` when the folder has no `index.html` (`dist/` is gitignored), and `npm run build` replaces it (Vite empties `outDir` first). A window showing "Frontend not built" means exactly that.
- **No `devUrl`, no `tauri dev`.** This plan never starts a Vite dev server; the app always runs the built `dist`. (`@tauri-apps/cli` is still a dev dependency, as §13 says; Task 3 uses it to make the icons.)
- **Never put a `<style>` element in `index.html`.** Tauri adds a `'nonce-…'` to `style-src` for every `<style>` it finds in an asset, and a browser ignores `'unsafe-inline'` once a nonce is present, which would block the theme's `<style id="active-theme">`. The theme element is created by `applyThemeCss` in JavaScript instead (Task 6). The live check asserts the theme's `--accent` really applies.
- **`WebviewWindow::eval` is not subject to the page's CSP** (unlike Dioxus's `document::eval`), so the live check needs no `'unsafe-eval'`. Its script reports back with `window.__TAURI_INTERNALS__.invoke('live_check_report', …)`; app-defined commands are allowed for every window without a capability entry.
- **ts-rs: never use `#[ts(export)]`.** It generates a test per type that writes into a crate-local `./bindings/` on every `cargo test`. Bindings are written only by `tests/bindings.rs` in `hkf-tauri`, with `Config::new().with_large_int("number")` (that maps every `i64`/`u64`, i.e. `Points`, to `number`, as spec §2 requires, without an attribute on each field) and `with_out_dir(...)`. `HKF_WRITE_BINDINGS=1` rewrites them; otherwise the test fails when they are stale.
- **ts-rs warns about `#[serde(transparent)]`** ("failed to parse serde attribute … It will be ignored") on the id newtypes and `Revision`; the output is still right (`GameId = string`, `Revision = string | null`). The `no-serde-warnings` feature silences it.
- **Generated shapes worth knowing:** `BookLine = { "status": "valid" } & BookValue | { "status": "invalid", error: BookError }`; `BookFace = { "kind": "rank", "rank": Rank } | { "kind": "wild" }`; `Rank` is `"four" | … | "ace"`; `Option<T>` is `T | null`; `DateTime<Utc>` is `string`; `Loaded<T>` and `Listing<T>` stay generic.
- **Cargo 1.100 warns about unused dependencies** (`cargo::unused_dependencies`). Add a dependency in the task that first uses it, as the Files lists below do.
- **`tests/common/mod.rs` needs `#![allow(dead_code)]`**: each integration-test file compiles it separately and uses only some helpers, and clippy runs with `-D warnings`.
- **@testing-library/svelte needs its Vite plugin** (`svelteTesting()` from `@testing-library/svelte/vite`) for automatic cleanup between tests and for Svelte's browser build under Vitest; without it, the second test in a file sees the first test's DOM. Import `defineConfig` from `vitest/config` so the `test` key type-checks.
- **`mockIPC` handlers that throw make `invoke` reject with exactly the thrown value**, so tests throw `CommandError` objects. Call `clearMocks()` after each test.
- **No `@testing-library/jest-dom`, and no other added dependency.** Assert on DOM properties: `(button as HTMLButtonElement).disabled`, `el.textContent`, `el.classList.contains(...)`, `el.getAttribute("href")`, `screen.queryByText(...) === null`.
- **Every command a test triggers must be answered by its `mockBackend`.** Unknown commands throw, and an unhandled rejection fails the Vitest run even when the assertions passed. Each test below lists the commands its mock must answer; a test that must *not* trigger a command (e.g. `preview_round` on the "can't be scored" page) leaves it out on purpose.
- **Pass `$state.snapshot(x)` (not the proxy) to every `api.*` call** that takes state (games, entries, drafts, counts), so the arguments that cross IPC, and that mocked-argument assertions see, are plain values.
- **TypeScript 7.0.2 is the newest, but svelte-check 4.7.9 accepts only TS ^5 or ^6**, so TypeScript is pinned to 6.0.3.
- **Svelte 5 runes outside components need `.svelte.ts` files** (`router.svelte.ts`, `toasts.svelte.ts`, `app.svelte.ts`, `game.svelte.ts`). `$state` works on class fields. Don't use TypeScript `enum`s in `.svelte` files.
- **Tauri turns camelCase argument keys into snake_case parameter names.** Every command argument here is one word (`id`, `game`, `revision`, `change`, `rules`, `teams`, `entries`, `values`, `piles`, `name`), so the JS keys and Rust names match.
- **Synchronous `#[tauri::command]`s run on the main thread.** That's fine for these small JSON files; don't add `async` without a reason.
- **Mutexes in `AppState` must never panic**: lock with `.lock().unwrap_or_else(std::sync::PoisonError::into_inner)`.

## File map

```
Cargo.toml                                   + crates/hkf-app member, exclude apps/tauri/src-tauri
.gitignore                                   + apps/tauri/{node_modules,dist}, src-tauri/{target,gen}
crates/hkf-core/Cargo.toml, src/*.rs         ts feature: #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
crates/hkf-core/tests/ts.rs                  binding shapes (runs with --features ts)
crates/hkf-app/                              NEW: format history stats players session theme (moved from Dioxus)
apps/dioxus/Cargo.toml, src/model/mod.rs     re-export hkf-app modules
apps/dioxus/src/theme.rs, src/main.rs        theme helpers now come from hkf-app
apps/tauri/
  package.json package-lock.json index.html vite.config.ts tsconfig.json app-icon.svg
  src/
    main.ts fonts.css App.svelte App.test.ts
    lib/        api.ts format.ts cards.ts counter.ts inputs.ts players.ts setup.svelte.ts roundDraft.ts
                router.svelte.ts toasts.svelte.ts app.svelte.ts game.svelte.ts (+ *.test.ts)
    lib/bindings/*.ts                        generated by hkf-tauri tests/bindings.rs, committed
    components/ Stepper PointsInput CountedPoints PlayerPicker ConflictDialog ConflictResolver
                Toasts LoadFailed NotFound Brand (.svelte, + *.test.ts)
    screens/    Home NewGame Scoreboard Standings RoundSummary ScoreRound TeamColumn BookRow (+ tests)
    test/       fixtures.ts presets.json (generated)
  src-tauri/                                 NEW workspace, crate hkf-tauri
    Cargo.toml Cargo.lock build.rs tauri.conf.json capabilities/default.json icons/*
    src/  main.rs lib.rs data.rs state.rs error.rs view.rs change.rs api.rs commands.rs live_check.rs
    tests/ common/mod.rs data.rs config.rs startup.rs games.rs scoring.rs roster.rs errors.rs bindings.rs
README.md, docs/smoke-test.md                + the Tauri app
.gitattributes                               LF for the generated bindings and presets fixture
```

## Batches

| Batch | Tasks | What one implementer does in one go |
|---|---|---|
| A — shared Rust | 1, 2 | Extract `hkf-app`; the `ts` feature. Root workspace only. |
| B — Tauri backend | 3, 4, 5 | The Tauri workspace and skeleton, the command layer with its integration tests, the generated bindings. |
| C — frontend foundations | 6, 7 | TS modules (api, router, toasts, app state, forms, game handle) and the shared components. |
| D — screens and shipping | 8, 9, 10, 11, 12 | Shell + Home + New Game, Scoreboard + Summary, Score Round, the live check and docs, then the real-window check. |

---

## Tasks

### Task 1: `hkf-app`: the shared app logic (Batch A)

Spec §13. Move `format`, `history`, `stats`, `players` (`RosterSession`) and `session` (`GameSession`, `SessionError`, `latest_in_progress`, `record`, `player_names`, `team_label`, `round_progress`) out of `apps/dioxus/src/model/` into `crates/hkf-app`, unchanged except for their `use` paths. **Decision beyond §13:** the theme helpers `apply_theme` and `active_theme_css` (now in `apps/dioxus/src/theme.rs`) and the body of `--reset-theme` (now `reset_theme` in `apps/dioxus/src/main.rs`) are UI-independent and the Tauri app needs the same wording, so they move to `hkf_app::theme` too. The Dioxus app keeps every `crate::model::…` and `theme::…` path through re-exports and behaves exactly as before.

**Files:**
- Modify: `Cargo.toml`, `Cargo.lock`
- Create: `crates/hkf-app/Cargo.toml`, `crates/hkf-app/src/lib.rs`, `crates/hkf-app/src/theme.rs`
- Move (`git mv`): `apps/dioxus/src/model/{format,history,stats,players,session}.rs` → `crates/hkf-app/src/`
- Modify: `apps/dioxus/Cargo.toml`, `apps/dioxus/src/model/mod.rs`, `apps/dioxus/src/theme.rs`, `apps/dioxus/src/main.rs`

- [ ] **Step 1: Move the files**

```bash
mkdir -p crates/hkf-app/src
for m in format history stats players session; do git mv apps/dioxus/src/model/$m.rs crates/hkf-app/src/$m.rs; done
sed -i 's/crate::model::/crate::/g' crates/hkf-app/src/*.rs
```

(On macOS use `sed -i ''`.) That is the only change inside the moved files: `history.rs` and `stats.rs` refer to `crate::format` and `crate::session` afterwards.

- [ ] **Step 2: Create `crates/hkf-app/Cargo.toml` with exactly this**

```toml
[package]
name = "hkf-app"
version = "0.1.0"
edition = "2024"
rust-version = "1.89"
description = "UI-independent app logic shared by the Dioxus and Tauri apps"

[dependencies]
hkf-core = { path = "../hkf-core" }
chrono = "0.4"

[dev-dependencies]
tempfile = "3"
```

No `workspace = true` inheritance anywhere: the Tauri workspace uses this crate as a path dependency too.

- [ ] **Step 3: Create `crates/hkf-app/src/lib.rs`**

A crate doc comment ("App logic shared by both UIs: sessions with store revisions, display helpers, history and stats rows, theme loading. Plain Rust, no UI dependencies.") and `pub mod format; pub mod history; pub mod players; pub mod session; pub mod stats; pub mod theme;`.

- [ ] **Step 4: Write the tests for `crates/hkf-app/src/theme.rs` first**

Move the two store-backed tests out of `apps/dioxus/src/theme.rs` unchanged: `applying_a_theme_remembers_it_and_a_missing_one_changes_nothing` and `missing_theme_falls_back_with_a_message`. Add one:

- `reset_theme_goes_back_to_midnight_felt`: open a temp store, `import_theme("ocean.css", ":root { --accent: #3fa7d6; }")`, `apply_theme(&store, &ocean.slug)`, then `reset_theme(&store)` is `Ok(())` and `store.load_settings().unwrap().0.active_theme == BUILTIN_THEME_SLUG`.

- [ ] **Step 5: Implement `crates/hkf-app/src/theme.rs`**

Module doc: "Loading and switching the active theme (spec §7), shared by both apps." Public items:

```rust
pub fn apply_theme(store: &Store, slug: &str) -> Result<String, StoreError>;       // moved as is
pub fn active_theme_css(store: &Store, slug: &str) -> (String, Option<String>);    // moved as is
/// `--reset-theme`: back to Midnight felt, for a theme that made the app unusable.
pub fn reset_theme(store: &Store) -> Result<(), StoreError>;
```

`reset_theme` is the body of Dioxus `main.rs`'s `reset_theme` without the `eprintln!`: load settings, set `active_theme = BUILTIN_THEME_SLUG`, `save_settings`. The messages in `active_theme_css` stay byte for byte (`Theme “{slug}” is gone, so Midnight felt is back.`, `Couldn't load theme “{slug}”: {e}`).

- [ ] **Step 6: Point the Dioxus app at `hkf-app`**

- `Cargo.toml` (root): `members = ["crates/hkf-core", "crates/hkf-app", "apps/dioxus"]`.
- `apps/dioxus/Cargo.toml`: add `hkf-app = { path = "../../crates/hkf-app" }` under `hkf-core`.
- `apps/dioxus/src/model/mod.rs`: keep the doc comment; replace the five moved `pub mod` lines with `pub use hkf_app::{format, history, players, session, stats};` and keep `pub mod counter; pub mod round_draft; pub mod rules_form; pub mod setup;`.
- `apps/dioxus/src/theme.rs`: delete `apply_theme`, `active_theme_css` and the two moved tests; add `pub use hkf_app::theme::{active_theme_css, apply_theme};` and drop the imports that become unused (`StoreError`, `ThemeError`, `Store`, `BUILTIN_THEME_SLUG`). `state.rs` keeps calling `theme::active_theme_css` / `theme::apply_theme`.
- `apps/dioxus/src/main.rs`: `reset_theme` keeps its signature and `eprintln!("hand-knee-foot: couldn't reset the theme: {e}")`, but calls `hkf_app::theme::reset_theme(store)`; drop the `BUILTIN_THEME_SLUG` import.

- [ ] **Step 7: Run the tests**

Run: `cargo test --workspace`
Expected: all pass, **186** in total across the test binaries it runs, 1 ignored (`write_snapshots`): `hkf-core` 112, `hkf-app` 22, `hkf-dioxus` 52. (Before this task: 185 = 112 + 73. The 21 moved tests now run in `hkf-app`, plus `reset_theme_goes_back_to_midnight_felt`.)

- [ ] **Step 8: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings`
Expected: no output from fmt, clippy ends with `Finished`, exit 0. (`--locked` works because Step 7 already updated `Cargo.lock`.)

- [ ] **Step 9: Commit**

```bash
git add Cargo.toml Cargo.lock crates/hkf-app apps/dioxus/Cargo.toml apps/dioxus/src/model apps/dioxus/src/theme.rs apps/dioxus/src/main.rs
git commit -m "refactor: move the shared app logic into the hkf-app crate" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

(`git add apps/dioxus/src/model` stages the five deletions and the new `mod.rs`.)

### Task 2: Core: TypeScript bindings behind a `ts` feature (Batch A)

Spec §2, §13. Every public serde type in `hkf-core` derives `ts_rs::TS` when the `ts` feature is on. Nothing is exported here (that's `hkf-tauri`'s job, Task 5); this task proves the shapes.

**Files:**
- Modify: `crates/hkf-core/Cargo.toml`, `Cargo.lock`
- Modify: `crates/hkf-core/src/{book,cards,error,game,ids,roster,rules,scoring,stats,store,theme}.rs`
- Create: `crates/hkf-core/tests/ts.rs`
- Modify: `crates/hkf-app/Cargo.toml`

- [ ] **Step 1: Write the test `crates/hkf-core/tests/ts.rs`**

The file starts with `#![cfg(feature = "ts")]` (so the root workspace, which never enables `ts`, compiles it to an empty test binary). One test, `bindings_follow_the_serde_shapes`, with `let cfg = ts_rs::Config::new().with_large_int("number");` and `TS::export_to_string(&cfg)` on each type, asserting the output **contains**:

| Type | Contains |
|---|---|
| `GameId` | `export type GameId = string;` |
| `Revision` | `export type Revision = string \| null;` |
| `BookFace` | `{ "kind": "rank", "rank": Rank } \| { "kind": "wild" }` |
| `BookLine` | `{ "status": "valid" } & BookValue` |
| `Field` | `{ "kind": "book", index: number, }` |
| `RoundScore` | `total: number` and not `bigint` |
| `Game` | `created_at: string` and `finished_at: string \| null` |

(Without the backslashes: they only escape `|` in this table.)

- [ ] **Step 2: Add the feature**

`crates/hkf-core/Cargo.toml`, under `[dependencies]`:

```toml
ts-rs = { version = "=12.0.1", optional = true, features = ["chrono-impl", "uuid-impl", "no-serde-warnings"] }

[features]
# TypeScript bindings for the Tauri frontend (spec §13).
ts = ["dep:ts-rs"]
```

`crates/hkf-app/Cargo.toml`: add

```toml
[features]
# Forwarded so the Tauri app can ask for bindings through hkf-app (spec §13).
ts = ["hkf-core/ts"]
```

(`hkf-app`'s own row types gain `Serialize` + `TS` in part 3b, when History and Stats cross IPC.)

- [ ] **Step 3: Derive `TS` on every public serde type**

Directly below each `#[derive(… Serialize, Deserialize)]` line of a `pub` type (not the private envelope structs in `store.rs`), add:

```rust
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
```

Exactly these 37: `book.rs` `BookFace BookEntry BookValue BookError BookField`; `cards.rs` `Rank CardValues CardCounts`; `error.rs` `RulesField Field ValidationIssue`; `game.rs` `Team RoundRecord GamePhase Standing Game`; `ids.rs` once inside `macro_rules! uuid_id` and once inside `string_id` (covers `GameId TeamId PlayerId PresetId BookTypeId`); `roster.rs` `Player Roster`; `rules.rs` `Pile RoundRule RedThree BookKind BookType SpecialRank RequiredBook RuleSet`; `scoring.rs` `RoundEntry BookLine RoundScore`; `stats.rs` `PlayerStats`; `store.rs` `Settings Revision Loaded Listing`; `theme.rs` `ThemeMeta`. Leave every `#[serde(...)]` attribute where it is; ts-rs reads them.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p hkf-core --features ts`
Expected: all pass, 113 in total across the test binaries it runs (112 + `bindings_follow_the_serde_shapes`).

Run: `cargo test --workspace`
Expected: all pass, 186 in total, 1 ignored (unchanged: `ts` is off).

- [ ] **Step 5: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo clippy -p hkf-core -p hkf-app --features ts --all-targets --locked -- -D warnings`
Expected: no output from fmt, both clippy runs end with `Finished`, exit 0.

- [ ] **Step 6: Commit**

```bash
git add Cargo.lock crates/hkf-core/Cargo.toml crates/hkf-core/src crates/hkf-core/tests/ts.rs crates/hkf-app/Cargo.toml
git commit -m "feat(core): TypeScript bindings behind a ts feature" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 3: Tauri workspace and skeleton (Batch B)

The `hkf-tauri` crate in its own workspace, opening the same data folder as Dioxus (`HKF_DATA_DIR` or the OS folder), honouring `--reset-theme`, and showing a window with the CSP; plus the npm project, so both halves build and test from here on. No commands yet.

**Files:**
- Modify: `Cargo.toml` (exclude), `.gitignore`
- Create: `apps/tauri/package.json`, `apps/tauri/package-lock.json` (generated), `apps/tauri/index.html`, `apps/tauri/vite.config.ts`, `apps/tauri/tsconfig.json`, `apps/tauri/app-icon.svg`, `apps/tauri/src/main.ts`, `apps/tauri/src/fonts.css`, `apps/tauri/src/App.svelte`, `apps/tauri/src/App.test.ts`
- Create: `apps/tauri/src-tauri/Cargo.toml`, `Cargo.lock` (generated), `build.rs`, `tauri.conf.json`, `capabilities/default.json`, `icons/{32x32.png,128x128.png,128x128@2x.png,icon.png,icon.icns,icon.ico}` (generated), `src/main.rs`, `src/lib.rs`, `src/data.rs`, `tests/data.rs`, `tests/config.rs`

- [ ] **Step 1: Root workspace and ignores**

`Cargo.toml` (root) becomes:

```toml
[workspace]
resolver = "3"
members = ["crates/hkf-core", "crates/hkf-app", "apps/dioxus"]
# The Tauri app is its own workspace: Tauri 2.13 and Dioxus 0.7 link
# different webkit2gtk-sys versions, which one lockfile can't hold.
exclude = ["apps/tauri/src-tauri"]
```

`.gitignore`: append

```
/apps/tauri/node_modules
/apps/tauri/dist
/apps/tauri/src-tauri/target
/apps/tauri/src-tauri/gen
```

- [ ] **Step 2: The npm project**

`apps/tauri/package.json`, exactly:

```json
{
  "name": "hkf-tauri-frontend",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "engines": { "node": "^22.22.2 || ^24.15.0 || >=26" },
  "scripts": {
    "build": "vite build",
    "check": "svelte-check --tsconfig ./tsconfig.json --fail-on-warnings",
    "test": "vitest run",
    "tauri": "tauri"
  },
  "dependencies": {
    "@tauri-apps/api": "2.13.0"
  },
  "devDependencies": {
    "@sveltejs/vite-plugin-svelte": "7.3.3",
    "@tauri-apps/cli": "2.13.0",
    "@testing-library/svelte": "5.4.2",
    "@tsconfig/svelte": "5.0.9",
    "jsdom": "31.0.1",
    "svelte": "5.60.1",
    "svelte-check": "4.7.9",
    "typescript": "6.0.3",
    "vite": "8.4.1",
    "vitest": "5.1.2"
  }
}
```

Then, in `apps/tauri`: `npm install` (writes `package-lock.json`; commit it). From then on, use `npm ci`.

`apps/tauri/vite.config.ts`:

```ts
import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";

export default defineConfig({
  plugins: [svelte(), svelteTesting()],
  clearScreen: false,
  build: { target: "es2022" },
  test: { environment: "jsdom", include: ["src/**/*.test.ts"] },
});
```

`apps/tauri/tsconfig.json`:

```json
{
  "extends": "@tsconfig/svelte/tsconfig.json",
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "lib": ["ES2022", "DOM", "DOM.Iterable"],
    "types": ["vite/client"],
    "strict": true,
    "noEmit": true,
    "skipLibCheck": true,
    "resolveJsonModule": true,
    "verbatimModuleSyntax": true,
    "isolatedModules": true
  },
  "include": ["src/**/*.ts", "src/**/*.svelte", "vite.config.ts"]
}
```

`apps/tauri/index.html`: `<!doctype html>`, `<html lang="en">`, head with `<meta charset="UTF-8" />`, the viewport meta, `<title>Hand, Knee &amp; Foot</title>`, **no `<style>`**; body `<div id="app"></div><script type="module" src="/src/main.ts"></script>`.

`apps/tauri/src/fonts.css`: two `@font-face` rules equivalent to Dioxus `FONT_FACES` (`font-family: "Inter"` / `"Playfair Display"`, `font-style: normal; font-weight: 100 900; font-display: swap;`), with `src: url("../../../shared/theme/fonts/inter-variable.woff2") format("woff2")` and `…/playfair-display-variable.woff2`. Vite copies the fonts into `dist/assets` (served from `'self'`).

`apps/tauri/src/main.ts`: `import "./fonts.css"; import "../../../shared/theme/base.css";` then `mount(App, { target: document.getElementById("app")! })`. Fonts first, then the base, as in Dioxus `Shell`.

`apps/tauri/src/App.svelte` (placeholder until Task 8): `<main class="page"><h1>Hand, Knee & Foot</h1></main>`.

Test `apps/tauri/src/App.test.ts` (replaced in Task 8): `shows the app name` — `render(App)`; `screen.getByRole("heading", { level: 1 })` has text `Hand, Knee & Foot`.

- [ ] **Step 3: Icons**

`apps/tauri/app-icon.svg`, exactly:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <rect width="1024" height="1024" rx="200" fill="#0f1f1a"/>
  <rect x="48" y="48" width="928" height="928" rx="160" fill="none" stroke="#d4af37" stroke-width="24"/>
  <path fill="#d4af37" d="M512 200 C400 340 240 430 240 570 C240 670 330 730 420 710 C460 700 485 680 497 660 C490 730 460 790 400 830 L624 830 C564 790 534 730 527 660 C539 680 564 700 604 710 C694 730 784 670 784 570 C784 430 624 340 512 200 Z"/>
</svg>
```

In `apps/tauri`: `npx tauri icon app-icon.svg -o src-tauri/icons`, then delete what desktop builds don't use: `rm -rf src-tauri/icons/android src-tauri/icons/ios src-tauri/icons/Square*Logo.png src-tauri/icons/StoreLogo.png src-tauri/icons/64x64.png`. Six files stay (a gold spade on felt). `generate_context!` reads `icons/icon.png` on Linux and macOS; Windows builds embed `icon.ico`.

- [ ] **Step 4: The crate**

`apps/tauri/src-tauri/Cargo.toml`:

```toml
[package]
name = "hkf-tauri"
version = "0.1.0"
edition = "2024"
rust-version = "1.92"
description = "Hand & Foot / Hand, Knee & Foot scorer: Tauri app"
publish = false

[lib]
name = "hkf_tauri"
path = "src/lib.rs"

[[bin]]
name = "hand-knee-foot-tauri"
path = "src/main.rs"

[build-dependencies]
tauri-build = { version = "=2.8.0", features = [] }

[dependencies]
hkf-core = { path = "../../../crates/hkf-core", features = ["ts"] }
hkf-app = { path = "../../../crates/hkf-app", features = ["ts"] }
tauri = { version = "=2.13.0", features = [] }

[dev-dependencies]
serde_json = "1"
tempfile = "3"

[features]
# Runs a check script in the real window and exits (Task 11).
live-check = []

# Its own workspace (see the root Cargo.toml).
[workspace]
```

`apps/tauri/src-tauri/build.rs`: if `../dist/index.html` doesn't exist, create `../dist` and write this placeholder (one line):

```html
<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Hand, Knee &amp; Foot</title></head><body><h1>Frontend not built</h1><p>Run <code>npm ci</code> and <code>npm run build</code> in <code>apps/tauri</code>, then build again.</p></body></html>
```

then `println!("cargo:rerun-if-changed=../dist/index.html");` and `tauri_build::build()`. A doc comment explains why (the `generate_context!` panic).

`apps/tauri/src-tauri/tauri.conf.json`, exactly:

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "Hand, Knee & Foot",
  "version": "0.1.0",
  "identifier": "com.handkneefoot.scorer",
  "build": {
    "frontendDist": "../dist",
    "beforeBuildCommand": "npm run build"
  },
  "app": {
    "windows": [
      {
        "label": "main",
        "title": "Hand, Knee & Foot",
        "width": 1180,
        "height": 820,
        "minWidth": 768,
        "minHeight": 560,
        "backgroundColor": "#0f1f1a"
      }
    ],
    "security": {
      "csp": "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'"
    }
  },
  "bundle": {
    "active": false,
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.icns", "icons/icon.ico"]
  }
}
```

The window matches Dioxus `main.rs` (title, 1180×820, minimum 768×560, background `#0f1f1a`). The CSP is Dioxus `theme::CSP` without what only the Dioxus bridge needs (`'unsafe-inline'` scripts, `ws://127.0.0.1:*`); Tauri adds nonces for its own scripts. The app's data folder comes from `hkf-core` (`ProjectDirs("", "", "HandKneeFoot")`), not from `identifier`, so both apps share it.

`apps/tauri/src-tauri/capabilities/default.json`: `{"$schema": "../gen/schemas/desktop-schema.json", "identifier": "default", "description": "The main window", "windows": ["main"], "permissions": ["core:default"]}`.

`src/data.rs` (module doc: "Where the data lives: `HKF_DATA_DIR`, or the OS data folder shared with the Dioxus app (spec §2), and `--reset-theme`."):

```rust
/// `Some(dir)` (the value of `HKF_DATA_DIR`) opens that folder; `None` the OS data folder.
pub fn open_store(data_dir: Option<std::ffi::OsString>) -> Result<Store, StoreError>;
/// True when `--reset-theme` is among the arguments.
pub fn wants_reset_theme(args: impl IntoIterator<Item = String>) -> bool;
```

`src/lib.rs`: crate doc ("The Tauri app: thin commands over `hkf-core` and `hkf-app`."), `pub mod data;` and `pub fn run()` mirroring `apps/dioxus/src/main.rs`: `data::open_store(std::env::var_os("HKF_DATA_DIR"))`, on error `eprintln!("hand-knee-foot: can't open the data folder: {e}")` and `std::process::exit(1)`; if `data::wants_reset_theme(std::env::args())`, `hkf_app::theme::reset_theme(&store)` and on error `eprintln!("hand-knee-foot: couldn't reset the theme: {e}")`; then `tauri::Builder::default().run(tauri::generate_context!()).expect("error while running the app")`. (The store is managed from Task 4 on; here it is opened and dropped, which proves the folder and the flag work.)

`src/main.rs`: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` and `fn main() { hkf_tauri::run() }`.

- [ ] **Step 5: Tests**

`tests/data.rs`:
- `hkf_data_dir_wins`: `open_store(Some(tmp.path().into()))` → `store.root() == tmp.path()` and `tmp.path().join("games")` exists.
- `reset_theme_flag_is_found_among_the_args`: `["hand-knee-foot-tauri", "--reset-theme"]` → true; `["hand-knee-foot-tauri"]` → false.

`tests/config.rs` (parse `include_str!("../tauri.conf.json")` with `serde_json::Value`):
- `csp_allows_nothing_remote`: the CSP string contains `style-src 'self' 'unsafe-inline'`, `font-src 'self' data:` and `connect-src 'self' ipc: http://ipc.localhost`; contains no `https:`, no `unsafe-eval`, no `*`; and `http://` appears exactly once (the IPC host).
- `window_matches_the_dioxus_app`: `app.windows[0]` has label `main`, title `Hand, Knee & Foot`, width 1180, height 820, minWidth 768, minHeight 560.

- [ ] **Step 6: Build and run the tests**

Run: `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: the first build takes a few minutes (it writes `Cargo.lock` and `apps/tauri/dist/index.html`); all pass, 4 in total across the test binaries it runs.

Run (in `apps/tauri`): `npm run check && npm test && npm run build`
Expected: svelte-check `0 ERRORS 0 WARNINGS`; Vitest `Tests  1 passed (1)`; Vite lists `dist/index.html`, one `.css`, one `.js` and the two `.woff2` fonts under `dist/assets/`.

Run: `cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: a "Hand, Knee & Foot" window on felt green with the gold serif heading "Hand, Knee & Foot". Close it.

- [ ] **Step 7: Format and lint**

Run: `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings && cargo metadata --format-version 1 --no-deps > /dev/null`
Expected: exit 0 (the last command proves the root workspace still resolves with the `exclude`).

- [ ] **Step 8: Commit**

```bash
git add Cargo.toml .gitignore apps/tauri/package.json apps/tauri/package-lock.json apps/tauri/index.html apps/tauri/vite.config.ts apps/tauri/tsconfig.json apps/tauri/app-icon.svg apps/tauri/src/main.ts apps/tauri/src/fonts.css apps/tauri/src/App.svelte apps/tauri/src/App.test.ts apps/tauri/src-tauri/Cargo.toml apps/tauri/src-tauri/Cargo.lock apps/tauri/src-tauri/build.rs apps/tauri/src-tauri/tauri.conf.json apps/tauri/src-tauri/capabilities apps/tauri/src-tauri/icons apps/tauri/src-tauri/src apps/tauri/src-tauri/tests
git commit -m "feat(tauri): workspace, window, data folder and frontend skeleton" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 4: The command layer (Batch B)

Spec §9, §10, §13. Every command is a plain function of `(&AppState, args)` in `api.rs`, so the integration tests call it over a temp store without a window; `commands.rs` wraps each in a `#[tauri::command]`. All types that cross IPC derive `Serialize` and/or `Deserialize` and `ts_rs::TS` (exported in Task 5).

**Files:**
- Modify: `apps/tauri/src-tauri/Cargo.toml`, `Cargo.lock`, `src/lib.rs`
- Create: `src/state.rs`, `src/error.rs`, `src/view.rs`, `src/change.rs`, `src/api.rs`, `src/commands.rs`
- Create: `tests/common/mod.rs`, `tests/startup.rs`, `tests/games.rs`, `tests/scoring.rs`, `tests/roster.rs`, `tests/errors.rs`

- [ ] **Step 1: Dependencies**

Add to `[dependencies]`: `serde = { version = "1", features = ["derive"] }`, `chrono = "0.4"`, `ts-rs = { version = "=12.0.1", features = ["no-serde-warnings"] }`.

- [ ] **Step 2: The IPC shapes**

`src/error.rs`:

```rust
/// What every command returns on failure (spec §13): `{ kind, message, details }`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct CommandError {
    pub kind: ErrorKind,
    /// The `Display` text, so the frontend never re-implements the English.
    pub message: String,
    pub details: Option<ErrorDetails>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind { Conflict, Deleted, NotFound, Validation, Rules, Roster, Game, Theme, UnsupportedSchema, BuiltinReadOnly, Store }

/// JSON: `{ "issues": [...] }` | `{ "rules": [...] }` | `{ "pending": Game }`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(untagged)]
pub enum ErrorDetails {
    Issues { issues: Vec<ValidationIssue> },
    Rules { rules: Vec<RulesProblem> },
    /// Our version of the game, for "Overwrite with mine" / "Keep it".
    Pending { pending: Box<Game> },
}

/// A rule-set problem with the field it belongs to (spec §10 follow-up).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RulesProblem { pub field: RulesField, pub message: String }

impl CommandError {
    pub fn roster(message: String) -> Self;   // kind Roster, no details
}
impl From<StoreError> for CommandError { .. }
impl From<GameError> for CommandError { .. }
impl From<SessionError> for CommandError { .. }   // hkf_app::session::SessionError
```

Mapping (message is always `to_string()` of the error mapped):

| Error | kind | details |
|---|---|---|
| `StoreError::Conflict` / `Deleted` | `conflict` / `deleted` | none |
| `StoreError::NotFound` | `not_found` | none |
| `StoreError::UnsupportedSchema` | `unsupported_schema` | none |
| `StoreError::BuiltinReadOnly` | `builtin_read_only` | none |
| `StoreError::Rules(e)` | `rules` | `rules: [{ field: e.field(), message: e.to_string() }]` |
| `StoreError::Theme(_)` | `theme` | none |
| `StoreError::{Io, Parse, InvalidId, NoDataDir}` | `store` | none |
| `GameError::Validation(v)` | `validation` | `issues: v.0` |
| `GameError::Rules(e)` | `rules` | as above |
| any other `GameError` | `game` | none |
| `SessionError::Game(e)` | as `GameError` | |
| `SessionError::Conflict { pending }` | `conflict`, message `This game was changed somewhere else.` | `pending` |
| `SessionError::Deleted { pending }` | `deleted`, message `This game was deleted somewhere else.` | `pending` |
| `SessionError::Store(e)` | as `StoreError` | |

`src/change.rs`:

```rust
/// One change the game screens make (spec §13): Score Round saves a new
/// round or fixes an old one; Scoreboard and the summary finish the game.
/// JSON: `{ "kind": "record_round", "entries": [...] }`,
/// `{ "kind": "edit_round", "index": 0, "entries": [...] }`, `{ "kind": "finish" }`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GameChange {
    RecordRound { entries: Vec<RoundEntry> },
    EditRound { index: usize, entries: Vec<RoundEntry> },
    Finish,
}
impl GameChange {
    /// `Game::record_round`, `Game::edit_round` or `Game::finish`.
    pub fn apply(self, game: &mut Game, now: DateTime<Utc>) -> Result<(), GameError>;
}
```

These are exactly the mutations the Dioxus screens make through `GameHandle::apply`: `score_round.rs` `save` (record when `index == rounds.len()`, edit when `index < rounds.len()`), `scoreboard.rs` `finish`, `round_summary.rs` `finish`. Which round variant to send is decided by the frontend against the copy it sends (Task 6, `roundChange`), which is the same game the change is applied to, as in Dioxus.

`src/view.rs` (all `#[derive(Debug, Clone, PartialEq, Serialize, TS)]` unless noted):

```rust
pub struct ActiveTheme { pub slug: String, pub css: String }      // css "" = Midnight felt
pub struct Startup { pub roster: Roster, pub theme: ActiveTheme, pub notices: Vec<String> }
pub struct Home { pub resume: Option<GameView>, pub notices: Vec<String> }
pub struct Presets { pub presets: Vec<RuleSet>, pub notices: Vec<String> }
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
pub struct NewTeam { pub name: String, pub players: Vec<PlayerId> }
pub struct PlayerAdded { pub id: PlayerId, pub roster: Roster }

/// Everything the game screens show that the core computes (spec §13: no
/// scoring in TypeScript).
pub struct GameView {
    pub id: GameId,
    pub rules_name: String,
    pub phase: GamePhase,
    pub finished: bool,
    /// `hkf_app::session::round_progress`, e.g. "Round 2 of 4 (+1 optional)".
    pub progress: String,
    /// The next round's meld minimum (`Game::current_round_rule`), if any.
    pub meld_minimum: Option<u32>,
    /// In team order.
    pub teams: Vec<TeamView>,
    /// `Game::standings`: ranked, ties share a rank.
    pub standings: Vec<Standing>,
    /// `rounds[i][t]`: round `i`'s total for team `t` (team order), 0 if missing.
    pub rounds: Vec<Vec<Points>>,
    /// `Game::totals`, in team order.
    pub totals: Vec<Points>,
    /// `Game::winners` when finished, else empty.
    pub winners: Vec<TeamId>,
}
pub struct TeamView {
    pub id: TeamId,
    /// `team_label`: the name, or the players, or "Team".
    pub label: String,
    /// `player_names`: "Ann & Bo".
    pub players: String,
}
impl GameView { pub fn new(game: &Game, roster: &Roster) -> Self; }

/// The live score of a round being entered.
pub struct RoundPreview {
    /// Same order as the entries sent.
    pub teams: Vec<TeamPreview>,
    /// `validate_round`: empty means Save may be enabled.
    pub issues: Vec<ValidationIssue>,
}
pub struct TeamPreview { pub score: RoundScore, pub books: Vec<BookPreview> }
/// What `BookLine` doesn't say in words (spec §10 follow-up): one per book.
pub struct BookPreview {
    /// The derived book's kind (rules.book_type(value.book_type).kind); None when invalid.
    pub kind: Option<BookKind>,
    /// For an invalid book, which control to outline: `BookError::field()`.
    pub fix: Option<BookField>,
    /// For an invalid book, `BookError`'s Display text.
    pub error: Option<String>,
}
pub fn preview(rules: &RuleSet, teams: &[TeamId], entries: &[RoundEntry]) -> RoundPreview;
```

`TS` on a struct with a generic-free `Box<Game>` etc. needs nothing special; all field types already derive `TS` through `hkf-core/ts`.

- [ ] **Step 3: State**

`src/state.rs`:

```rust
pub struct AppState {
    pub store: Store,
    pub roster: Mutex<RosterSession>,
    pub theme: Mutex<ActiveTheme>,
    notices: Mutex<Vec<String>>,
    warned_newer_games: AtomicBool,
    warned_newer_presets: AtomicBool,
}
impl AppState {
    /// Mirrors `apps/dioxus/src/state.rs` `AppState::load`: the same
    /// messages, kept as startup notices instead of toasts.
    pub fn load(store: Store) -> Self;
    /// The startup notices, once (later calls get none).
    pub fn take_notices(&self) -> Vec<String>;
    /// `swap(true)`: true the first time only ("newer" notices are said once per run).
    pub fn first_newer_games_notice(&self) -> bool;
    pub fn first_newer_presets_notice(&self) -> bool;
}
```

`load` produces, in this order and with this wording (copied from Dioxus): `The player list was unreadable and was set aside as {file}.` / `Couldn't load players: {e}` (then an empty roster with `Revision::absent()`); `Settings were unreadable and were set aside as {file}.` / `Couldn't load settings: {e}`; then `hkf_app::theme::active_theme_css(&store, &active)`'s message, if any, with the slug falling back to `BUILTIN_THEME_SLUG` exactly as Dioxus does.

- [ ] **Step 4: Write the integration tests first**

`tests/common/mod.rs` (`#![allow(dead_code)]`): `state() -> (TempDir, AppState)`; `players(&AppState, &[&str]) -> Vec<PlayerId>` via `api::find_or_add_player`; `started(&AppState, RuleSet) -> Loaded<Game>`: teams `Ann & Bo` (Ann, Bo) and `Cy & Di` (Cy, Di) via `api::start_game` (the same game as Dioxus `testing::saved_game`); `blank(&Game) -> Vec<RoundEntry>` (one `RoundEntry::empty` per team).

`tests/startup.rs`:
1. `a_new_folder_starts_on_midnight_felt_with_no_players`: `api::startup` → theme `{ slug: "midnight-felt", css: "" }`, empty roster, no notices.
2. `the_active_theme_is_applied`: import `ocean.css` (`:root { --accent: #3fa7d6; }`), `hkf_app::theme::apply_theme`, then a fresh `AppState::load` → theme slug `ocean`, css contains `#3fa7d6`.
3. `a_missing_theme_falls_back_with_a_notice`: `save_settings` with `active_theme: "ocean"` and no file → slug `midnight-felt`, css `""`, notices `["Theme “ocean” is gone, so Midnight felt is back."]`.
4. `notices_are_given_once`: write `not json` to `roster.json` → first `startup` notices contain `The player list was unreadable and was set aside as roster.json.`; a second `startup` has none.

`tests/games.rs`:
5. `home_without_games_has_nothing_to_resume`: `resume` is `None`, no notices.
6. `home_resumes_the_latest_unfinished_game`: `started(HF)` → `resume.id` is that game, `progress == "Round 1 of 4"`, team labels `["Ann & Bo", "Cy & Di"]`.
7. `home_reports_unreadable_and_newer_games`: `games/junk.json` = `not json`, `games/newer.json` = `{"schema_version": 99, "data": {}}` → notices `A saved game was unreadable and was set aside as junk.json.` and `1 saved game(s) are from a newer version of the app and are hidden.`; a second `home` doesn't repeat the "newer" one.
8. `presets_list_both_builtins`: names `["Hand & Foot", "Hand, Knee & Foot"]`, no notices.
9. `starting_a_game_saves_it`: `started(HKF)` → `load_game(id)` equals it (value and revision).
10. `a_game_needs_two_teams`: one `NewTeam` → `kind: game`, message `a game needs at least two teams`.
11. `rule_problems_come_back_by_field`: rules with `name = ""` → `kind: rules`, details `rules: [{ field: Name, message: "the rule set needs a name" }]`.
12. `a_missing_game_is_not_found`: `load_game(GameId::new())` → `kind: not_found`, message ends with `.json not found`.
13. `rounds_are_recorded_edited_and_the_game_finished`: `started(hand_and_foot())`; `RecordRound(blank)` → 1 round; `EditRound { index: 0 }` with a clean King for team 2 → `game_view` totals `[0, 570]`; `Finish` → `finished`, phase `Finished`, `winners == [team 2]`. Each step passes the previous result's value and revision.
14. `an_invalid_round_lists_its_issues`: H&F, team 1 has a Wild book → `kind: validation`, message `the round has 1 problem(s)`, details `issues` with one issue, `field: Book { index: 0 }`, team 1. Nothing saved (`load_game` still has 0 rounds).
15. `a_game_without_rounds_cant_be_finished`: `Finish` → `kind: game`, message `record at least one round before finishing`.
16. `a_stale_copy_is_a_conflict_that_carries_ours`: load two copies; record a round with copy A; record with copy B → `kind: conflict`, message `This game was changed somewhere else.`, details `pending` has 1 round; `overwrite_game(pending)` → `load_game` equals the overwrite's result.
17. `a_deleted_game_can_be_kept`: `store.delete_game(id)`; `Finish` after a round → `kind: deleted`; `overwrite_game(pending)` puts the file back.
18. `the_view_labels_ranks_and_scores`: H&F, round 1: team 1 holds 40, team 2 a clean King → `standings[0] == { team: team 2, total: 570, rank: 1 }`, `standings[1]` is team 1 at −40 rank 2, `rounds == [[-40, 570]]`, `totals == [-40, 570]`, `progress == "Round 2 of 4"`, `meld_minimum == Some(90)`, `players == "Ann & Bo"` for team 1, `winners` empty.

`tests/scoring.rs`:
19. `previews_score_and_validate_like_the_core`: H&F, team 1 a clean 8 and `held_points: 30` → `teams[0].score.total == 540`, `issues` empty, `books[0].kind == Some(Clean)`.
20. `previews_say_what_is_wrong_with_a_book`: H&F; a dirty King with 3 twos and 1 joker → `fix: Some(Wilds)`, `error: "a book may contain at most 3 wild cards"`, `kind: None`; a Wild book → `fix: Some(Face)`, `error: "these rules have no wild-card book"`, and `issues` has an issue for each.
21. `previews_want_one_entry_per_team`: two team ids, an entry for the first only → `issues` contains `ValidationIssue { team: Some(<second team>), field: Field::Entries, message: "this team has no entry" }` (`validate_round` never reports `team: None` for a missing entry).
22. `counting_adds_piles_and_never_goes_negative`: default values, piles `[{ jokers: 1, aces: 2 }, { four_to_seven: 3, black_threes: 1 }]` → 110; `[]` → 0; `joker: -50` with 2 jokers → 0. (Same cases as Dioxus `model/counter.rs`.)

`tests/roster.rs`:
23. `players_are_added_once_and_found_by_name`: `find_or_add_player("Jason")` then `("jason")` → same id; `roster()` has one active player; the second result's roster equals `roster()`.
24. `blank_names_are_refused`: `"   "` → `kind: roster`, message `a player needs a name`.

`tests/errors.rs`:
25. `errors_serialize_as_kind_message_details`: `serde_json::to_value(CommandError::from(StoreError::NotFound("x.json".into())))` equals `{"kind":"not_found","message":"x.json not found","details":null}`; a validation error's `details` has an `issues` array.
26. `game_changes_read_tagged_json`: `{"kind":"finish"}` → `Finish`; `{"kind":"edit_round","index":0,"entries":[]}` → `EditRound { index: 0, entries: [] }`; `{"kind":"record_round","entries":[]}` → `RecordRound`.

- [ ] **Step 5: Implement `api.rs`, `commands.rs`, `lib.rs`**

`src/api.rs` (module doc: "The commands as plain functions of the state, so tests call them without a window."):

```rust
pub fn startup(state: &AppState) -> Result<Startup, CommandError>;
pub fn home(state: &AppState) -> Result<Home, CommandError>;
pub fn list_presets(state: &AppState) -> Result<Presets, CommandError>;
pub fn start_game(state: &AppState, rules: RuleSet, teams: Vec<NewTeam>) -> Result<Loaded<Game>, CommandError>;
pub fn load_game(state: &AppState, id: GameId) -> Result<Loaded<Game>, CommandError>;
pub fn game_view(state: &AppState, game: Game) -> Result<GameView, CommandError>;
pub fn change_game(state: &AppState, game: Game, revision: Revision, change: GameChange) -> Result<Loaded<Game>, CommandError>;
pub fn overwrite_game(state: &AppState, game: Game) -> Result<Loaded<Game>, CommandError>;
pub fn preview_round(rules: RuleSet, teams: Vec<TeamId>, entries: Vec<RoundEntry>) -> Result<RoundPreview, CommandError>;
pub fn count_points(values: CardValues, piles: Vec<CardCounts>) -> Result<u32, CommandError>;
pub fn roster(state: &AppState) -> Result<Roster, CommandError>;
pub fn find_or_add_player(state: &AppState, name: String) -> Result<PlayerAdded, CommandError>;
```

Behaviour, by reference:
- `startup`: current roster, `theme` clone, `take_notices()`.
- `home`: Dioxus `screens::list_games` + `home.rs`: each quarantined file → `A saved game was unreadable and was set aside as {file}.`; newer files (first time only) → `{n} saved game(s) are from a newer version of the app and are hidden.`; a listing error → `Couldn't list saved games: {e}` and no games (never `Err`). `resume` = `latest_in_progress` → `GameView::new` with the current roster.
- `list_presets`: Dioxus `screens::list_presets`: `A rule set was unreadable and was set aside as {file}.`, `{n} rule set(s) are from a newer version of the app and are hidden.` (once), `Couldn't list rule sets: {e}` with `builtin_presets()` (never `Err`).
- `start_game`: Dioxus `new_game.rs` `start`: `Team::new(name, players)` per `NewTeam`, `Game::new(rules, teams, Utc::now())`, `GameSession::create`; return its game and revision.
- `change_game`: `GameSession { game, revision }.update(&store, |g| change.apply(g, Utc::now()))`, errors through `From<SessionError>`.
- `overwrite_game`: `store.save_game_overwrite(&game)`.
- `game_view`: `GameView::new(&game, &roster)`.
- `count_points`: Dioxus `model/counter.rs` `total`: saturating sum of `hkf_core::cards::count_points` per pile, clamped to `0..=u32::MAX`.
- `find_or_add_player`: lock the roster, `RosterSession::find_or_add`; `Err(message)` → `CommandError::roster(message)`; return the id and the roster.

`src/commands.rs`: one `#[tauri::command] pub fn <name>(state: tauri::State<'_, AppState>, …)` per function above (no `state` for `preview_round` and `count_points`), each a one-line call into `api`.

`src/lib.rs`: `pub mod api; pub mod change; pub mod commands; pub mod data; pub mod error; pub mod state; pub mod view;`. `run()` now builds `AppState::load(store)` and calls `.manage(state).invoke_handler(tauri::generate_handler![commands::startup, commands::home, commands::list_presets, commands::start_game, commands::load_game, commands::game_view, commands::change_game, commands::overwrite_game, commands::preview_round, commands::count_points, commands::roster, commands::find_or_add_player])`.

- [ ] **Step 6: Run the tests**

Run: `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: all pass, 30 in total across the test binaries it runs.

- [ ] **Step 7: Format and lint**

Run: `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings`
Expected: no output from fmt, clippy ends with `Finished`, exit 0.

- [ ] **Step 8: Commit**

```bash
git add apps/tauri/src-tauri/Cargo.toml apps/tauri/src-tauri/Cargo.lock apps/tauri/src-tauri/src apps/tauri/src-tauri/tests
git commit -m "feat(tauri): commands, CommandError and game changes over the core" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 5: Generated TypeScript bindings, checked for staleness (Batch B)

Spec §13: bindings in `apps/tauri/src/lib/bindings/`, committed; a check fails when they are stale. The same test keeps the frontend's test fixture of the built-in presets in step with the core.

**Files:**
- Create: `apps/tauri/src-tauri/tests/bindings.rs`
- Create: `.gitattributes`
- Create (generated): `apps/tauri/src/lib/bindings/*.ts`, `apps/tauri/src/test/presets.json`

- [ ] **Step 1: Write `tests/bindings.rs`**

- `fn config(dir: &Path) -> ts_rs::Config` = `Config::new().with_large_int("number").with_out_dir(dir)`.
- `fn export(dir: &Path)` calls `<T as TS>::export_all(&config(dir))` for these roots (dependencies come along): `Game`, `Loaded<Game>`, `Revision`, `GamePhase`, `Standing`, `Roster`, `RuleSet`, `RoundEntry`, `CardValues`, `CardCounts`, `ValidationIssue`, `BookField`, `BookKind`, `RulesField`, `CommandError`, `ErrorKind`, `ErrorDetails`, `RulesProblem`, `GameChange`, `GameView`, `TeamView`, `Startup`, `ActiveTheme`, `Home`, `Presets`, `NewTeam`, `PlayerAdded`, `RoundPreview`, `TeamPreview`, `BookPreview`.
- `bindings_are_up_to_date`: export into a temp dir. If `HKF_WRITE_BINDINGS` is set, delete every `*.ts` in `../src/lib/bindings` (relative to `CARGO_MANIFEST_DIR`), copy the fresh files there and return. Otherwise compare the two sets of file names and each file's bytes; on any difference, panic with the differing names and `TypeScript bindings are stale: run HKF_WRITE_BINDINGS=1 cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --test bindings`.
- `bindings_use_numbers_not_bigint`: no freshly exported file contains `bigint`.
- `presets_fixture_is_up_to_date`: `serde_json::to_string_pretty(&builtin_presets())` + `"\n"` against `../src/test/presets.json`, with the same `HKF_WRITE_BINDINGS` rewrite and the same kind of message.

- [ ] **Step 2: Line endings**

Create `.gitattributes` at the repository root, exactly:

```
# Generated files compared byte for byte by apps/tauri/src-tauri/tests/bindings.rs:
# keep LF on every platform (Windows checkouts would otherwise get CRLF).
apps/tauri/src/lib/bindings/*.ts text eol=lf
apps/tauri/src/test/presets.json text eol=lf
```

- [ ] **Step 3: Generate, then check**

Run: `HKF_WRITE_BINDINGS=1 cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --test bindings`
Expected: 3 passed; `apps/tauri/src/lib/bindings/` holds about 50 `.ts` files (`Game.ts`, `GameView.ts`, `CommandError.ts`, …), each starting `// This file was generated by [ts-rs]`, and `apps/tauri/src/test/presets.json` exists.

Run: `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: all pass, 33 in total across the test binaries it runs.

Run (in `apps/tauri`): `npm run check`
Expected: `0 ERRORS 0 WARNINGS` (the generated files type-check).

- [ ] **Step 4: Format and lint**

Run: `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings`
Expected: exit 0.

- [ ] **Step 5: Commit**

```bash
git add .gitattributes apps/tauri/src-tauri/tests/bindings.rs apps/tauri/src/lib/bindings apps/tauri/src/test/presets.json
git commit -m "feat(tauri): generated TypeScript bindings with a staleness check" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 6: Frontend foundations: IPC, routing, toasts, forms, game handle (Batch C)

The TypeScript twins of the Dioxus form-state helpers (spec §13: `round_draft`, `setup` and `counter` stay in Dioxus; the Svelte app has its own equivalents and sends the result to the same core functions), plus the app-wide state. Types come only from `lib/bindings`. Each module's tests mirror the Dioxus tests named.

**Files (all under `apps/tauri/src`):**
- Create: `lib/api.ts`, `lib/format.ts`, `lib/cards.ts`, `lib/counter.ts`, `lib/inputs.ts`, `lib/players.ts`, `lib/setup.svelte.ts`, `lib/roundDraft.ts`, `lib/router.svelte.ts`, `lib/toasts.svelte.ts`, `lib/app.svelte.ts`, `lib/game.svelte.ts`
- Create tests: `lib/api.test.ts`, `lib/format.test.ts`, `lib/cards.test.ts`, `lib/counter.test.ts`, `lib/players.test.ts`, `lib/setup.test.ts`, `lib/roundDraft.test.ts`, `lib/router.test.ts`, `lib/toasts.test.ts`, `lib/app.test.ts`, `lib/game.test.ts`
- Create: `test/fixtures.ts`

- [ ] **Step 1: `test/fixtures.ts` (no tests of its own)**

- `HF`, `HKF`: the two `RuleSet`s from `./presets.json` (`import presets from "./presets.json"; … as unknown as RuleSet[]`).
- `makeRoster(names: string[]): Roster` with stable fake UUIDs (`00000000-0000-4000-8000-00000000000N`).
- `makeGame(rules: RuleSet, opts?: { rounds?: RoundRecord[]; finished?: boolean }): Game`: teams `Ann & Bo` and `Cy & Di` with fixed ids, fixed ISO timestamps.
- `makeView(game: Game, overrides?: Partial<GameView>): GameView`: phase `needs_round` at `game.rounds.length`, `progress` `"Round 1 of 4"`, team labels = team names, players = names, all totals 0, every standing rank 1, empty `rounds`/`winners`, `meld_minimum` from `game.rules.rounds[game.rounds.length]`. Tests override what they assert on. (Fixtures may hard-code numbers; nothing here scores.)
- `mockBackend(handlers: Record<string, (args: any) => unknown>)`: `mockIPC((cmd, args) => { const h = handlers[cmd]; if (!h) throw new Error(\`unexpected command ${cmd}\`); return h(args); })`.
- `commandError(kind: ErrorKind, message: string, details: ErrorDetails | null = null): CommandError`.

- [ ] **Step 2: Write the tests**

| File | Test | Asserts |
|---|---|---|
| `api.test.ts` | `errorMessage reads command errors, errors and strings` | `errorMessage(commandError("game", "nope")) === "nope"`, `errorMessage(new Error("x")) === "x"`, `errorMessage("y") === "y"` |
| | `isCommandError checks the shape` | true for `{kind, message, details}`, false for `new Error()` and `null` |
| `format.test.ts` | `groups thousands` | Dioxus `format.rs` `groups_thousands` cases except `i64::MIN` |
| | `signs` | Dioxus `signs` cases |
| `cards.test.ts` | `ranks run 4 to A with their labels` | `RANKS` = `["four",…,"ace"]`, `rankLabel` gives `4 5 6 7 8 9 10 J Q K A`; `pileLabel("knee") === "Knee"` |
| `counter.test.ts` | `categories cover every count except red 3s` | the six `CATEGORIES` in Dioxus order with labels `Joker 2 A 8–K 4–7 Black 3`, each reading and writing its own `CardCounts` key |
| | `category values come from the rules` | `value(HF.card_values)` = `50 20 20 10 5 5` |
| `players.test.ts` | `search is case-insensitive and skips archived players` | mirrors `Roster::search` |
| | `exact names are found after trimming` | `findActiveByName(roster, "  ann ")` finds Ann; archived players aren't found |
| `setup.test.ts` | the seven Dioxus `model/setup.rs` tests, same names in words (`layout resizes and keeps what fits`, `custom layouts allow uneven teams and more players`, `team keys are unique and survive removing a team`, `seating a player again moves them`, `problems until ready`, `team names default to players`, `builds teams`) | same assertions; `buildTeams` returns `NewTeam[]` or the first problem string |
| `roundDraft.test.ts` | `new and fromEntries follow team order` | Dioxus `new_and_from_entries_follow_team_order` |
| | `books are added and removed` | Dioxus `books_are_added_and_removed` (wild starts as `book_size` twos) |
| | `going out and down first are exclusive` | Dioxus test of the same name |
| | `issues are split by team and book` | `issuesFor(issues, team)`, `bookIssue(issues, i)` |
| | `roundChange records the next round and edits earlier ones` | index = `rounds.length` → `record_round`; less → `edit_round` with that index; greater → `edit_round` (the core answers "round N has not been played") |
| `router.test.ts` | `parses every route` | `#/`, `""`, `#/new`, `#/game/<uuid>`, `#/game/<uuid>/round/2`, `#/game/<uuid>/summary/0` |
| | `anything else is not found` | `#/game/not-a-uuid`, `#/game/<uuid>/round/x`, `#/nope` → `not_found` |
| | `hrefs round-trip` | `parseRoute(href(r))` equals `r` for each kind |
| `toasts.test.ts` | `info toasts clear themselves after 4 s` | with `vi.useFakeTimers()` |
| | `errors stay until dismissed and only the newest 4 are kept` | |
| `app.test.ts` | `startup applies the theme as text and shows notices` | mock `startup` → `{ roster, theme: { slug: "ocean", css: ":root { --accent: #3fa7d6; }" }, notices: ["x"] }`; after `startApp()`: `document.getElementById("active-theme").textContent` is that CSS, it is a `STYLE` element in `document.head`, `app.roster` is set, `toasts.list` has one error toast `x` |
| `game.test.ts` | `load fills game, revision and view` | mock `load_game`, `game_view` |
| | `a failed load keeps the message` | `load_game` throws `commandError("not_found", "x.json not found")` → `handle.error === "x.json not found"` |
| | `apply saves and refreshes the view` | `change_game` receives `{ game, revision, change }`; afterwards `handle.game`, `revision`, `view` are the new ones; returns true |
| | `a conflict waits for the dialog: mine overwrites, theirs reloads` | `change_game` throws a `conflict` with `details.pending` → `apply` returns false, `pending.kind === "changed"`; `mine()` calls `overwrite_game` with the pending game; for `theirs()`, `load_game` is called and an info toast `Reloaded the saved version.` appears |
| | `other errors become toasts` | `change_game` throws `game` → false, error toast with its message, no `pending` |

That is 32 tests.

- [ ] **Step 3: Implement**

- `lib/api.ts`: `isCommandError(e: unknown): e is CommandError`; `errorMessage(e: unknown): string`; and `api`, one typed wrapper per command: `startup()`, `home()`, `listPresets()`, `startGame(rules, teams)`, `loadGame(id)`, `gameView(game)`, `changeGame(game, revision, change)`, `overwriteGame(game)`, `previewRound(rules, teams, entries)`, `countPoints(values, piles)`, `roster()`, `findOrAddPlayer(name)`, each `invoke<T>("<snake_case name>", { …args })` with the argument names of Task 4.
- `lib/format.ts`: `points(n: number): string`, `signed(n: number): string`, same output as `hkf_app::format` (`4,860`, `-305`, `+1,240`, `0`). Use string grouping, not `toLocaleString`, so the output never depends on the locale.
- `lib/cards.ts`: `RANKS: Rank[]` (Dioxus `Rank::ALL` order), `rankLabel(r)`, `pileLabel(p)` (`model/counter.rs` `pile_label`).
- `lib/counter.ts`: `CATEGORIES: { key: keyof CardCounts; label: string; value(values: CardValues): number }[]` (Dioxus `CardCategory`), `emptyCounts(): CardCounts`.
- `lib/inputs.ts`: `parsePoints(text: string): number` = Dioxus `components/inputs.rs` `parse_points` (digits only; blank → 0; too big → 4294967295).
- `lib/players.ts`: `activePlayers(roster)`, `searchPlayers(roster, query)`, `findActiveByName(roster, name)`, `playerName(roster, id)`: same rules as `hkf_core::roster` (trim, lower-case, `includes`, archived excluded).
- `lib/setup.svelte.ts` (a `.svelte.ts` file: a plain class instance put in `$state` is **not** reactive in Svelte 5, so the class declares its own reactive fields, as `GameHandle` does): `LAYOUTS`, `MAX_TEAMS = 6`, `MAX_PER_TEAM = 3`, `type TeamDraft = { key: number; name: string; seats: (PlayerId | null)[] }`, and `class NewGameDraft` with the fields and methods of Dioxus `model/setup.rs`: `preset = $state<PresetId | null>(null)`, `teams = $state<TeamDraft[]>([])`, a private non-reactive `nextKey` counter, `layout()`, `individuals()`, `addTeam()`, `removeTeam(i)`, `setSeats(i, n)`, `setLayout(t, p)`, `seat(t, s, player)`, `seated(): Set<PlayerId>`, `problems(): string[]`, `teamName(i, roster)`, `buildTeams(roster): NewTeam[] | string`). Default names join with `" & "` and blank teams are `Team N`, as in Dioxus. Methods mutate `this.preset` / `this.teams` (deep `$state` proxies, so `this.teams[i].name = …` and `push` are tracked); screens hold the draft as a plain `const draft = new NewGameDraft(2, 2)`, not wrapped in another `$state`. `setup.test.ts` imports from `./setup.svelte` and runs the class outside a component, which works.
- `lib/roundDraft.ts`: pure functions over `RoundEntry[]` (each returns a new array): `newDraft(teams)`, `fromEntries(teams, existing)`, `editEntry(entries, team, change: (e) => RoundEntry)`, `addBook(rules, entries, team, face)`, `removeBook(entries, team, index)`, `setWentOut(entries, team, on)`, `setWentDownFirst(entries, team, on)`; and `issuesFor(issues, team)`, `bookIssue(issues, index): string | null`, `roundChange(game, index, entries): GameChange`. Same rules as `model/round_draft.rs`.
- `lib/router.svelte.ts`: `type Route = { name: "home" } | { name: "new_game" } | { name: "scoreboard"; id: GameId } | { name: "score_round"; id: GameId; index: number } | { name: "round_summary"; id: GameId; index: number } | { name: "not_found"; path: string }`; `parseRoute(hash)`, `href(route)` (`#/`, `#/new`, `#/game/<id>`, `#/game/<id>/round/<i>`, `#/game/<id>/summary/<i>`), `router = $state({ route })`, `navigate(route)` (sets `router.route` at once and `location.hash`), `startRouter(): () => void` (listens to `hashchange`). Ids must be lower- or upper-case UUIDs; indexes `^\d+$`.
- `lib/toasts.svelte.ts`: Dioxus `state.rs` toasts: `toasts = $state({ list: [] as Toast[] })`, `info(message)` (gone after `INFO_TOAST_MS = 4000`), `error(message)` (stays), `dismiss(id)`; keep the newest 4.
- `lib/app.svelte.ts`: `app = $state({ roster: { players: [] } as Roster, activeTheme: "midnight-felt", ready: false })`; `setRoster(r)`; `applyThemeCss(css)`: find or create `<style id="active-theme">` at the **end** of `document.head` and set its `textContent` (never markup; spec §7); `startApp()`: `api.startup()` → set roster and theme, apply the CSS, each notice as `error(...)`, `ready = true`; a failure becomes an error toast and `ready = true` anyway.
- `lib/game.svelte.ts`: Dioxus `screens/mod.rs` `GameHandle` + `ConflictResolver` logic:

```ts
export type Pending = { kind: "changed" | "deleted"; game: Game };
export class GameHandle {
  readonly id: GameId;
  game = $state<Game | null>(null);
  revision = $state<Revision>(null);
  view = $state<GameView | null>(null);
  error = $state<string | null>(null);      // why it couldn't load
  pending = $state<Pending | null>(null);   // a save waiting on the dialog
  constructor(id: GameId);
  load(): Promise<void>;
  /** true if saved; otherwise a toast or `pending` explains why. */
  apply(change: GameChange): Promise<boolean>;
  /** "Reload theirs" (changed) or "Discard" (deleted: navigates Home). */
  theirs(): Promise<void>;
  /** "Overwrite with mine" / "Keep it"; true if our version was saved. */
  mine(): Promise<boolean>;
}
```

  Every successful load/save fetches `api.gameView` and then sets `game`, `revision` and `view` together. `theirs()` for `changed` reloads and shows `Reloaded the saved version.` (info) or the error; for `deleted` it navigates to `home`. Wording is Dioxus's.

- [ ] **Step 4: Run the tests**

Run (in `apps/tauri`): `npm test`
Expected: `Tests  33 passed (33)` (32 new + the placeholder App test).

- [ ] **Step 5: Check**

Run (in `apps/tauri`): `npm run check`
Expected: `0 ERRORS 0 WARNINGS`.

- [ ] **Step 6: Commit**

```bash
git add apps/tauri/src/lib/api.ts apps/tauri/src/lib/format.ts apps/tauri/src/lib/cards.ts apps/tauri/src/lib/counter.ts apps/tauri/src/lib/inputs.ts apps/tauri/src/lib/players.ts apps/tauri/src/lib/setup.svelte.ts apps/tauri/src/lib/roundDraft.ts apps/tauri/src/lib/router.svelte.ts apps/tauri/src/lib/toasts.svelte.ts apps/tauri/src/lib/app.svelte.ts apps/tauri/src/lib/game.svelte.ts apps/tauri/src/lib/*.test.ts apps/tauri/src/test/fixtures.ts
git commit -m "feat(tauri): frontend state, routing, toasts and form models" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 7: Shared components (Batch C)

Svelte twins of `apps/dioxus/src/components/*` and the shell pieces of `app.rs` / `screens/mod.rs`. Markup, classes, `aria-label`s and wording exactly as the Dioxus component named.

**Files (under `apps/tauri/src/components`):**
- Create: `Stepper.svelte`, `PointsInput.svelte`, `CountedPoints.svelte`, `PlayerPicker.svelte`, `ConflictDialog.svelte`, `ConflictResolver.svelte`, `Toasts.svelte`, `LoadFailed.svelte`, `NotFound.svelte`, `Brand.svelte`
- Create tests: `Stepper.test.ts`, `ConflictDialog.test.ts`, `CountedPoints.test.ts`, `PlayerPicker.test.ts`, `Toasts.test.ts`, and `apps/tauri/src/lib/inputs.test.ts` (for `lib/inputs.ts`, written in Task 6)

- [ ] **Step 1: Write the tests**

- `Stepper.test.ts` / `disables at its bounds and steps within them`: `value: 0, max: 1, label: "jokers"` → `Fewer jokers` disabled, `More jokers` enabled; clicking More calls `onChange(1)` (Dioxus `stepper_disables_at_its_bounds`). *Mock:* none (no IPC).
- `lib/inputs.test.ts` / `parses points forgivingly`: Dioxus `parses_points_forgivingly` cases. *Mock:* none.
- `ConflictDialog.test.ts` / `says what happened and offers both choices`: `kind: "changed"` → `Changed somewhere else`, `This was saved from another window or app since you opened it.`, buttons `Reload theirs` and `Overwrite with mine` (focused, `role="alertdialog"`); `kind: "deleted"` → `Deleted somewhere else`, `Discard`, `Keep it`; clicks call `onTheirs` / `onMine`. *Mock:* none.
- `CountedPoints.test.ts` / `counts cards without touching the field until Use`: mock `count_points` to sum `values` × counts; `piles: ["Hand", "Knee", "Foot"]`, `value: 0`; click `Count`, then `More A in Hand` twice and `More Joker in Hand` once → `Counted 90` and the field still shows 0; `Use 90` → `onChange(90)` and the panel closes. *Mock:* `count_points` (every step and `Use` may call it).
- `PlayerPicker.test.ts` / `Enter seats the first match instead of adding`: roster Ann, Bo; type `an` + Enter → `onSelect(Ann's id)`, no `find_or_add_player` call. *Mock:* none (Enter on a match must not call anything).
- `PlayerPicker.test.ts` / `Enter adds a new player when nothing matches`: type `Jo` + Enter → `find_or_add_player({ name: "Jo" })`, `app.roster` replaced by the returned roster, `onSelect(new id)`. *Mock:* `find_or_add_player`.
- `Toasts.test.ts` / `shows toasts and dismisses them`: one info and one error → two `.toast`, one `.toast.error`; clicking `Dismiss` on one removes it. *Mock:* none.

- [ ] **Step 2: Implement**

| Component | Props | Mirrors |
|---|---|---|
| `Stepper` | `value: number, min = 0, max = 4294967295, label: string, onChange(n)` | `inputs.rs` `Stepper` |
| `PointsInput` | `value, label, onChange(n)` | `inputs.rs` `PointsInput` (`type="number" min="0" step="5" inputmode="numeric"`, `parsePoints`) |
| `CountedPoints` | `label, value, values: CardValues, piles: string[], onChange(n)` | `card_counter.rs` `CountedPoints`; the total comes from `api.countPoints(values, counts)` after each change (latest answer wins); the grid's inline `style="grid-template-columns: auto repeat(N, auto)"` stays (CSP allows inline style attributes) |
| `PlayerPicker` | `label, selected: PlayerId \| null, taken: PlayerId[], onSelect(id \| null)` | `player_picker.rs`; matches from `lib/players.ts` (up to 6, minus `taken`); adding calls `api.findOrAddPlayer`, then `setRoster`; a failure is an error toast with its message |
| `ConflictDialog` | `kind: "changed" \| "deleted", onTheirs(), onMine()` | `conflict.rs`; focus the primary button on mount |
| `ConflictResolver` | `handle: GameHandle, onResolved(mine: boolean)` | `screens/mod.rs` `ConflictResolver`: renders the dialog while `handle.pending`; Theirs → `await handle.theirs()` then (changed only) `onResolved(false)`; Mine → `onResolved(true)` if `await handle.mine()` |
| `Toasts` | none (reads `toasts.list`) | `app.rs` `Toasts` |
| `LoadFailed` | `message` | `screens/mod.rs` `LoadFailed` (`Couldn't open this game`, Home link `href="#/"`) |
| `NotFound` | none | `app.rs` `NotFound` (`Nothing here`, `That page doesn't exist.`) |
| `Brand` | none | the `brand` fragment in `app.rs` `Shell`: `span.suits` with the four suit spans, then `Hand, Knee & Foot` |

Dioxus `Link`s become `<a href={href(route)}>` with the same classes.

- [ ] **Step 3: Run the tests**

Run (in `apps/tauri`): `npm test`
Expected: `Tests  40 passed (40)`.

- [ ] **Step 4: Check**

Run (in `apps/tauri`): `npm run check`
Expected: `0 ERRORS 0 WARNINGS`. (If svelte-check flags an a11y warning that the Dioxus markup also has, silence it on that element with a `<!-- svelte-ignore <code> -->` comment rather than changing the markup.)

- [ ] **Step 5: Commit**

```bash
git add apps/tauri/src/components apps/tauri/src/lib/inputs.test.ts
git commit -m "feat(tauri): steppers, card counter, player picker, conflict dialog and toasts" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 8: Shell, Home and New Game (Batch D)

The real `App.svelte` (Dioxus `app.rs` `App` + `Shell` without the part-2 nav), Home (Dioxus `home.rs` without the part-2 `nav-tiles`), New Game (`new_game.rs`).

**Files (under `apps/tauri/src`):**
- Modify: `App.svelte`, `App.test.ts` (replace the placeholder test)
- Create: `screens/Home.svelte`, `screens/NewGame.svelte`, `screens/Home.test.ts`, `screens/NewGame.test.ts`

- [ ] **Step 1: Write the tests**

- `App.test.ts` / `unknown pages fail gently`: `location.hash = "#/no/such/page"`, mock `startup` → `Nothing here`. (Dioxus `unknown_pages_fail_gently`.) *Mock:* `startup` only.
- `App.test.ts` / `the brand links home and startup notices become toasts`: `a.brand` has `href="#/"`; a `startup` notice shows in `.toast.error`. *Mock:* `startup`, `home` (the hash is `#/`, so Home mounts).
- `Home.test.ts` / `without games it offers a new game`: mock `home` → `{ resume: null, notices: [] }` → `New game` link `href="#/new"`, no `Resume`. (Dioxus `home_without_games_offers_a_new_game`.) *Mock:* `home` (render `Home` directly; App is not mounted).
- `Home.test.ts` / `it resumes the game in progress`: `resume: makeView(game, { progress: "Round 1 of 4" })` → `Resume`, `Round 1 of 4`, a link to `#/game/<id>`; a `home` notice becomes an error toast. (Dioxus `home_resumes_the_game_in_progress`.) *Mock:* `home`.
- `NewGame.test.ts` / `lists the rule sets, layouts and seats`: mock `list_presets` → `Hand & Foot`, `Hand, Knee & Foot`, `2 teams of 3`, `＋ Add a team`, an input labelled `Team 2 player 2`, `Fill every seat.`; Start disabled. (Dioxus `new_game_lists_both_presets_and_seats`.) *Mock:* `list_presets`.
- `NewGame.test.ts` / `starting a game saves it and opens the scoreboard`: roster Ann, Bo, Cy, Di; seat them with the chips; `Start game` → `start_game` called with `rules` = the first preset and `teams` `[{ name: "Ann & Bo", … }, { name: "Cy & Di", … }]`; then `location.hash === "#/game/<returned id>"`. *Mock:* `list_presets`, `start_game` (set `app.roster` with `setRoster`; no `find_or_add_player` since the chips pick existing players).

- [ ] **Step 2: Implement**

- `App.svelte`: on mount, `startRouter()` and `startApp()`. Markup = Dioxus `Shell`: `div.app` > `header.topbar` (when the route is `score_round`, `span.brand` with `<Brand/>`; otherwise `a.brand href="#/"`), `div.spacer`; then the screen; then `<Toasts/>`. No `nav.topnav` in part 3a. The screen is chosen from `router.route` inside `{#key href(router.route)}` so each route mounts fresh (spec §10: game screens load once per mount): `home` → `Home`, `new_game` → `NewGame`, `not_found` → `NotFound`; the game routes are added in Tasks 9–10 (until then they show `NotFound`).
- `screens/Home.svelte`: `api.home()` on mount; notices → `error(...)`. Markup = Dioxus `Home` minus `nav.row.nav-tiles`: `main.page` > `section.home-hero` (the `pre.ascii` card art copied exactly, `aria-hidden="true"`; `h1` `Hand, Knee & Foot`; `p.muted` `Score Hand & Foot and Hand, Knee & Foot without the scratch pad.`) and `div.columns` with the Resume card (Dioxus `ResumeCard`: `div.card.hero`, `div.card-title` with `h2` `Resume` and `span.tag` progress, `p.muted` rules name, one `div.stepper-row` per standing with the team label and `strong.num` `points(total)`, `a.button.primary.big` `Resume`) when `resume` is set, and the `New game` card. Until `home` answers, render the hero and the New game card only.
- `screens/NewGame.svelte`: Dioxus `NewGame` exactly: the three numbered `section.card`s, the `selected` classes, `＋ Add a player` / `＋ Add a team`, the faint hint, per team the name input (`aria-label="Team N name"`, placeholder `teamName`), the remove `✕` when more than 2 teams, the `Players` stepper (`players on team N`), one `PlayerPicker` per seat keyed by `team.key` and seat, labelled `Player N` (individuals) or `Team N player M`; the Start button (`Starting…` / `Start game`, disabled unless no problems and not starting) followed by each problem as `span.muted`. The draft is `const draft = new NewGameDraft(2, 2)` (from `lib/setup.svelte.ts`; its fields are already reactive), with `draft.preset` set to the first preset once `list_presets` answers. Start: guard double clicks with `starting`; `buildTeams` → `api.startGame(rules, teams)` → `navigate({ name: "scoreboard", id })`; any error → `error(message)` and `starting = false`. Cancel is `a.button.ghost href="#/"`.

- [ ] **Step 3: Run the tests**

Run (in `apps/tauri`): `npm test`
Expected: `Tests  45 passed (45)`.

- [ ] **Step 4: Check**

Run (in `apps/tauri`): `npm run check`
Expected: `0 ERRORS 0 WARNINGS`.

- [ ] **Step 5: Commit**

```bash
git add apps/tauri/src/App.svelte apps/tauri/src/App.test.ts apps/tauri/src/screens/Home.svelte apps/tauri/src/screens/NewGame.svelte apps/tauri/src/screens/Home.test.ts apps/tauri/src/screens/NewGame.test.ts
git commit -m "feat(tauri): shell, home and new-game screens" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 9: Scoreboard and Round summary (Batch D)

Dioxus `scoreboard.rs` and `round_summary.rs`, data from `GameHandle` (`game` for rules and rounds, `view` for everything computed).

**Files (under `apps/tauri/src`):**
- Modify: `App.svelte` (routes `scoreboard`, `round_summary`)
- Create: `screens/Scoreboard.svelte`, `screens/Standings.svelte`, `screens/RoundSummary.svelte`, `screens/Scoreboard.test.ts`, `screens/RoundSummary.test.ts`

- [ ] **Step 1: Write the tests**

- `Scoreboard.test.ts` / `shows standings and the next round`: H&F game with one round; view with `phase: needs_round 1`, `meld_minimum: 90`, standings Cy & Di 570 rank 1 then Ann & Bo 530 rank 2, `rounds: [[530, 570]]` → `Score round 2` linking to `#/game/<id>/round/1`, `Meld minimum`, `90`, a `.standing.leader`, `570` and `530`, `Finish game`, a `Round 1` link to `#/game/<id>/round/0`. (Dioxus `scoreboard_shows_standings_and_the_next_round`.) *Mock:* `load_game`, `game_view`.
- `Scoreboard.test.ts` / `finishing asks first and ends on the summary`: `Finish game` → `Finish now?`, `Yes, finish`, `Keep playing`; `Yes, finish` → `change_game` with `change: { kind: "finish" }`, then `location.hash === "#/game/<id>/summary/0"`. *Mock:* `load_game`, `game_view`, `change_game`.
- `Scoreboard.test.ts` / `a missing game fails gently`: `load_game` throws `not_found` → `Couldn't open this game` and the message. (Dioxus `a_missing_game_fails_gently`.) *Mock:* `load_game` (throws); no `game_view`.
- `RoundSummary.test.ts` / `crowns the winner after the last round`: finished H&F game, 4 rounds, `winners: [team 1]` → `Winner: Ann & Bo`, `Round 4`, `New game`, the trophy `pre.ascii`. (Dioxus `summary_after_the_last_round_crowns_the_winner`.) *Mock:* `load_game`, `game_view`.
- `RoundSummary.test.ts` / `offers the optional round`: HKF with 4 rounds, `phase: optional_round 4` → `The required rounds are done. Play the optional round 5?`, `Play round 5`, `Finish the game`; clicking it sends `finish`. (Dioxus `summary_offers_the_optional_round`.) *Mock:* `load_game`, `game_view`, `change_game`.

- [ ] **Step 2: Implement**

- `Scoreboard.svelte` (`id` prop): `new GameHandle(id)`, `load()` on mount; nothing but `main.page` while loading; `LoadFailed` on `handle.error`. Then Dioxus `Scoreboard` markup: `page-header` with `h1` rules name and the `MetaStrip` (`strong` progress; `Meld minimum` + `strong` `points(meld_minimum)` when set); the phase button (`Score round N` / `Play round N (optional)` as `a.button.primary.big`, or `span.tag.success` `Finished`); the finish confirmation (`Finish game` → `Finish now?` + `button.danger` `Yes, finish` + `Keep playing`) when not finished and at least one round; `Standings`; the `RoundGrid` (`section.card`, `card-title` with `h3` `Rounds` and `span.faint` `Click a round to fix it.`, `table.rounds` with team-label headers, one `tr` per round with `title="Edit round N"` that navigates on click, its first cell an `a` `Round N` whose click stops propagation, cells `signed(total)` with class `neg` below 0, `tfoot` `Total` + `points(total)` per team) when there are rounds; `ConflictResolver` whose `onResolved(mine)` goes to the summary of the last round if mine and now finished. Finish success → `navigate` to `round_summary` at `rounds.length - 1`.
- `Standings.svelte` (`view: GameView, animate = false`): Dioxus `Standings`: `div.standings`, per standing `div.standing` (+ ` leader` when there are rounds and rank 1, + ` reveal` when animating), `span.rank` (`🏆` when finished and rank 1, else the rank), team label in `div.team-name`, `div.players` only when it differs from the label, `span.total.num` `points(total)`. "There are rounds" is `view.rounds.length > 0`.
- `RoundSummary.svelte` (`id`, `index` props): Dioxus `RoundSummary`: `Round N hasn't been played yet.` via `LoadFailed` when `index >= rounds.length`; the `Winner` section when finished (`section.card.hero.winner.reveal`, the `TROPHY` `pre.ascii` copied exactly, `h1` `Winner: X` or `It's a tie: A and B`, `p.muted` `{rules name} · {n} rounds`); `page-header` `h2` `Round N`; the round scores `div.grid` of `div.card.reveal` (`span.muted` label, `span.round-total.num` (+ ` neg`) `signed(total)`), ordered by total, highest first, ties in team order; `h3` `Standings`; `Standings animate`; the phase row exactly as Dioxus (needs round: `Score round N` + `Scoreboard`; optional: the muted question, `Play round N`, `button.big` `Finish the game`; finished: `New game`, `Scoreboard`, `Home`); `ConflictResolver` with a no-op `onResolved`.

- [ ] **Step 3: Run the tests**

Run (in `apps/tauri`): `npm test`
Expected: `Tests  50 passed (50)`.

- [ ] **Step 4: Check**

Run (in `apps/tauri`): `npm run check`
Expected: `0 ERRORS 0 WARNINGS`.

- [ ] **Step 5: Commit**

```bash
git add apps/tauri/src/App.svelte apps/tauri/src/screens/Scoreboard.svelte apps/tauri/src/screens/Standings.svelte apps/tauri/src/screens/RoundSummary.svelte apps/tauri/src/screens/Scoreboard.test.ts apps/tauri/src/screens/RoundSummary.test.ts
git commit -m "feat(tauri): scoreboard, round summary and winner" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 10: Score Round (Batch D)

Dioxus `score_round.rs` (`ScoreRound`, `TeamColumn`, `BookRow`). The draft lives in TypeScript; every change asks `preview_round` for scores and issues; Save sends one `GameChange`.

**Files (under `apps/tauri/src`):**
- Modify: `App.svelte` (route `score_round`), `App.test.ts`
- Create: `screens/ScoreRound.svelte`, `screens/TeamColumn.svelte`, `screens/BookRow.svelte`, `screens/ScoreRound.test.ts`

- [ ] **Step 1: Write the tests**

- `ScoreRound.test.ts` / `a column per team and Save starts enabled`: HKF game, index 0; `preview_round` answers no issues → `Score round 1`, `Ann & Bo`, a `Wild` chip, `Went down first (+100)`, `Save round` enabled once the preview arrives. (Dioxus `score_round_has_a_column_per_team_and_save_starts_valid`.) *Mock:* `load_game`, `game_view`, `preview_round`.
- `ScoreRound.test.ts` / `a round that isn't next can't be scored`: H&F, index 3 → `Round 4 can't be scored`, `It isn't the next round of this game.`. (Dioxus test of the same idea.) *Mock:* `load_game`, `game_view` only: this page must **not** call `preview_round` (start the preview effect only when the round can be scored).
- `ScoreRound.test.ts` / `an invalid book outlines the control to fix`: add a K book, set its 2s to 3 and Jokers to 1; `preview_round` answers `books[0] = { kind: null, fix: "wilds", error: "a book may contain at most 3 wild cards" }`, `score.books[0].status = "invalid"`, and an issue → the row is `.book.invalid`, `Not a valid book`, `.wilds.needs-fix`, `.face` without `needs-fix`, the message; `Save round` disabled. (Dioxus `an_invalid_book_outlines_the_control_to_fix`.) *Mock:* `load_game`, `game_view`, `preview_round` (`count_points` isn't needed: the counter stays closed).
- `ScoreRound.test.ts` / `saving a new round records it and opens the summary`: `Save round` → `change_game` with `change.kind === "record_round"` and one entry per team in team order → `location.hash === "#/game/<id>/summary/0"`. *Mock:* `load_game`, `game_view`, `preview_round`, `change_game`.
- `ScoreRound.test.ts` / `a conflict offers the dialog and Overwrite saves ours`: `change_game` throws `conflict` with `pending` → `Changed somewhere else`; `Overwrite with mine` → `overwrite_game` → summary. *Mock:* `load_game`, `game_view`, `preview_round`, `change_game` (throws), `overwrite_game`.
- `App.test.ts` / `editing screens hide the brand link`: at `#/game/<id>/round/0` there is `span.brand` and no `a.brand`; at `#/game/<id>` there is `a.brand`. (Dioxus `editing_screens_hide_the_nav_so_edits_are_not_dropped`, minus the part-2 nav.) *Mock:* `startup`, `load_game`, `game_view`, `preview_round` (both routes).

- [ ] **Step 2: Implement**

- `ScoreRound.svelte` (`id`, `index`): load the handle; once loaded the first time, set `entries = $state(...)` from `fromEntries` (editing) or `newDraft`, remember `initialJson = JSON.stringify(entries)` and `openedNew = index >= rounds.length` (both fixed for the life of the screen, as Dioxus `use_hook`). `editing = index < rounds.length`; the "can't be scored" page when `!editing && (index > rounds.length || finished)` (`main.page` > `div.card` > `h2` `Round N can't be scored`, `p.muted`, `a.button.primary` `Back to the scoreboard`). Preview: an `$effect` reading `$state.snapshot(entries)` bumps a plain counter, stores it in `$state` `asked`, calls `api.previewRound(rules, teamIds, entries)` and keeps the answer (and `answered = n`) only if `n` is still the latest. `canSave = $derived(preview !== null && answered === asked && preview.issues.length === 0)`. `dirty = JSON.stringify(entries) !== initialJson`. Markup = Dioxus `ScoreRound`: sticky `page-header` (`h1` `Edit round N` / `Score round N`; `meta-strip` with rules name, `Meld minimum` + `strong`, `span.tag` `Optional round`); the Cancel flow (`Cancel` ghost → if dirty `Discard this round's entries?`, `button.danger` `Discard`, `Keep editing`; else straight to the scoreboard); `button.primary.big` `Save round` disabled unless `canSave`; `p.muted` notes; `div.columns` of `TeamColumn` keyed by team id; general issues (`team === null`) as `ul.issues`; `ConflictResolver` with `onResolved(mine)` → `afterSave()` when mine, else `reloaded()`. Save: `handle.apply(roundChange(handle.game, index, entries))`, then `afterSave()` (summary when `openedNew`, else scoreboard). `reloaded()` is Dioxus's: round taken elsewhere → error `Round N was recorded somewhere else, so your entries weren't saved.` and go to the scoreboard; opened new → info `Your entries are still here. Save again to keep them.`; editing → error `Round N may have been changed elsewhere too. Your entries are still here; saving replaces their version.`
- `TeamColumn.svelte` (`name, entry, preview: TeamPreview | null, issues: ValidationIssue[], rules, onChange(entries => entries)` or one callback per action, your choice, as long as every edit goes through `lib/roundDraft.ts`): Dioxus `TeamColumn`: `section.card.team-column`, `h3` with the name and `span.subtotal` `signed(score.total)` (`0` until the first preview); `Books` with one `button.chip` per rank (`title="Add a book of {label}"`) and `button.chip.wild` `Wild` (`title="Add a book of wild cards"`) when the rules have a wild book type; `div.books` of `BookRow`; the `Books` total row when there are books; `Red 3s` with the two steppers (`Laid down` / `red 3s laid down`, `Caught in hand` / `red 3s caught`, max 255); `CountedPoints` `Other cards on the table` (piles `["Table"]`) and `Cards left in hand` (piles = `rules.piles` labels); `label.check` checkboxes `Went down first ({signed(bonus)})` (only when the bonus isn't 0) and `Went out ({signed(bonus)})`, exclusive across teams via `setWentDownFirst` / `setWentOut`; the team's non-book issues as `ul.issues`.
- `BookRow.svelte` (`book, line: BookLine | null, info: BookPreview | null, problem: string | null, bookSize, onChange(book), onRemove()`): Dioxus `BookRow`: face `★` for Wild; class `book clean` / `book wild` / `book special` / `book` from `info.kind` when valid, `book invalid` with `Not a valid book` and `—` when invalid; `face needs-fix` when `info.fix === "face"`, `wilds needs-fix` otherwise when invalid; a Wild book has only the `Jokers` stepper (`jokers in this wild book`; 2s = book size − jokers) and `span.faint` `2s: N`; other books `2s` (`2s in this book`) and `Jokers` (`jokers in this book`) steppers, max = book size; message = `problem ?? info.error` as `span.error role="alert"`; value `points(total)`; remove button `aria-label="Remove this book"` `✕`. Before the first preview, or while the preview has fewer books than the draft (`line`/`info` `null` **or `undefined`**: index with `?.[i] ?? null`, never throw): class `book`, empty label, `—`, no message beyond `problem`.
- `App.svelte`: route `score_round` → `ScoreRound`.

- [ ] **Step 3: Run the tests**

Run (in `apps/tauri`): `npm test`
Expected: `Tests  56 passed (56)`.

- [ ] **Step 4: Check and build**

Run (in `apps/tauri`): `npm run check && npm run build`
Expected: `0 ERRORS 0 WARNINGS`; the build succeeds.

- [ ] **Step 5: Commit**

```bash
git add apps/tauri/src/App.svelte apps/tauri/src/App.test.ts apps/tauri/src/screens/ScoreRound.svelte apps/tauri/src/screens/TeamColumn.svelte apps/tauri/src/screens/BookRow.svelte apps/tauri/src/screens/ScoreRound.test.ts
git commit -m "feat(tauri): score-round screen with live core scoring" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 11: Live check, README, smoke test (Batch D)

Spec §13: like Dioxus `examples/live_check.rs`, a `live-check` feature runs a script in the real window, reports fonts, CSP violations and a click-through, and exits.

**Files:**
- Create: `apps/tauri/src-tauri/src/live_check.rs`
- Modify: `apps/tauri/src-tauri/src/lib.rs`, `README.md`, `docs/smoke-test.md`

- [ ] **Step 1: `src/live_check.rs`** (compiled only with `#[cfg(feature = "live-check")]` on the `mod` line)

Module doc as in the Dioxus example: what it checks, how to run it (`npm run build` in `apps/tauri`, then `cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml --features live-check`), the exit codes, and that no `'unsafe-eval'` is needed.

- `pub fn prepare() -> Store`: start a thread that after 30 s prints `LIVE_CHECK FAILED timeout: the webview never answered (check the CSP)`, removes the data folder and exits 2. Open a fresh `Store` at `temp_dir()/hkf-live-check-<pid>`; import `ocean.css` = `:root { --accent: #3fa7d6; }` and `hkf_app::theme::apply_theme` it (proves the theme on startup); add Ann, Bo, Cy, Di with `RosterSession::find_or_add`; create a Hand & Foot game `Ann & Bo` vs `Cy & Di` with `GameSession::create` (so Home has a Resume card).
- `pub fn on_page_load(webview: &tauri::Webview, payload: &tauri::webview::PageLoadPayload<'_>)`: on `PageLoadEvent::Finished`, the first time only (an `AtomicBool`), `webview.eval(SCRIPT)`.
- `SCRIPT`, exactly:

```js
(async () => {
const out = { violations: [] };
document.addEventListener('securitypolicyviolation', e =>
    out.violations.push(e.violatedDirective + ' ' + e.blockedURI));
const wait = ms => new Promise(r => setTimeout(r, ms));
const click = (sel, text) => [...document.querySelectorAll(sel)].find(el => el.textContent.trim() === text)?.click();
try {
    await wait(1000);
    out.home = document.querySelector('h1')?.textContent;
    click('a', 'Resume');
    await wait(1000);
    out.scoreboard = document.querySelector('h1')?.textContent;
    click('a', 'Score round 1');
    await wait(1500);
    out.score_round = document.querySelector('h1')?.textContent;
    click('button', 'Save round');
    await wait(1500);
    out.summary = document.querySelector('h2')?.textContent;
    location.hash = '#/new';
    await wait(1000);
    out.new_game = document.querySelector('h1')?.textContent;
    await document.fonts.ready;
    out.fonts = document.fonts.check('16px "Playfair Display"') && document.fonts.check('16px Inter');
    out.accent = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim();
} catch (e) {
    out.error = String(e);
}
await window.__TAURI_INTERNALS__.invoke('live_check_report', { json: JSON.stringify(out) });
})();
```

- `#[tauri::command] pub fn live_check_report(json: String)`: `ok` when `json` contains each of `"home":"Hand, Knee & Foot"`, `"scoreboard":"Hand & Foot"`, `"score_round":"Score round 1"`, `"summary":"Round 1"`, `"new_game":"New game"`, `"fonts":true`, `"accent":"#3fa7d6"`, `"violations":[]`; print `LIVE_CHECK ok {json}` or `LIVE_CHECK FAILED {json}`, remove the data folder, exit 0 or 1.

`src/lib.rs`: `#[cfg(feature = "live-check")] mod live_check;`. In `run()`, with the feature: `let store = live_check::prepare();` (no `HKF_DATA_DIR`, no `--reset-theme`), and the builder gets `.on_page_load(live_check::on_page_load)` and an `invoke_handler` listing every command **plus** `live_check::live_check_report`. Without the feature, everything stays as in Task 4. Two `#[cfg]`'d `generate_handler!` lists are fine; keep them in the same order.

- [ ] **Step 2: Lint with the feature**

Run: `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked --features live-check -- -D warnings && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings && cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check`
Expected: exit 0.

- [ ] **Step 3: README**

In `README.md`:
- The crate list gains `crates/hkf-app` (shared app logic: sessions, history and stats rows, theme loading) and `apps/tauri` (the Tauri app: Rust commands in `src-tauri`, Svelte frontend in `src`).
- A new section `## Run the Tauri app` after `## Run it`: Node 22.22.2+ (or 24.15+); `cd apps/tauri && npm ci && npm run build`, then from the root `cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml`; the same `--reset-theme` (`… -- --reset-theme`) and `HKF_DATA_DIR` options; both apps share the data folder, so a game started in one shows in the other. Rebuild the frontend (`npm run build`) after changing anything under `apps/tauri/src`; a window that says "Frontend not built" means you skipped it.
- `## Test it` gains the Tauri commands: `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml`, `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets -- -D warnings`, and in `apps/tauri` `npm run check` and `npm test`; the live check (`npm run build` in `apps/tauri`, then `cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml --features live-check`, prints `LIVE_CHECK ok …`); and regenerating bindings after changing a type that crosses IPC: `HKF_WRITE_BINDINGS=1 cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --test bindings`.
- One sentence on why the Tauri app is a separate Cargo workspace (Dioxus and Tauri link different webkit2gtk versions).
- **Part 3a limits:** History, Players & Stats, Rules, Themes and Settings exist only in the Dioxus app until part 3b; the Tauri app shows the theme chosen there.

- [ ] **Step 4: Smoke test**

In `docs/smoke-test.md`, the intro mentions both apps; add a section `## Tauri app` after the Dioxus one, run with `HKF_DATA_DIR=<empty folder> cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml` after `npm run build`:

0. The live check prints `LIVE_CHECK ok`; on a timeout or a blank window, open devtools (right-click → Inspect, debug builds) and look for Content-Security-Policy errors.
1–12. Dioxus steps 1–12, word for word where they apply (Home in Midnight felt; New Game seats and team names; Scoreboard; Score round 1 with books, went-out exclusivity and the "needs" message; the card counter `Counted 90` / `Use 90`; Save and the animated summary; editing round 1 from the grid; rounds 2–4, the optional round prompt and the trophy; editing a finished game; no Resume after finishing; finishing early; Resume after a restart; the conflict dialog with two app windows; the narrow window).
13. **Both apps on one folder:** start a game in the Tauri app, then run the Dioxus app on the same `HKF_DATA_DIR`: Home offers Resume for it, and a round scored there shows in the Tauri app after you reopen the game. Choose a theme in the Dioxus app's Themes screen and restart the Tauri app: it starts in that theme.
14. Quit, then run with `-- --reset-theme`: the app starts in Midnight felt.

- [ ] **Step 5: Run everything**

Run: `cargo test --workspace --locked && cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`
Expected: 186 passed (1 ignored) and 33 passed.

Run (in `apps/tauri`): `npm test`
Expected: `Tests  56 passed (56)`.

- [ ] **Step 6: Commit**

```bash
git add apps/tauri/src-tauri/src/live_check.rs apps/tauri/src-tauri/src/lib.rs README.md docs/smoke-test.md
git commit -m "feat(tauri): live check in the real window; README and smoke test" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 12: Look at it (Batch D)

- [ ] **Step 1: The fresh-clone gate**

In a fresh clone of the branch (`git clone -b phase3a-tauri <repo> /tmp/hkf-fresh && cd /tmp/hkf-fresh`), without `npm install`:

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked`
Expected: exit 0; 186 passed, 1 ignored.

Run: `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings && cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`
Expected: exit 0; 33 passed; `git status --short` is empty afterwards (the placeholder `dist` is ignored).

- [ ] **Step 2: Check the real window**

Run (in the working copy): `cd apps/tauri && npm ci && npm run check && npm test && npm run build && cd ../.. && cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml --features live-check`
Expected, within about 30 s, and exit 0:
`LIVE_CHECK ok {"violations":[],"home":"Hand, Knee & Foot","scoreboard":"Hand & Foot","score_round":"Score round 1","summary":"Round 1","new_game":"New game","fonts":true,"accent":"#3fa7d6"}`
If `accent` is `#d4af37`, the theme `<style>` was blocked or overridden: check that `index.html` has no `<style>` and that `applyThemeCss` appends to the end of `<head>`. On `LIVE_CHECK FAILED timeout` (exit 2) or a window saying "Frontend not built", rerun `npm run build`.

- [ ] **Step 3: Run the app on a throwaway data folder and compare with Dioxus**

Run: `HKF_DATA_DIR=$(mktemp -d) cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: a "Hand, Knee & Foot" window in Midnight felt. Follow the Tauri section of `docs/smoke-test.md`. Then run `cargo run -p hkf-dioxus` on the same `HKF_DATA_DIR` next to it and compare each part-1 screen side by side (Home, New Game, Scoreboard, Score Round with the counter open, Round summary, winner, the conflict dialog): same layout, wording, colours and fonts. Note anything that differs; differences are bugs in the Tauri screen unless the Dioxus one is wrong.

No commit: this task only checks the result.

# Tauri app, part 2 (the rest, and CI for both apps) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Tasks are grouped into four **batches**; one implementer subagent does a whole batch, task by task, committing after each.

**Goal:** The Tauri app gains everything the Dioxus app's part 2 has: the nav bar and Home tiles, History, Players & Stats, the Rules list and editor (with preset revisions and the conflict dialog), Themes (live previews, Use, upload, delete, Reset) and Settings (theme menu, open the data folder, version), with the same markup, classes and wording as the Dioxus screens. CI builds and tests both apps on Linux, macOS and Windows.

**Architecture:** As in part 1: `hkf-tauri` commands are plain functions of `(&AppState, args)` in `api.rs`, wrapped by `#[tauri::command(async)]`s in `commands.rs`, all returning `Result<T, CommandError>`; the frontend never re-implements logic or English that Rust already has. The read-only half of the Dioxus `rules_form` (`summary`, `kind_label`, plus the `pile_label` that `summary` needs) moves to `hkf_app::rules_form`; `hkf-app`'s history and stats rows become `Serialize` + `TS` and cross IPC as they are. Rule-set validation is a command (`check_rules`, the core's `validate_all` with each problem as `{ field, message }`); the editor's draft edits are small TypeScript mirrors of the Dioxus helpers (form mechanics), and the kind and pile labels reach TypeScript as a generated, staleness-checked `labels.json`. The theme upload dialog and "Open data folder" run **in Rust** (`tauri-plugin-dialog`'s `blocking_pick_file`, `tauri-plugin-opener`'s `open_path`), so the window's capability still grants **no permissions**. Theme previews are `<iframe srcdoc>` documents with **no script**: the parent writes each theme into the preview's `<style id="theme">` with `textContent`.

**Tech Stack:** as part 1 (Rust 2024; Tauri 2.13.0 + tauri-build 2.8.0; ts-rs 12.0.1; Svelte 5.60.1, Vite 8.4.1, TypeScript 6.0.3, svelte-check 4.7.9, Vitest 5.1.2, jsdom 31.0.1, @testing-library/svelte 5.4.2; @tauri-apps/api and @tauri-apps/cli 2.13.0), plus **tauri-plugin-dialog 2.9.0** and **tauri-plugin-opener 2.7.3** (Rust only; `hkf-tauri` moves to **Rust 1.94**). No new npm packages. CI adds `actions/setup-node@v7` and moves `actions/checkout` from v4 to v7 (both run on Node 24; v7.2.0 and v7.0.1 are the latest releases, checked with the GitHub API).

**Spec:** `docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md` (§6, §7, §8.6–§8.10, §9, §10, §11, §12, **§13**). The behavioural and visual reference is the Dioxus app: `apps/dioxus/src/app.rs` (nav bar, brand), `screens/{home,history,players,rules,rule_editor,themes,settings}.rs`, `components/inputs.rs` (`SignedInput`, `parse_signed`), `model/rules_form.rs`, `theme.rs` (`PREVIEW_DOC`), `os.rs`, `state.rs` (`change_roster`, `switch_theme`, `warned_newer_*`). Part 1's plan, `docs/superpowers/plans/2026-12-03-tauri-app-part1.md`, describes everything this plan builds on.

---

## Before you start

- Work on the plan's branch: `git switch phase3b-tauri` (it exists; it holds this plan). Check with `git branch --show-current`.
- Part 1 is merged, including its final-review fixes: commands are `#[tauri::command(async)]`; `capabilities/default.json` grants `"permissions": []`; `tauri.conf.json` sets `"dangerousDisableAssetCspModification": ["style-src"]`; `GameHandle` has a `busy` guard. Keep all four. This plan adds **no** capability permission.
- **Starting counts** (check them first): `cargo test --workspace` **186** passed, 1 ignored (`hkf-core` 112, `hkf-app` 22, `hkf-dioxus` 52); `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml` **33**; `npm test` in `apps/tauri` **58** (23 files).
- **Linux** needs the libraries part 1 named (`libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev`); the Tauri tree also builds `libdbus-sys`, so `libdbus-1-dev` and `pkg-config` must be there (`libgtk-3-dev` usually pulls them in on Ubuntu; CI installs them explicitly). macOS and Windows need nothing extra.
- **Rust 1.94 or newer** for the Tauri workspace from Task 4 on (stable is fine). **Node.js 22.22.2+ (or 24.15+)** with npm, as in part 1.
- **This plan gives signatures, shapes and behaviour, not finished code.** Where a file mirrors a Dioxus file, the Dioxus file is the reference: same markup structure, same class names, same user-visible wording, character for character (`…`, `“ ”`, `＋`, `−`, `✕`, `🏆`, `×`). Where this plan quotes wording, it is copied from the Dioxus source.
- **Tests first.** Each task names its tests and what they assert. Write them, watch them fail, then implement.
- Stage files **by explicit path** as each Commit step shows. Never `git add -A` or `git add .`. Every commit message ends with a blank line and `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; the Commit steps use a second `-m` for that.
- **Two Cargo workspaces**, as in part 1: the root one, and `apps/tauri/src-tauri` with `--manifest-path apps/tauri/src-tauri/Cargo.toml`, spelled out in full below.
- On a **fresh clone with no `npm install`**, all of these still pass after every task:
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`
  - `cargo test --workspace --locked`
  - `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check`
  - `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings`
  - `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`
- Frontend commands (in `apps/tauri`): `npm ci`, `npm run check` (`--fail-on-warnings`), `npm test`, `npm run build`.
- After the last task: the root workspace runs **187** tests (1 ignored); `cargo test -p hkf-core -p hkf-app --features ts` runs **138**; `hkf-tauri` runs **61**; `npm test` runs **102**.

## Things that will surprise you

Everything marked *(checked)* was tried in a scratch prototype: the real app in a real Tauri 2.13 window on Linux (WebKitGTK), under this app's CSP and `dangerousDisableAssetCspModification: ["style-src"]`, with a Vite 8 build.

- **A script inside a `srcdoc` preview never runs** *(checked)*. A `srcdoc` document inherits the app's CSP (`script-src 'self'`), and Tauri only adds hashes and nonces to the assets it serves, not to `srcdoc`. So the Dioxus `PREVIEW_DOC` trick (an inline script that copies the iframe's `data-css` into a `<style>`) can't be reused. Instead the preview document has **no script and no `data-css`**: the Themes screen sets `iframe.contentDocument.getElementById("theme").textContent = css` itself. That works *(checked)*: an about:srcdoc document has the parent's origin, so the parent can reach into it, and changing the text later restyles the preview at once.
- **Inline `<style>` in a preview works** *(checked)*: `style-src 'self' 'unsafe-inline'`, and Tauri adds no style nonce (`dangerousDisableAssetCspModification: ["style-src"]`), so the fonts, `base.css` and the zoom rule go into the `srcdoc` as `<style>` elements, as Dioxus does.
- **Fonts reach the preview as the app's own asset URLs** *(checked)*. Inside `srcdoc`, `document.baseURI` is the app's (`tauri://localhost/` on Linux), so `@font-face { src: url("/assets/inter-variable-<hash>.woff2") }` loads under `font-src 'self'` (both faces report `loaded`, `document.fonts.check('16px Inter')` is true). Vite gives that URL for `import url from "…/inter-variable.woff2?url"`, and it is the same hashed file `fonts.css` already emits (the build has exactly two `.woff2`). `data:` font URLs also work, but would put ~115 KB into every preview; relative URLs resolve too (spec §7 says they don't; that is true of a page without a base, not of Tauri's `srcdoc`). Previews use the `?url` absolute paths.
- **An iframe's `load` can fire more than once** (the initial about:blank, then the `srcdoc` document). Apply the theme on **every** `load`, not just the first, and again whenever the CSS changes.
- **jsdom does not parse `srcdoc`** *(checked)*: the iframe gets an empty document and `load` fires. `applyPreviewTheme(doc, css)` therefore creates `<style id="theme">` at the end of `<head>` when it is missing, and component tests assert on that; the preview markup itself is asserted on the `PREVIEW_DOC` string.
- **The dialog plugin works from Rust with no permission** *(checked)*. An `async` command calls `app.dialog().file().add_filter("CSS", &["css"]).set_title("Upload a theme").blocking_pick_file()`; the GTK file chooser opens (in-process `GtkFileChooserDialog`, titled "Upload a theme"), and the chosen path comes back as `Some(FilePath::Path(..))`. The JavaScript dialog API stays refused (`dialog.open not allowed. Permissions associated with this command: dialog:allow-open, dialog:default`), so no capability changes. Registering the plugin also injects its small init script, which replaces `window.alert` / `window.confirm` with calls the window may not make: never use `alert` or `confirm`.
- **The opener is used as a library, not registered as a plugin** *(checked)*. `tauri_plugin_opener::open_path(path, None::<&str>)` is a free function (it runs `xdg-open <folder>` on Linux, `open` on macOS, the shell on Windows). Registering the plugin would add JavaScript commands and, by default, an init script that rewrites `target="_blank"` link clicks; neither is wanted.
- **`tauri-plugin-dialog` 2.9.0 and its `tauri-plugin-fs` 2.8.0 need Rust 1.94** (`rust-version` in their manifests), so `hkf-tauri` moves from 1.92 to 1.94. Both require `tauri ^2.13`. Adding the two plugins locks **37** new packages and changes **no** existing version in the Tauri `Cargo.lock` *(checked)*. `@tauri-apps/plugin-dialog` 2.9.0 and `@tauri-apps/plugin-opener` 2.7.3 exist on npm, but nothing here calls them from JavaScript, so they are **not** added.
- **Changing `hkf-app`'s dependencies changes the Tauri lockfile too** (`hkf-app` is a path dependency there, and `Cargo.lock` lists its dependencies). Task 1 runs the Tauri tests once without `--locked` and commits both lockfiles.
- **`--features ts` works with two `-p`** *(checked)*: `cargo test -p hkf-core -p hkf-app --features ts` turns on each package's `ts` feature (both have one).
- **Commands that return `()` resolve to `null`** in JavaScript; the `api` wrappers say `invoke<null>`.
- **The rule editor's validation is a round trip.** Dioxus calls `validate_all()` on every render; here an `$effect` sends the draft to `check_rules` and keeps only the latest answer (the same "latest wins" counter as Score Round's preview). Save stays disabled until the answer for the current draft is in.
- **Every action that calls the backend needs an in-flight guard.** In Dioxus these were synchronous, so a double click could not send two saves; here it can (two copies from Duplicate, "already a player named…" from a second Add, two delete toasts). Each screen keeps a `pending`-style flag (`saving` in the rule editor, `uploading` on Themes): a click while a call is pending is ignored, and the button is disabled where Dioxus has an equivalent disabled state. The tasks below name each flag.
- **History dates are formatted by the backend** (`hkf_app::history`, local time zone, `%b %-d, %Y`), as in Dioxus.
- **GitHub's Windows runners run multi-line `run:` steps in PowerShell, which only checks the last command's exit code.** The workflow sets `defaults.run.shell: bash` (Git Bash on Windows), so `npm ci && npm run check && …` fails at the first failure everywhere.
- **Line endings:** part 1's `.gitattributes` pinned LF for the generated files only. Task 12 makes it `* text=auto eol=lf` for the whole tree (every tracked file is already LF in the index; `git ls-files --eol` shows `i/lf w/lf` or `-text` for every one), so Windows CI sees the same bytes as Linux for rustfmt, the byte-for-byte bindings check, and `?raw` imports.
- Part 1's surprises still hold: no `<style>` in `index.html`; `mockIPC` handlers that throw reject with exactly the thrown value; every command a test triggers must be in its `mockBackend` (an unhandled rejection fails the run); pass `$state.snapshot(x)` to `api.*`; `tests/common/mod.rs` keeps `#![allow(dead_code)]`; one-word command argument names (this plan's new ones: `id`, `filter`, `change`, `rules`, `expected`, `slug`).

## File map

```
crates/hkf-app/Cargo.toml                      + serde, optional ts-rs
crates/hkf-app/src/rules_form.rs               NEW: summary, kind_label, pile_label (from Dioxus)
crates/hkf-app/src/{history,stats}.rs          rows derive Serialize (+ TS with ts)
crates/hkf-app/tests/ts.rs                     NEW: row binding shapes (runs with --features ts)
apps/dioxus/src/model/{rules_form,counter}.rs  re-export the moved helpers
apps/tauri/src-tauri/
  Cargo.toml Cargo.lock                        rust-version 1.94, tauri-plugin-dialog, tauri-plugin-opener
  src/  api.rs commands.rs lib.rs error.rs view.rs change.rs live_check.rs
  tests/ history.rs players.rs rules.rs themes.rs settings.rs (NEW), errors.rs config.rs bindings.rs
apps/tauri/src/
  lib/        api.ts router.svelte.ts app.svelte.ts inputs.ts cards.ts rulesForm.ts preview.ts labels.json
              (+ rulesForm.test.ts preview.test.ts; inputs/router/app tests extended)
  lib/bindings/*.ts                            regenerated (+12 files)
  components/ SignedInput ThemePreview (.svelte + .test.ts)
  screens/    History Players Rules RuleEditor RuleProblems ValueField BookTypeSelect Themes ThemeTile
              Settings (.svelte), History Players Rules RuleEditor Themes Settings (.test.ts), Home
  App.svelte App.test.ts test/fixtures.ts
.github/workflows/ci.yml                       both apps, three platforms
.gitattributes                                 * text=auto eol=lf
README.md, docs/smoke-test.md                  part 2 of the Tauri app
```

## Batches

| Batch | Tasks | What one implementer does in one go |
|---|---|---|
| A — shared Rust | 1 | `hkf_app::rules_form`; serializable history and stats rows. Root workspace (and the Tauri lockfile). |
| B — Tauri backend | 2, 3, 4, 5 | History/Players/Stats commands; Rules commands with revisions; Themes/Settings with the dialog and opener; bindings and the labels fixture. |
| C — frontend foundations and first screens | 6, 7, 8 | TS modules (api, routes, roster and theme state, rule-form helpers, previews); the nav bar, Home tiles, `SignedInput`, `ThemePreview`; History and Players & Stats. |
| D — remaining screens and shipping | 9, 10, 11, 12, 13 | Rules and the rule editor; Themes and Settings; the live check, README and smoke test; CI and line endings; then the real-window check. |

---

## Tasks

### Task 1: `hkf-app`: rule summaries and labels; serializable rows (Batch A)

Spec §13: "in 3b, the read-only parts of `rules_form` (`summary`, `kind_label`)" move to `hkf-app`. **Decision beyond §13:** `pile_label` (now in Dioxus `model/counter.rs`) moves with them, because `summary` uses it and the Tauri app needs the same pile labels. The editing half (`PILES`, `KINDS`, `messages`, `add_round`, `set_pile`, `add_book_type`, `remove_book_type`, `add_special_rank`, `add_required_book`) stays in Dioxus. `HistoryRow`, `HistoryTeam` and `StatsRow` gain `Serialize` (always) and `TS` (with `ts`), so the Tauri commands send them as they are.

**Files:**
- Create: `crates/hkf-app/src/rules_form.rs`, `crates/hkf-app/tests/ts.rs`
- Modify: `crates/hkf-app/Cargo.toml`, `crates/hkf-app/src/lib.rs`, `crates/hkf-app/src/history.rs`, `crates/hkf-app/src/stats.rs`
- Modify: `apps/dioxus/src/model/rules_form.rs`, `apps/dioxus/src/model/counter.rs`
- Modify (generated): `Cargo.lock`, `apps/tauri/src-tauri/Cargo.lock`

- [ ] **Step 1: Write the tests**

In `crates/hkf-app/src/rules_form.rs` (`#[cfg(test)] mod tests`):
- `summaries`: moved unchanged from `apps/dioxus/src/model/rules_form.rs` (`"4 rounds · Hand, Foot"` for Hand & Foot; `"4 rounds + 1 optional · Hand, Knee, Foot · making book"` for Hand, Knee & Foot).
- `labels_name_every_kind_and_pile`: `kind_label` gives `Clean`, `Dirty`, `Wild card`, `Special rank` for `Clean Dirty Wild Special`; `pile_label` gives `Hand`, `Knee`, `Foot`.

`crates/hkf-app/tests/ts.rs` starts with `#![cfg(feature = "ts")]`; one test, `rows_have_typescript_bindings`, with `let cfg = ts_rs::Config::new().with_large_int("number");` and `TS::export_to_string(&cfg)`: `HistoryRow` contains `id: GameId` and `teams: Array<HistoryTeam>`; `HistoryTeam` contains `winner: boolean`; `StatsRow` contains `player: PlayerId` and `games: number`, and none of the three contains `bigint`.

- [ ] **Step 2: Implement `crates/hkf-app/src/rules_form.rs`**

Module doc: "The read-only half of the Rules screens (spec §8.8, §13): a one-line summary per rule set and the labels for book kinds and piles. The edits a rule editor makes stay in each app." Public items, bodies moved unchanged from Dioxus:

```rust
pub fn pile_label(pile: Pile) -> &'static str;        // from apps/dioxus/src/model/counter.rs
pub fn kind_label(kind: BookKind) -> &'static str;    // from apps/dioxus/src/model/rules_form.rs
/// e.g. "4 rounds + 1 optional · Hand, Knee, Foot · making book".
pub fn summary(rules: &RuleSet) -> String;            // from apps/dioxus/src/model/rules_form.rs
```

`src/lib.rs`: add `pub mod rules_form;` and mention "rule summaries and labels" in the crate doc.

- [ ] **Step 3: Serializable rows**

`crates/hkf-app/Cargo.toml`:

```toml
[dependencies]
hkf-core = { path = "../hkf-core" }
chrono = "0.4"
serde = { version = "1", features = ["derive"] }
ts-rs = { version = "=12.0.1", optional = true, features = ["no-serde-warnings"] }

[features]
# Forwarded so the Tauri app can ask for bindings through hkf-app (spec §13).
ts = ["hkf-core/ts", "dep:ts-rs"]
```

In `history.rs` (`HistoryRow`, `HistoryTeam`) and `stats.rs` (`StatsRow`): `#[derive(Debug, Clone, PartialEq, Serialize)]` with `use serde::Serialize;`, and directly below it `#[cfg_attr(feature = "ts", derive(ts_rs::TS))]`. Nothing else changes.

- [ ] **Step 4: Point Dioxus at the moved helpers**

- `apps/dioxus/src/model/rules_form.rs`: delete `kind_label`, `summary` and the `summaries` test; add `pub use hkf_app::rules_form::{kind_label, summary};`; drop imports that become unused (the `pile_label` import). The module doc now says the summary and labels live in `hkf-app`.
- `apps/dioxus/src/model/counter.rs`: delete `pile_label`; add `pub use hkf_app::rules_form::pile_label;`; drop the `Pile` import if unused. `screens/score_round.rs`, `rules.rs` and `rule_editor.rs` keep their `crate::model::…` paths.

- [ ] **Step 5: Run the tests**

Run: `cargo test --workspace`
Expected: all pass, **187** in total, 1 ignored: `hkf-core` 112, `hkf-app` 24 (22 + `summaries` + `labels_name_every_kind_and_pile`), `hkf-dioxus` 51 (52 − `summaries`).

Run: `cargo test -p hkf-core -p hkf-app --features ts`
Expected: all pass, **138** (113 + 25).

Run: `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: 33 passed; `git diff --stat apps/tauri/src-tauri/Cargo.lock` shows the `hkf-app` entry gaining `serde` and `ts-rs` (no version changes).

- [ ] **Step 6: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo clippy -p hkf-core -p hkf-app --features ts --all-targets --locked -- -D warnings && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings`
Expected: exit 0.

- [ ] **Step 7: Commit**

```bash
git add Cargo.lock crates/hkf-app/Cargo.toml crates/hkf-app/src/lib.rs crates/hkf-app/src/rules_form.rs crates/hkf-app/src/history.rs crates/hkf-app/src/stats.rs crates/hkf-app/tests/ts.rs apps/dioxus/src/model/rules_form.rs apps/dioxus/src/model/counter.rs apps/tauri/src-tauri/Cargo.lock
git commit -m "feat(app): rule summaries and labels; serializable history and stats rows" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 2: History, Players & Stats commands (Batch B)

Spec §6, §8.6, §8.7. Dioxus `screens/history.rs`, `players.rs`, `screens/mod.rs` `list_games`, `state.rs` `change_roster`.

**Files:**
- Modify: `apps/tauri/src-tauri/src/{api,commands,lib,view,change}.rs`
- Create: `apps/tauri/src-tauri/tests/history.rs`, `apps/tauri/src-tauri/tests/players.rs`
- Modify: `apps/tauri/src-tauri/tests/errors.rs`

- [ ] **Step 1: The IPC shapes**

`src/view.rs` (both `#[derive(Debug, Clone, PartialEq, Serialize, TS)]`):

```rust
/// History: every saved game, newest first (`hkf_app::history::history_rows`).
pub struct HistoryList { pub rows: Vec<HistoryRow>, pub notices: Vec<String> }
/// Players & Stats: finished-game stats, optionally for one rule set.
pub struct StatsTable {
    pub rows: Vec<StatsRow>,
    /// Rule-set names of finished games, for the filter (`rules_played`).
    pub rules_played: Vec<String>,
    pub notices: Vec<String>,
}
```

`src/change.rs` (module doc becomes "One change at a time: to a game (`GameChange`) or to the roster (`RosterChange`)."):

```rust
/// One edit the Players screen makes (Dioxus `players.rs`).
/// JSON: `{ "kind": "add", "name": "Jo" }`, `{ "kind": "rename", "id": "…", "name": "Jo" }`,
/// `{ "kind": "set_archived", "id": "…", "archived": true }`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RosterChange {
    Add { name: String },
    Rename { id: PlayerId, name: String },
    SetArchived { id: PlayerId, archived: bool },
}
impl RosterChange {
    /// `Roster::add` (the id is dropped), `Roster::rename` or `Roster::set_archived`.
    /// `&self`: `RosterSession::change` may call it again after reloading.
    pub fn apply(&self, roster: &mut Roster, now: DateTime<Utc>) -> Result<(), RosterError>;
}
```

- [ ] **Step 2: Write the integration tests first**

`tests/history.rs`:
1. `history_lists_games_newest_first`: `started(HF)`, then `started(HKF)`, then `change_game` the Hand & Foot game with `RecordRound(blank)` (now the newest) → two rows; `rows[0]` is the Hand & Foot game, `status == "Round 2 of 4"`; `rows[1].rules == "Hand, Knee & Foot"`, `status == "Round 1 of 4 (+1 optional)"`; both `finished == false`; `rows[1].teams` names `["Ann & Bo", "Cy & Di"]`, totals `["0", "0"]`, no winner.
2. `finished_games_show_the_winner`: H&F; round 1 with a clean King (`BookEntry::clean(Rank::King)`) for team 2; `Finish` → `rows[0].status == "Finished"`, `finished`, `teams[0] == { name: "Cy & Di", total: "570", winner: true }`, `teams[1] == { name: "Ann & Bo", total: "0", winner: false }`.
3. `history_reports_unreadable_games`: `games/junk.json` = `not json` → notices `["A saved game was unreadable and was set aside as junk.json."]`, no rows; a second `history` has no notices.
4. `deleting_a_game_removes_it_and_a_missing_one_is_fine`: `delete_game(id)` is `Ok(())`; `history` has no rows and `home` has no `resume`; `delete_game(id)` again is `Ok(())`.

`tests/players.rs`:
5. `roster_changes_add_rename_and_archive`: `Add { "Ann" }` → one active player Ann; `Rename { id, "Annie" }` → name `Annie`; `SetArchived { id, true }` → archived; the last result equals `api::roster`, and `common::reload(&dir)`'s roster equals it too (saved).
6. `refused_roster_changes_say_why`: `Add { "   " }` → `kind: roster`, message `a player needs a name`; `Add { "Ann" }` then `Add { "ann" }` → `there is already a player named ann`; `Rename` of an unknown `PlayerId::new()` → `player not found`; the roster still has exactly one player.
7. `stats_count_finished_games_and_filter_by_rules`: `started(HF)`, `RecordRound(blank)`, `Finish` → `stats(None)`: four rows named Ann, Bo, Cy, Di (any order), each `games == 1`, `wins == 1`, `win_rate == "100%"` (a tie: everyone shares the win); `rules_played == ["Hand & Foot"]`. `stats(Some("Hand, Knee & Foot"))` → no rows, `rules_played` still `["Hand & Foot"]`.
8. `stats_without_finished_games_are_empty`: `started(HF)` (not finished) → no rows, `rules_played` empty, no notices.

`tests/errors.rs`:
9. `roster_changes_read_tagged_json`: `{"kind":"add","name":"Jo"}` → `Add`; `{"kind":"rename","id":"<uuid>","name":"Jo"}` → `Rename`; `{"kind":"set_archived","id":"<uuid>","archived":true}` → `SetArchived`.

- [ ] **Step 3: Implement**

`src/api.rs`:

```rust
/// Every saved game, with a notice for each file set aside and (once per run)
/// for newer ones. Never fails: a listing error is a notice and no games.
fn list_games(state: &AppState) -> (Vec<Game>, Vec<String>);
pub fn history(state: &AppState) -> Result<HistoryList, CommandError>;
/// Already gone (another window deleted it) is the same outcome.
pub fn delete_game(state: &AppState, id: GameId) -> Result<(), CommandError>;
pub fn stats(state: &AppState, filter: Option<String>) -> Result<StatsTable, CommandError>;
/// Dioxus `AppState::change_roster`: through the shared session, which keeps
/// a newer roster it reloaded even when the change is refused.
pub fn change_roster(state: &AppState, change: RosterChange) -> Result<Roster, CommandError>;
```

- `list_games` is the body of today's `home` listing (same three messages); `home` now calls it.
- `history`: `history_rows(&games, &roster)`.
- `delete_game`: `store.delete_game(id)`; `Ok(())` for `Ok` and `StoreError::NotFound`; other errors through `From<StoreError>`.
- `stats`: `stats_rows(&games, &roster, filter.as_deref().filter(|f| !f.is_empty()))` and `rules_played(&games)`.
- `change_roster`: lock the roster, `session.change(&state.store, |r| change.apply(r, Utc::now()))`; `Err(message)` → `CommandError::roster(message)`; `Ok` → the roster.

`src/commands.rs`: `history`, `delete_game(id)`, `stats(filter)`, `change_roster(change)`, each `#[tauri::command(async)]` with `state: State<'_, AppState>` and a one-line call. `src/lib.rs`: add the four to **both** `generate_handler!` lists (the plain one and the `live-check` one), after `find_or_add_player`, in this order.

- [ ] **Step 4: Run the tests**

Run: `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: all pass, **42** in total (33 + 4 + 4 + 1).

- [ ] **Step 5: Format and lint**

Run: `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked --features live-check -- -D warnings`
Expected: exit 0.

- [ ] **Step 6: Commit**

```bash
git add apps/tauri/src-tauri/src apps/tauri/src-tauri/tests/history.rs apps/tauri/src-tauri/tests/players.rs apps/tauri/src-tauri/tests/errors.rs
git commit -m "feat(tauri): history, players and stats commands" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 3: Rules commands: revisions and every problem by field (Batch B)

Spec §3.1, §8.8, §9 (`load_preset`, `save_preset(rules, expected)`, `save_preset_overwrite`), §10 follow-up (rules problems as `{ field, message }`). Dioxus `screens/rules.rs`, `rule_editor.rs`, `screens/mod.rs` `list_presets`.

**Files:**
- Modify: `apps/tauri/src-tauri/src/{api,commands,lib,view,error}.rs`
- Create: `apps/tauri/src-tauri/tests/rules.rs`
- Modify: `apps/tauri/src-tauri/tests/errors.rs`

- [ ] **Step 1: Shapes and the error change**

`src/view.rs`:

```rust
/// A rule set on the Rules screen, with its one-line summary (`hkf_app::rules_form::summary`).
pub struct PresetCard { pub rules: RuleSet, pub summary: String }
pub struct RulesList { pub presets: Vec<PresetCard>, pub notices: Vec<String> }
```

`src/error.rs`: replace the private `fn rules(e: &RulesError)` with

```rust
impl From<&RulesError> for RulesProblem { .. }   // { field: e.field(), message: e.to_string() }
impl CommandError {
    /// Kind `rules`; the message is the first problem's; `details.rules` lists every one, in form order.
    pub fn invalid_rules(errors: &[RulesError]) -> Self;
}
```

and use `CommandError::invalid_rules(std::slice::from_ref(e))` where `rules(e)` was used (the `StoreError::Rules` and `GameError::Rules` mappings keep their output).

- [ ] **Step 2: Write the integration tests first**

`tests/rules.rs` (custom rules come from `api::duplicate_preset`):
1. `the_rules_list_has_a_summary_for_each`: fresh folder → two cards, `Hand & Foot` with `"4 rounds · Hand, Foot"`, `Hand, Knee & Foot` with `"4 rounds + 1 optional · Hand, Knee, Foot · making book"`; no notices.
2. `duplicating_saves_an_editable_copy`: `duplicate_preset(hand_knee_and_foot())` → name `Hand, Knee & Foot (copy)`, `builtin == false`, a new id; `load_preset(copy.id)` has that value and a present revision; `rules_list` has three cards, the copy last.
3. `built_in_rules_cannot_be_loaded_saved_or_deleted`: `load_preset("builtin-hkf")`, `delete_preset("builtin-hkf")` and `save_preset(hand_and_foot(), Revision::absent())` each → `kind: builtin_read_only`, message `built-in presets cannot be changed or deleted`.
4. `saving_checks_the_revision`: copy loaded at revision `r1`; `save_preset(notes "a", r1)` → `Ok` with a new revision; `save_preset(notes "b", r1)` (stale) → `kind: conflict`, message ends `was changed by another window or app`, `details: None`; `save_preset_overwrite(notes "b")` → `Ok`, and `load_preset` has notes `b` and the overwrite's revision.
5. `saving_after_a_delete_is_deleted_and_overwrite_keeps_it`: copy loaded; `delete_preset(id)`; `save_preset(copy, revision)` → `kind: deleted`; `save_preset_overwrite(copy)` → `Ok`; `load_preset(id)` works again.
6. `invalid_rules_come_back_with_every_problem`: copy with `name = ""` and `rounds = []`, saved → `kind: rules`, message `the rule set needs a name`, details `rules` = `[{ field: Name, message: "the rule set needs a name" }, { field: Rounds, message: "the rule set needs at least one round" }]`; nothing saved (`load_preset` has the old name).
7. `check_rules_lists_every_problem_by_field`: `check_rules(hand_and_foot())` → `[]`; with `name = ""`, `book_size = 2` and `max_wilds_in_dirty = 1` (Hand & Foot allows 3 wilds, and `max_wilds_in_dirty >= book_size` would also report `TooManyWildsAllowed`) → `[{ Name, "the rule set needs a name" }, { BookSize, "a book must have at least 3 cards" }]` (the core's form order).
8. `deleting_a_preset_keeps_its_games`: start a game with the copy (`common::started` takes a `RuleSet`); `delete_preset(copy.id)` → `Ok`; `load_game` still has `rules.name == copy.name`; `delete_preset(copy.id)` again → `Ok` (already gone).

`tests/errors.rs`:
9. `rules_errors_carry_every_problem`: `serde_json::to_value(CommandError::invalid_rules(&[RulesError::EmptyName, RulesError::NoRounds]))` equals `{"kind":"rules","message":"the rule set needs a name","details":{"rules":[{"field":"name","message":"the rule set needs a name"},{"field":"rounds","message":"the rule set needs at least one round"}]}}`.

- [ ] **Step 3: Implement**

`src/api.rs`:

```rust
/// Built-in and custom rule sets with the listing notices (Dioxus `screens::list_presets`);
/// `list_presets` now calls it too.
fn presets_listing(state: &AppState) -> (Vec<RuleSet>, Vec<String>);
pub fn rules_list(state: &AppState) -> Result<RulesList, CommandError>;
/// Dioxus `rules.rs` `duplicate`: `rules.duplicate("{name} (copy)")`, saved at once as a new preset.
pub fn duplicate_preset(state: &AppState, rules: RuleSet) -> Result<RuleSet, CommandError>;
/// Games keep their own copy; already gone is the same outcome.
pub fn delete_preset(state: &AppState, id: PresetId) -> Result<(), CommandError>;
pub fn load_preset(state: &AppState, id: PresetId) -> Result<Loaded<RuleSet>, CommandError>;
/// Every problem first (`validate_all` → `invalid_rules`), then `store.save_preset(&rules, &expected)`.
pub fn save_preset(state: &AppState, rules: RuleSet, expected: Revision) -> Result<Loaded<RuleSet>, CommandError>;
/// The conflict dialog's "Overwrite with mine" / "Keep it".
pub fn save_preset_overwrite(state: &AppState, rules: RuleSet) -> Result<Loaded<RuleSet>, CommandError>;
/// The rule editor's live check: `validate_all`, each as `{ field, message }`.
pub fn check_rules(rules: RuleSet) -> Result<Vec<RulesProblem>, CommandError>;
```

`save_preset` and `save_preset_overwrite` both validate with `validate_all` before the store (whose own `validate()` would report only the first problem); a built-in still fails with `builtin_read_only` from the store. `src/commands.rs`: the seven commands (`check_rules` without `state`). `src/lib.rs`: add them to both handler lists after `change_roster`: `rules_list, duplicate_preset, delete_preset, load_preset, save_preset, save_preset_overwrite, check_rules`.

- [ ] **Step 4: Run the tests**

Run: `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: all pass, **51** in total (42 + 8 + 1). Part 1's `rule_problems_come_back_by_field` still passes.

- [ ] **Step 5: Format and lint**

Run: `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked --features live-check -- -D warnings`
Expected: exit 0.

- [ ] **Step 6: Commit**

```bash
git add apps/tauri/src-tauri/src apps/tauri/src-tauri/tests/rules.rs apps/tauri/src-tauri/tests/errors.rs
git commit -m "feat(tauri): rules commands with revisions and every problem by field" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 4: Themes and Settings commands; the dialog and the opener (Batch B)

Spec §7, §8.9, §8.10. Dioxus `screens/themes.rs`, `settings.rs`, `os.rs`, `state.rs` `switch_theme`. The upload dialog and "Open data folder" run in Rust, so the frontend needs no plugin permission (see the surprises; both proven in the prototype).

**Files:**
- Modify: `apps/tauri/src-tauri/Cargo.toml`, `Cargo.lock`, `src/{api,commands,lib,view,error}.rs`
- Create: `apps/tauri/src-tauri/tests/themes.rs`, `apps/tauri/src-tauri/tests/settings.rs`
- Modify: `apps/tauri/src-tauri/tests/config.rs`

- [ ] **Step 1: Dependencies**

`Cargo.toml`: `rust-version = "1.94"` (was `"1.92"`), and under `[dependencies]`:

```toml
# The theme upload's file picker, opened from Rust (no JavaScript permission).
tauri-plugin-dialog = "=2.9.0"
# `open_path` for "Open data folder"; used as a library, not registered as a plugin.
tauri-plugin-opener = "=2.7.3"
```

The first build prints `Locking 37 packages to highest Rust 1.94 compatible versions` (among them `tauri-plugin-dialog v2.9.0`, `tauri-plugin-fs v2.8.0`, `tauri-plugin-opener v2.7.3`, `rfd v0.18.0`); `git diff apps/tauri/src-tauri/Cargo.lock` has only added lines.

- [ ] **Step 2: Shapes and error helpers**

`src/view.rs`:

```rust
/// A theme with its CSS (`""` for Midnight felt), for its preview.
pub struct ThemeCard { pub meta: ThemeMeta, pub css: String }
pub struct ThemeList { pub themes: Vec<ThemeCard>, pub notices: Vec<String> }
pub struct SettingsInfo {
    /// For the theme menu: Midnight felt first, then by name.
    pub themes: Vec<ThemeMeta>,
    /// `store.root()`, shown as text.
    pub data_dir: String,
    /// `CARGO_PKG_VERSION`.
    pub version: String,
    pub notices: Vec<String>,
}
```

`src/error.rs`:

```rust
impl CommandError {
    /// Kind `store`, no details: an I/O failure outside the store (reading an upload, opening a folder).
    pub fn store(message: String) -> Self;
    /// The same error with `prefix` before its message, e.g. "Couldn't add ocean.css: ".
    pub fn with_prefix(self, prefix: &str) -> Self;
}
```

- [ ] **Step 3: Write the integration tests first**

`tests/themes.rs`:
1. `themes_list_midnight_felt_first_with_their_css`: import `ocean.css` (`/* @name Ocean @author Kim */ :root { --accent: #3fa7d6; }`) → two cards: `midnight-felt` (`builtin`, css `""`), then `ocean` (name `Ocean`, author `Kim`, css contains `#3fa7d6`); no notices.
2. `switching_theme_applies_and_remembers_it`: `switch_theme("ocean")` → `{ slug: "ocean", css }` with `#3fa7d6`; `startup` reports the same theme; `store.load_settings()` has `active_theme == "ocean"`; `common::reload(&dir)` starts on ocean.
3. `switching_to_a_missing_theme_changes_nothing`: `switch_theme("nope")` → `kind: theme`, message ``theme `nope` not found``; `startup` still `midnight-felt`.
4. `a_theme_file_is_imported_by_its_name`: write `<tmp>/ocean.css` as in 1 → `import_theme_file(&state, &path)` → `slug: "ocean"`, `name: "Ocean"`, `author: Some("Kim")`; `themes` lists it.
5. `a_bad_theme_file_is_refused_with_its_name`: `bad.css` = `@import url("https://example.com/x.css");` → `kind: theme`, message `Couldn't add bad.css: themes cannot use @import`; `bin.css` = the bytes `[0xff, 0xfe]` → `kind: store`, message starts `Couldn't add bin.css: `; `themes` has only Midnight felt.
6. `deleting_the_active_theme_goes_back_to_midnight_felt`: import, `switch_theme("ocean")`, `delete_theme("ocean")` → `{ slug: "midnight-felt", css: "" }`; `startup` theme is Midnight felt; `themes` has one card; `delete_theme("ocean")` again → `Ok` with Midnight felt (already gone).
7. `midnight_felt_cannot_be_deleted`: `delete_theme("midnight-felt")` → `kind: theme`, message `the built-in theme cannot be changed or deleted`.

`tests/settings.rs`:
8. `settings_show_the_themes_the_folder_and_the_version`: import `ocean.css` as in test 1 → `themes` names `["Midnight felt", "Ocean"]`, `data_dir == dir.path().display().to_string()`, `version == env!("CARGO_PKG_VERSION")`, no notices.

`tests/config.rs`:
9. `the_window_grants_no_permissions`: parse `include_str!("../capabilities/default.json")` → `windows == ["main"]` and `permissions == []`.

- [ ] **Step 4: Implement**

`src/api.rs`:

```rust
/// Every theme's metadata; on a listing error a notice ("Couldn't list themes: {e}")
/// and Midnight felt alone (Dioxus `load_themes` / Settings).
fn theme_metas(state: &AppState) -> (Vec<ThemeMeta>, Vec<String>);
/// Each theme with its CSS; one deleted mid-scan is skipped.
pub fn themes(state: &AppState) -> Result<ThemeList, CommandError>;
/// Dioxus `AppState::switch_theme`: `hkf_app::theme::apply_theme`, then the
/// state's active theme. Nothing changes on failure. Holds the `state.theme` lock
/// across `apply_theme` and the update, so switches (and deletes) are serial.
pub fn switch_theme(state: &AppState, slug: String) -> Result<ActiveTheme, CommandError>;
/// Read and import a chosen file (the upload command's half that needs no window).
/// Every failure's message starts "Couldn't add {file name}: ".
pub fn import_theme_file(state: &AppState, path: &Path) -> Result<ThemeMeta, CommandError>;
/// Delete a custom theme; the active theme afterwards (Midnight felt if it was this one,
/// as the core switches settings). Already gone is the same outcome. Holds the
/// `state.theme` lock across the delete and the update, like `switch_theme`.
pub fn delete_theme(state: &AppState, slug: String) -> Result<ActiveTheme, CommandError>;
pub fn settings(state: &AppState) -> Result<SettingsInfo, CommandError>;
/// `tauri_plugin_opener::open_path(store.root(), None::<&str>)`; a failure is `CommandError::store(e.to_string())`.
pub fn open_data_folder(state: &AppState) -> Result<(), CommandError>;
```

`import_theme_file`: the file name is `path.file_name()` (lossy); `fs::read_to_string` failing → `CommandError::store(e.to_string()).with_prefix(…)`; `store.import_theme(&name, &css)` failing → `CommandError::from(e).with_prefix(…)`. `delete_theme`: `Ok(())` or `Err(StoreError::Theme(ThemeError::NotFound(_)))` → if the state's theme slug is `slug`, set it to `{ BUILTIN_THEME_SLUG, "" }`; return the state's theme. Other errors as mapped.

`src/commands.rs`: `themes`, `switch_theme(slug)`, `delete_theme(slug)`, `settings`, `open_data_folder`, each a one-liner, and

```rust
/// "Upload a theme…": the system file picker (from Rust, so the window needs no
/// dialog permission), then `api::import_theme_file`. `None` if nothing was chosen.
#[tauri::command(async)]
pub fn upload_theme(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Option<ThemeMeta>, CommandError>;
```

Body: `app.dialog().file().add_filter("CSS", &["css"]).set_title("Upload a theme").blocking_pick_file()` (`use tauri_plugin_dialog::DialogExt;`); `None` → `Ok(None)`; `file.into_path()` failing → `CommandError::store(format!("Couldn't open the chosen file: {e}"))`; then `api::import_theme_file(&state, &path).map(Some)`. It must stay an `async` command: `blocking_pick_file` must not run on the main thread.

`src/lib.rs`: `tauri::Builder::default().plugin(tauri_plugin_dialog::init()).manage(state)`; both handler lists gain `themes, switch_theme, upload_theme, delete_theme, settings, open_data_folder` after `check_rules`. `capabilities/default.json` is **not** touched.

- [ ] **Step 5: Run the tests**

Run: `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: all pass, **60** in total (51 + 7 + 1 + 1).

- [ ] **Step 6: Format and lint**

Run: `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked --features live-check -- -D warnings`
Expected: exit 0.

- [ ] **Step 7: Commit**

```bash
git add apps/tauri/src-tauri/Cargo.toml apps/tauri/src-tauri/Cargo.lock apps/tauri/src-tauri/src apps/tauri/src-tauri/tests/themes.rs apps/tauri/src-tauri/tests/settings.rs apps/tauri/src-tauri/tests/config.rs
git commit -m "feat(tauri): themes and settings commands; upload through the dialog plugin" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 5: Bindings for the part-2 commands and a generated labels fixture (Batch B)

Spec §13 (bindings committed and checked). **Decision beyond §13:** the editor's kind labels and the pile labels are English that `hkf-app` owns; instead of a third copy in TypeScript, `tests/bindings.rs` also writes them to `apps/tauri/src/lib/labels.json`, checked for staleness like the bindings.

**Files:**
- Modify: `apps/tauri/src-tauri/tests/bindings.rs`
- Create (generated): `apps/tauri/src/lib/labels.json`, new files in `apps/tauri/src/lib/bindings/`

- [ ] **Step 1: Extend `tests/bindings.rs`**

- `export` gains the roots `HistoryList`, `HistoryRow`, `HistoryTeam`, `StatsTable`, `StatsRow`, `RosterChange`, `PresetCard`, `RulesList`, `ThemeMeta`, `ThemeCard`, `ThemeList`, `SettingsInfo`, `Pile`.
- New test `labels_fixture_is_up_to_date`: `serde_json::to_string_pretty(&json!({ "kinds": { <serde name>: kind_label(k) for Clean, Dirty, Wild, Special }, "piles": { <serde name>: pile_label(p) for Hand, Knee, Foot } }))` + `"\n"`, where each serde name is `serde_json::to_value(x).unwrap().as_str()` (`"clean"`, `"hand"`, …), compared with `../src/lib/labels.json`, with the same `HKF_WRITE_BINDINGS` rewrite and stale message as `presets_fixture_is_up_to_date`.

- [ ] **Step 2: Generate, then check**

Run: `HKF_WRITE_BINDINGS=1 cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --test bindings`
Expected: 4 passed; `apps/tauri/src/lib/bindings/` holds **64** files (52 + the 12 new ones: `HistoryList HistoryRow HistoryTeam StatsTable StatsRow RosterChange PresetCard RulesList ThemeMeta ThemeCard ThemeList SettingsInfo`); `RosterChange.ts` is `{ "kind": "add", name: string } | { "kind": "rename", id: PlayerId, name: string } | { "kind": "set_archived", id: PlayerId, archived: boolean }`; `labels.json` is

```json
{
  "kinds": {
    "clean": "Clean",
    "dirty": "Dirty",
    "special": "Special rank",
    "wild": "Wild card"
  },
  "piles": {
    "foot": "Foot",
    "hand": "Hand",
    "knee": "Knee"
  }
}
```

(keys sorted: `serde_json`'s map is a `BTreeMap`).

Run: `cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: all pass, **61** in total.

Run (in `apps/tauri`): `npm run check && npm test`
Expected: `0 ERRORS 0 WARNINGS`; `Tests  58 passed (58)`.

- [ ] **Step 3: Format and lint**

Run: `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings`
Expected: exit 0.

- [ ] **Step 4: Commit**

```bash
git add apps/tauri/src-tauri/tests/bindings.rs apps/tauri/src/lib/bindings apps/tauri/src/lib/labels.json
git commit -m "feat(tauri): bindings for the part-2 commands and a generated labels fixture" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 6: Frontend foundations: routes, roster and theme state, rule-form helpers, previews (Batch C)

The TypeScript half of the part-2 screens. **Decision on the rule-editing helpers:** logic stays in Rust (validation is `check_rules`; the summary and labels come from `hkf-app`); the six draft edits (`add_round`, `set_pile`, `add_book_type`, `remove_book_type`, `add_special_rank`, `add_required_book`) are form mechanics, as spec §13 says, so they are TypeScript mirrors that run on every click without a round trip. They mutate the draft in place (it is a `$state` proxy in the editor) and their tests mirror the Dioxus tests.

**Files (all under `apps/tauri/src`):**
- Modify: `lib/api.ts`, `lib/router.svelte.ts`, `lib/app.svelte.ts`, `lib/inputs.ts`, `lib/cards.ts`, `test/fixtures.ts`
- Create: `lib/rulesForm.ts`, `lib/preview.ts`
- Tests: modify `lib/inputs.test.ts`, `lib/router.test.ts`, `lib/app.test.ts`; create `lib/rulesForm.test.ts`, `lib/preview.test.ts`

- [ ] **Step 1: Fixtures (no tests of their own)**

`test/fixtures.ts` gains:
- `PRESET_ID = "33333333-3333-4333-8333-333333333333"` and `customRules(name = "House rules"): RuleSet`: a deep copy of `HKF` with that id, `builtin: false`, that name.
- `MIDNIGHT: ThemeCard` (`{ slug: "midnight-felt", name: "Midnight felt", author: null, builtin: true }`, css `""`) and `OCEAN: ThemeCard` (`{ slug: "ocean", name: "Ocean", author: "Kim", builtin: false }`, css `/* @name Ocean @author Kim */ :root { --accent: #3fa7d6; }`).

- [ ] **Step 2: Write the tests**

| File | Test | Asserts |
|---|---|---|
| `inputs.test.ts` | `parses signed numbers forgivingly` | Dioxus `parses_signed_numbers_forgivingly` cases (`""`→0, `"-"`→0, `" -100"`→−100, `"1,500"`→1500, `"1.5"`→1, `"−100"`→−100, `"-99999999999"`→−2147483648, `"99999999999999999999999"`→2147483647) |
| `router.test.ts` | `parses the section routes` | `#/history`, `#/players`, `#/rules`, `#/themes`, `#/settings` → their names; `#/rules/builtin-hkf` and `#/rules/<uuid>` → `rule_editor` with that id; `#/rules/bad id!` and `#/rules/` → `not_found`; `hrefs round-trip` (existing test) also covers the six new kinds |
| | `the nav covers every section and editing screens are marked` | `NAV_LINKS` labels are `History`, `Players & Stats`, `Rules`, `Themes`, `Settings` with hrefs `#/history`, `#/players`, `#/rules`, `#/themes`, `#/settings`; `isEditing` is true for `score_round` and `rule_editor` only |
| `rulesForm.test.ts` | `added rounds keep optional rounds last` | Dioxus `added_rounds_keep_optional_rounds_last` (HKF copy: last round `{ meld_minimum: 210, optional: true }`; emptied rounds → `addRound` gives 50) |
| | `piles keep their order` | Dioxus `piles_keep_their_order` |
| | `a new book type is special and needs a rank` | HF copy: `addSpecialRank` false; `addBookType` appends `{ label: "New book", color: "gold", points: 1000, kind: "special", allow_wilds: false }` with a UUID id; then `addSpecialRank` true and `special_ranks[0]` is `{ rank: "four", book_type: <that id> }` |
| | `removing a book type removes what used it` | Dioxus test: HKF copy, remove `fives` → no `five` special rank, no `fives` requirement |
| | `required books are added once per type` | HF copy: true, true, false |
| | `problems go to their field` | `problemsFor([{field:"name",message:"a"},{field:"rounds",message:"b"}], "name")` is `["a"]`; `"piles"` gives `[]` |
| | `kinds and piles are labelled from the generated labels` | `KINDS.map(kindLabel)` is `Clean Dirty Wild card Special rank`; `PILES.map(pileLabel)` is `Hand Knee Foot` |
| `app.test.ts` | `changeRoster saves through the backend; a refusal refreshes the roster` | mock `change_roster` → returns a roster with Jo → true, `app.roster` replaced; then it throws `commandError("roster", "there is already a player named ann")` → false, one error toast with that text, and `roster` was called and its answer is in `app.roster`. *Mock:* `change_roster`, `roster` |
| | `switchTheme applies the CSS; a failure keeps the theme` | `switch_theme({ slug: "ocean" })` → `{ slug: "ocean", css: OCEAN.css }` → true, `app.activeTheme === "ocean"`, `#active-theme` text is the CSS; then `switchTheme("gone")`, where the mock throws a `theme` error with the message ``theme `gone` not found`` → false, error toast ``Couldn't switch theme: theme `gone` not found``, still ocean. *Mock:* `switch_theme` |
| `preview.test.ts` | `the preview document holds the fonts, the base and no script` | `PREVIEW_DOC` contains `<style id="theme"></style>`, `Jason &amp; Kim` (from `preview.html`), `--accent: #d4af37` (from `base.css`), `inter-variable` and `playfair-display-variable` (the font URLs), `zoom: 0.6`; it does not contain `<script` or `data-css` |
| | `the theme goes in as text` | on `document.implementation.createHTMLDocument("")`, `applyPreviewTheme(doc, "</style><script>x</script>")` creates `head > style#theme` whose `textContent` is exactly that string, and `doc.querySelectorAll("script").length === 0`; a second call replaces the text and still leaves one `#theme` |

That is 14 tests.

- [ ] **Step 3: Implement**

- `lib/api.ts`, new wrappers (same pattern as part 1):

```ts
history: () => invoke<HistoryList>("history"),
deleteGame: (id: GameId) => invoke<null>("delete_game", { id }),
stats: (filter: string | null) => invoke<StatsTable>("stats", { filter }),
changeRoster: (change: RosterChange) => invoke<Roster>("change_roster", { change }),
rulesList: () => invoke<RulesList>("rules_list"),
duplicatePreset: (rules: RuleSet) => invoke<RuleSet>("duplicate_preset", { rules }),
deletePreset: (id: PresetId) => invoke<null>("delete_preset", { id }),
loadPreset: (id: PresetId) => invoke<Loaded<RuleSet>>("load_preset", { id }),
savePreset: (rules: RuleSet, expected: Revision) => invoke<Loaded<RuleSet>>("save_preset", { rules, expected }),
savePresetOverwrite: (rules: RuleSet) => invoke<Loaded<RuleSet>>("save_preset_overwrite", { rules }),
checkRules: (rules: RuleSet) => invoke<RulesProblem[]>("check_rules", { rules }),
themes: () => invoke<ThemeList>("themes"),
switchTheme: (slug: string) => invoke<ActiveTheme>("switch_theme", { slug }),
uploadTheme: () => invoke<ThemeMeta | null>("upload_theme"),
deleteTheme: (slug: string) => invoke<ActiveTheme>("delete_theme", { slug }),
settings: () => invoke<SettingsInfo>("settings"),
openDataFolder: () => invoke<null>("open_data_folder"),
```

- `lib/router.svelte.ts`: `Route` gains `{ name: "history" } | { name: "players" } | { name: "rules" } | { name: "rule_editor"; id: PresetId } | { name: "themes" } | { name: "settings" }`, parsed from and written as `#/history`, `#/players`, `#/rules`, `#/rules/<id>` (id `^[A-Za-z0-9-]+$`, the store's id rule), `#/themes`, `#/settings`. New exports: `NAV_LINKS: readonly { label: string; route: Route }[]` (Dioxus `nav_links`, same order and labels) and `isEditing(route: Route): boolean` (`score_round` or `rule_editor`: Dioxus `Shell`'s `editing`).
- `lib/app.svelte.ts`:

```ts
/** Dioxus `AppState::change_roster`: true if saved. A refusal is an error toast,
 *  and the roster is fetched again (the backend may have reloaded a newer one). */
export async function changeRoster(change: RosterChange): Promise<boolean>;
/** Make `theme` the active one: `app.activeTheme` and the `<style id="active-theme">` text. */
export function setActiveTheme(theme: ActiveTheme): void;
/** Dioxus `AppState::switch_theme`: true if switched; else `Couldn't switch theme: {message}`.
 *  Latest wins: a counter is bumped per call, and a reply (or failure) for an older call
 *  is ignored (returns false, no toast, no theme change). */
export async function switchTheme(slug: string): Promise<boolean>;
```

  `startApp` uses `setActiveTheme(startup.theme)`. A failed refresh after a refused change is ignored (the toast already explains the refusal).
- `lib/inputs.ts`: `parseSigned(text: string): number`, Dioxus `parse_signed` exactly (the part before the first `.`; ASCII digits only; leading `-` or `−` after trimming the start; clamped to −2147483648…2147483647; blank or junk → 0).
- `lib/cards.ts`: `pileLabel` reads `labels.piles` from `./labels.json` (behaviour unchanged).
- `lib/rulesForm.ts`: `PILES: Pile[]` (`hand knee foot`), `KINDS: BookKind[]` (`clean dirty wild special`), `kindLabel(kind)` (from `labels.json`), `problemsFor(problems, field): string[]`, and `addRound`, `setPile`, `addBookType` (id `crypto.randomUUID()`), `removeBookType`, `addSpecialRank(): boolean`, `addRequiredBook(): boolean` with the Dioxus `model/rules_form.rs` rules, each taking the `RuleSet` to change in place.
- `lib/preview.ts` (module comment: spec §7, and why there is no script, from the surprises):

```ts
import baseCss from "../../../../shared/theme/base.css?raw";
import previewHtml from "../../../../shared/theme/preview.html?raw";
import interUrl from "../../../../shared/theme/fonts/inter-variable.woff2?url";
import playfairUrl from "../../../../shared/theme/fonts/playfair-display-variable.woff2?url";
/** `@font-face` rules for the bundled fonts, at the app's own asset URLs. */
export const FONT_FACES: string;
/** The document in every theme preview `<iframe srcdoc>`: the fonts, the base,
 *  `html { zoom: 0.6; overflow: hidden; } body { pointer-events: none; }`, an empty
 *  `<style id="theme">`, and `preview.html`'s sample scoreboard. No script. */
export const PREVIEW_DOC: string;
/** Put `css` in the preview's `<style id="theme">` (made at the end of `<head>` if
 *  missing) as text, never as markup. */
export function applyPreviewTheme(doc: Document, css: string): void;
```

  The `@font-face` rules are Dioxus `FONT_FACES` with `url("<the ?url import>")` instead of the `data:` URL. `PREVIEW_DOC` is the Dioxus `PREVIEW_DOC` without its `<script>`. The fonts, `base.css` and `preview.html` are our own files, so concatenating them is fine; only theme CSS must never be concatenated into markup.

- [ ] **Step 4: Run the tests**

Run (in `apps/tauri`): `npm test`
Expected: `Tests  72 passed (72)`.

- [ ] **Step 5: Check**

Run (in `apps/tauri`): `npm run check`
Expected: `0 ERRORS 0 WARNINGS` (`vite/client` types cover `?raw` and `?url`; `resolveJsonModule` covers `labels.json`).

- [ ] **Step 6: Commit**

```bash
git add apps/tauri/src/lib/api.ts apps/tauri/src/lib/router.svelte.ts apps/tauri/src/lib/app.svelte.ts apps/tauri/src/lib/inputs.ts apps/tauri/src/lib/cards.ts apps/tauri/src/lib/rulesForm.ts apps/tauri/src/lib/preview.ts apps/tauri/src/lib/inputs.test.ts apps/tauri/src/lib/router.test.ts apps/tauri/src/lib/app.test.ts apps/tauri/src/lib/rulesForm.test.ts apps/tauri/src/lib/preview.test.ts apps/tauri/src/test/fixtures.ts
git commit -m "feat(tauri): section routes, roster and theme state, rule-form helpers and preview documents" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 7: The nav bar, Home tiles, `SignedInput` and `ThemePreview` (Batch C)

Dioxus `app.rs` `Shell` (the `nav.topnav`, hidden on editing screens), `home.rs` (`nav.row.nav-tiles`), `components/inputs.rs` `SignedInput`, and the preview iframe of `themes.rs` `ThemeTile`.

**Files (under `apps/tauri/src`):**
- Modify: `App.svelte`, `App.test.ts`, `screens/Home.svelte`, `screens/Home.test.ts`
- Create: `components/SignedInput.svelte`, `components/SignedInput.test.ts`, `components/ThemePreview.svelte`, `components/ThemePreview.test.ts`

- [ ] **Step 1: Write the tests**

- `App.test.ts` / `the brand links home and startup notices become toasts` (existing): its `expect(container.querySelector("nav.topnav")).toBeNull()` becomes: `nav.topnav` exists with `aria-label="Main"`. *Mock:* `startup`, `home` (unchanged).
- `App.test.ts` / `editing screens hide the brand link` (existing): also asserts no `nav.topnav` on the round, and a `nav.topnav` on the scoreboard. *Mock:* unchanged.
- `App.test.ts` / `every page links to every section`: at `#/no/such/page` → `nav.topnav a` hrefs are `#/history`, `#/players`, `#/rules`, `#/themes`, `#/settings`. (Dioxus `every_page_links_to_every_section`.) *Mock:* `startup`.
- `App.test.ts` / `the current section's link is marked`: at `#/settings` → exactly one `nav.topnav a.active`, text `Settings`. *Mock:* `startup` and `settings` (`{ themes: [MIDNIGHT.meta], data_dir: "/tmp/hkf", version: "0.1.0", notices: [] }`; until Task 10 the route shows `NotFound`, from then on the Settings screen asks for it).
- `Home.test.ts` / `links to every section as tiles`: `nav.row.nav-tiles` with `aria-label="More"` holds five `a.button`, with the `NAV_LINKS` labels and hrefs. *Mock:* `home`.
- `SignedInput.test.ts` / `keeps what was typed while it means the same number`: `value: 0, label: "Bonus"`; input `-` → `onChange(0)` and the box still shows `-`; input `-100` → `onChange(-100)`; `rerender({ value: -100 })` shows `-100`; `rerender({ value: 50 })` shows `50`; the input has `type="text"`, `inputmode="numeric"`, `class="number"`, `aria-label="Bonus"`. *Mock:* none.
- `ThemePreview.test.ts` / `gets its theme as text when it loads, and again when it changes`: `name: "Ocean", css: OCEAN.css` → an `iframe.theme-preview` with `title="Preview of Ocean"`, `tabindex="-1"`, `srcdoc` equal to `PREVIEW_DOC`; after `load`, its `contentDocument.getElementById("theme").textContent` is `OCEAN.css`; `rerender({ css: ":root { --accent: #c2185b; }" })` → the new text. *Mock:* none.

- [ ] **Step 2: Implement**

- `App.svelte`: `editing = $derived(isEditing(router.route))`; after `div.spacer`, unless editing, `<nav class="topnav" aria-label="Main">` with one `<a href={href(link.route)} class:active={href(router.route) === href(link.route)}>{link.label}</a>` per `NAV_LINKS` (Dioxus `Link … active_class: "active"`: exact match, so the rule editor doesn't mark Rules; it hides the nav anyway). The file's comment drops "without the part-2 nav". Routes for the new screens are added in Tasks 8–10 (until then they render `NotFound`).
- `screens/Home.svelte`: after `div.columns`, `<nav class="row nav-tiles" aria-label="More">` with `<a class="button" href=…>{label}</a>` per `NAV_LINKS`. The file's comment drops "minus `nav.row.nav-tiles`".
- `components/SignedInput.svelte` (`value: number, label: string, onChange(n)`): Dioxus `SignedInput`: a `text` state initialised to `String(value)`; shown text is `text` while `parseSigned(text) === value`, else `String(value)`; `oninput` calls `onChange(parseSigned(typed))` then stores `typed`.
- `components/ThemePreview.svelte` (`name: string, css: string`): `<iframe bind:this={frame} class="theme-preview" title="Preview of {name}" tabindex="-1" srcdoc={PREVIEW_DOC} onload={apply}>`; `apply()` calls `applyPreviewTheme(frame.contentDocument, css)` when there is a document, on **every** `load`; an `$effect` reading `css` calls it again (when a document is there).

- [ ] **Step 3: Run the tests**

Run (in `apps/tauri`): `npm test`
Expected: `Tests  77 passed (77)`.

- [ ] **Step 4: Check**

Run (in `apps/tauri`): `npm run check`
Expected: `0 ERRORS 0 WARNINGS`.

- [ ] **Step 5: Commit**

```bash
git add apps/tauri/src/App.svelte apps/tauri/src/App.test.ts apps/tauri/src/screens/Home.svelte apps/tauri/src/screens/Home.test.ts apps/tauri/src/components/SignedInput.svelte apps/tauri/src/components/SignedInput.test.ts apps/tauri/src/components/ThemePreview.svelte apps/tauri/src/components/ThemePreview.test.ts
git commit -m "feat(tauri): nav bar, home tiles, signed input and theme preview" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 8: History and Players & Stats (Batch C)

Dioxus `screens/history.rs` (`History`, `HistoryCard`) and `screens/players.rs`.

**Files (under `apps/tauri/src`):**
- Modify: `App.svelte` (routes `history`, `players`)
- Create: `screens/History.svelte`, `screens/Players.svelte`, `screens/History.test.ts`, `screens/Players.test.ts`

- [ ] **Step 1: Write the tests**

- `History.test.ts` / `lists saved games`: one in-progress row (`Hand & Foot`, `Dec 1, 2026`, status `Round 1 of 4`, teams `Ann & Bo` `0`, `Cy & Di` `0`) → those texts, a `span.tag` (not `success`) with the status, an `a.button.primary` `Resume` to `#/game/<id>`, a `Delete…` button. (Dioxus `history_lists_saved_games`.) *Mock:* `history`.
- `History.test.ts` / `without games says so`: no rows → `No games yet`, `Finished and in-progress games show up here.`, and the `New game` link to `#/new`. (Dioxus `history_without_games_says_so`.) *Mock:* `history`.
- `History.test.ts` / `delete asks first, then removes the game`: a finished row (status `Finished` in `span.tag.success`, `Cy & Di` winner, link `View`, `span.winner-name` containing `🏆 Cy & Di` and `570`) → `Delete…` → `Delete this game for good?`, `Delete`, `Keep`; `Keep` → back to `Delete…`; `Delete…`, `Delete` → `delete_game` called with `{ id }`, the card is gone, info toast `Game deleted.` *Mock:* `history`, `delete_game`.
- `Players.test.ts` / `lists the roster and finished game stats`: first an empty roster and `stats` → `{ rows: [], rules_played: [], notices: [] }` → `No players yet. Add them here or while starting a game.` and `Stats appear once a game is finished.`; `unmount()`; then roster Ann, Bo (active) and Cy (archived) and one stats row per player with `win_rate: "100%"`, `rules_played: ["Hand & Foot"]` → `Ann` and `Bo` in the list, `Archived players (1)` with `Restore`, the table headers (`Win rate`, `Avg round` with `title="Average points per round"`), a cell `100%`, ` (archived)` after Cy, and the `Rules` select offering `All rules` and `Hand & Foot`. (Dioxus `players_lists_the_roster_and_finished_game_stats`.) *Mock:* `stats`.
- `Players.test.ts` / `adds, renames and archives players`: `Add player` disabled while the name is blank; type `Jo`, submit → `change_roster` with `{ change: { kind: "add", name: "Jo" } }`, the box empties, `Jo` listed; `Rename` on Ann → input `New name for Ann` with `Ann`; type `Annie`, `Save` → `{ kind: "rename", id, name: "Annie" }`; `Archive` on Bo → `{ kind: "set_archived", id, archived: true }`; `stats` is asked again after each change. *Mock:* `stats`, `change_roster` (applies the change to a roster it keeps and returns it).
- `Players.test.ts` / `a refused name is a toast and the roster is refreshed`: `change_roster` throws `commandError("roster", "there is already a player named ann")` → error toast with that text, `roster` was called, the box still holds `ann`. *Mock:* `stats`, `change_roster`, `roster`.
- `Players.test.ts` / `the rules filter narrows the stats`: choose `Hand & Foot` in the `Rules` select → `stats` called with `{ filter: "Hand & Foot" }`; choose `All rules` → `{ filter: null }`. *Mock:* `stats`.

- [ ] **Step 2: Implement**

- `screens/History.svelte`: `api.history()` on mount (notices → `error`). Dioxus `History` markup: `main.page` > `div.page-header` (`h1` `History`, `a.button.primary` `New game` to `#/new`); the `No games yet` card when there are no rows; one `div.card.history-row` per row keyed by id (Dioxus `HistoryCard`: `div.card-title` with a `div` holding `h3` rules and `span.muted` date, then `span` `tag success` / `tag` with the status; `div.history-teams` with one `span` per team, class `winner-name` for winners and `""` otherwise, content `🏆 ` (winners only) + `{name} ` + `strong.num` total; `div.row` with `a.button.primary` `View` / `Resume` to the scoreboard, then either `span.error` `Delete this game for good?` + `button.danger` `Delete` + `button.ghost` `Keep`, or `button.ghost` `Delete…`). One `confirming` id at a time. A `deleting` flag ignores clicks on `Delete` while a delete is pending. Delete: `api.deleteGame(id)` → remove the row, info `Game deleted.`; failure → error `Couldn't delete the game: {message}`; either way `confirming = null`.
- `screens/Players.svelte`: Dioxus `Players` markup exactly (`Players` card: the add form `form.row` with the input `aria-label="New player's name"` / placeholder `New player's name` and `button.primary` `Add player`; the empty hint; `div.stack` of `div.stepper-row.player-row` per active player sorted by lower-cased name (compare with `<`, not `localeCompare`, to sort as Dioxus does), each either the rename form (`aria-label="New name for {name}"`, `Save`, `Cancel`) or `span` + `div.row` with `Rename` and `Archive` (`title="Hide from new games; stats and history keep them"`); `details` > `summary.muted` `Archived players ({n})` with `Restore`. `Stats` card: `div.card-title` with `h2` `Stats` and `select aria-label="Rules"` (`All rules` = `""`, then `rules_played`); `Stats appear once a game is finished.` or `div.table-scroll` > `table.stats` with the eight headers and rows (`span.faint` ` (archived)`)). Roster edits go through `changeRoster` (Task 6); a successful add clears the box, a successful rename closes the form. A `pending` flag (set around every `changeRoster` call) ignores Add, Save, Archive and Restore clicks while a change is on its way, and `Add player` is disabled while the name is blank **or** a change is pending. Stats: an `$effect` reading the filter and `app.roster` calls `api.stats(filter || null)`, latest answer wins; notices → `error`.
- `App.svelte`: routes `history` → `History`, `players` → `Players`.

- [ ] **Step 3: Run the tests**

Run (in `apps/tauri`): `npm test`
Expected: `Tests  84 passed (84)`.

- [ ] **Step 4: Check**

Run (in `apps/tauri`): `npm run check`
Expected: `0 ERRORS 0 WARNINGS`.

- [ ] **Step 5: Commit**

```bash
git add apps/tauri/src/App.svelte apps/tauri/src/screens/History.svelte apps/tauri/src/screens/Players.svelte apps/tauri/src/screens/History.test.ts apps/tauri/src/screens/Players.test.ts
git commit -m "feat(tauri): history, players and stats screens" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 9: Rules and the rule editor (Batch D)

Dioxus `screens/rules.rs` and `rule_editor.rs` (with `Problems`, `ValueField`, `BookTypeSelect`). The editor keeps the preset's revision and uses the conflict dialog, as Dioxus does (spec §9, §10).

**Files (under `apps/tauri/src`):**
- Modify: `App.svelte` (routes `rules`, `rule_editor`), `App.test.ts`
- Create: `screens/Rules.svelte`, `screens/RuleEditor.svelte`, `screens/RuleProblems.svelte`, `screens/ValueField.svelte`, `screens/BookTypeSelect.svelte`, `screens/Rules.test.ts`, `screens/RuleEditor.test.ts`

- [ ] **Step 1: Write the tests**

- `Rules.test.ts` / `built-ins are read only and custom ones editable`: `rules_list` → HF, HKF (with their real summaries) and `customRules()` (summary `4 rounds + 1 optional · Hand, Knee, Foot · making book`) → `h1` `Rules`, `Built-in rules can't be changed: duplicate them to make your own.`, `House rules`, two `Built in` tags, the summary text, exactly one `Edit` (an `a.button.primary` to `#/rules/<PRESET_ID>`), three `Duplicate`, one `Delete…`. (Dioxus `rules_lists_built_ins_read_only_and_custom_ones_editable`.) *Mock:* `rules_list`.
- `Rules.test.ts` / `duplicate saves a copy and opens it`: the `duplicate_preset` mock holds its answer until the test releases it; click `Duplicate` on HKF twice, then release → `duplicate_preset` was called exactly once, with `{ rules: HKF }`, and `location.hash === "#/rules/<returned id>"`. *Mock:* `rules_list`, `duplicate_preset` (only `Rules` is rendered, so the editor doesn't open).
- `Rules.test.ts` / `delete asks first and says games keep their copy`: `Delete…` on House rules → `Delete these rules?`, `Delete`, `Keep`; `Delete` → `delete_preset` with `{ id: PRESET_ID }`, the card is gone, info `Rules deleted. Games played with them keep their own copy.` *Mock:* `rules_list`, `delete_preset`.
- `RuleEditor.test.ts` / `shows every section for custom rules`: `load_preset` → `{ value: customRules(), revision: "r1" }`, `check_rules` → `[]` → `Edit rules`, an input showing `House rules`, `Round 5`, a `Knee` checkbox label, `Cards in a book`, an input showing `Wild`, `Wild cards allowed`, a `7s` option, `Making book`, `Going down first bonus`; `Save rules` disabled; no text `problem`. (Dioxus `the_editor_shows_every_section_for_custom_rules`.) *Mock:* `load_preset`, `check_rules`.
- `RuleEditor.test.ts` / `built-in or missing rules can't be edited`: `load_preset` throws `commandError("builtin_read_only", "built-in presets cannot be changed or deleted")` → `Can't edit these rules`, `Built-in rules can't be changed. Duplicate them to make your own.`, `All rules` linking to `#/rules`; `unmount()`; then `not_found` → `These rules don't exist any more.` (Dioxus `built_in_rules_cannot_be_edited`.) *Mock:* `load_preset` (throws); no `check_rules`.
- `RuleEditor.test.ts` / `problems show next to their section and block saving`: clear the name → `check_rules` (answering by the rules it gets) returns `[{ field: "name", message: "the rule set needs a name" }]` → the `Name and notes` section has `ul.issues[role=alert]` with that text, the header says `1 problem to fix`, `Save rules` disabled. *Mock:* `load_preset`, `check_rules`.
- `RuleEditor.test.ts` / `saving sends the revision and returns to Rules`: change the notes → `Save rules` enabled once `check_rules` answers `[]` → `save_preset` with `{ rules: <with the new notes>, expected: "r1" }` → info `Saved “House rules”.`, `location.hash === "#/rules"`. *Mock:* `load_preset`, `check_rules`, `save_preset`.
- `RuleEditor.test.ts` / `a conflict offers Reload theirs or Overwrite with mine`: `save_preset` throws `commandError("conflict", "presets/x.json was changed by another window or app")` → `Changed somewhere else`; `Reload theirs` → `load_preset` again, info `Reloaded the saved version.`, the notes are back to the saved ones; change and save again → the dialog; `Overwrite with mine` → `save_preset_overwrite` with the draft → `#/rules`. *Mock:* `load_preset`, `check_rules`, `save_preset` (throws), `save_preset_overwrite`.
- `RuleEditor.test.ts` / `removing a book type takes its rank and requirement with it`: `Remove 5s` → one `Rank` select left (the 7s), four `Required book type` selects, and the last `check_rules` call's rules have no `fives` anywhere. *Mock:* `load_preset`, `check_rules`.
- `RuleEditor.test.ts` / `cancel asks before discarding changes`: unchanged → `Cancel` is an `a.button.ghost` to `#/rules`; after an edit it is a `button.ghost`; clicking it → `Discard your changes?`, `a.button.danger` `Discard` to `#/rules`, `Keep editing`; `Keep editing` → the `Cancel` button again. *Mock:* `load_preset`, `check_rules`.
- `App.test.ts` / `the rule editor hides the nav`: at `#/rules/<PRESET_ID>` → `span.brand`, no `a.brand`, no `nav.topnav`. *Mock:* `startup`, `load_preset`, `check_rules`.

- [ ] **Step 2: Implement**

- `screens/Rules.svelte`: `api.rulesList()` on mount (notices → `error`). Dioxus `Rules` markup exactly: `page-header` (`h1`, `p.muted`), `div.columns` of `div.card` per preset keyed by id: `card-title` (`h2` name, `span.tag` `Built in`), `p.muted` summary, `p.faint` notes when not empty, `div.row` with (custom only) `a.button.primary` `Edit`, `button` `Duplicate`, and (custom only) the delete confirmation as History's (`Delete these rules?`). A `busy` flag ignores Duplicate and Delete clicks while either call is pending (one copy per click, one toast per delete). Duplicate: `api.duplicatePreset(rules)` → `navigate({ name: "rule_editor", id: copy.id })`; failure → `Couldn't copy the rules: {message}`. Delete: `api.deletePreset(id)` → remove the card, info `Rules deleted. Games played with them keep their own copy.`; failure → `Couldn't delete the rules: {message}`.
- `screens/RuleEditor.svelte` (`id` prop): on mount `api.loadPreset(id)`: the screen declares `let draft = $state<RuleSet | null>(null)` (runes go only in declarations) and `let stored = $state<Loaded<RuleSet> | null>(null)`; success → `stored = { value, revision }` and `draft = structuredClone(value)`; failure → the `Can't edit these rules` card with `builtin_read_only` → `Built-in rules can't be changed. Duplicate them to make your own.`, `not_found` → `These rules don't exist any more.`, else the message (Dioxus `load`). Live check: an `$effect` reading `$state.snapshot(draft)` asks `api.checkRules` (latest wins, as Score Round's preview); `problems`, `checked = answered === asked`. `dirty = JSON.stringify(draft) !== JSON.stringify(stored.value)`. Markup = Dioxus `RuleEditor`: `main.page.rule-editor`, the `ConflictDialog` while a conflict waits, `div.page-header.sticky` (`h1` `Edit rules`, `span.muted` `Games already started keep the rules they began with.`; the cancel flow; `span.error` `1 problem to fix` / `{n} problems to fix`; `button.primary.big` `Save rules` disabled unless `checked && problems.length === 0 && dirty && !saving`), then the eight `section.card`s in Dioxus order with the same labels, `aria-label`s, steppers (`cards in a book` 3–13; `wild cards allowed in a dirty book` 0–12; `books needed` 1–9), `PointsInput` for meld minimums, `SignedInput` through `ValueField` for every value, `KINDS` options labelled by `kindLabel`, `RANKS` options `{rankLabel}s`, the `＋` buttons (`＋ Add a special rank` disabled with `title="Add a special-rank book type first"` when there is no special type; `＋ Require a book` disabled when every type is required), and `RuleProblems` under each section with `problemsFor(problems, field)`. Every edit goes through `lib/rulesForm.ts` or a direct assignment on `draft`, as Dioxus does. Save (`overwrite = false`) / Mine (`overwrite = true`): `api.savePreset($state.snapshot(draft), stored.revision)` or `api.savePresetOverwrite(...)`; success → info `Saved “{name}”.` and `navigate({ name: "rules" })`; `conflict` → dialog `changed`, `deleted` → dialog `deleted`; else `Couldn't save the rules: {message}`. Theirs: `changed` → `api.loadPreset(draft.id)` → replace `draft` and `stored`, info `Reloaded the saved version.` (failure: `Couldn't reload the rules: {message}`); `deleted` → `navigate({ name: "rules" })`. A `saving` flag refuses a second save while one is on its way.
- `screens/RuleProblems.svelte` (`messages: string[]`): Dioxus `Problems`: nothing when empty, else `ul.issues role="alert"` with one `li` each.
- `screens/ValueField.svelte` (`label, value, onChange`): Dioxus `ValueField`: `label.stepper-row` > `span` label + `SignedInput`.
- `screens/BookTypeSelect.svelte` (`choices: { id: BookTypeId; name: string }[], selected, label, missing, onChange`): Dioxus `BookTypeSelect`, including the selected-but-unknown option showing `missing` (`(missing)` or `{name} (not special)`).
- `App.svelte`: routes `rules` → `Rules`, `rule_editor` → `RuleEditor`.

- [ ] **Step 3: Run the tests**

Run (in `apps/tauri`): `npm test`
Expected: `Tests  95 passed (95)`.

- [ ] **Step 4: Check**

Run (in `apps/tauri`): `npm run check`
Expected: `0 ERRORS 0 WARNINGS`. (As in part 1: an a11y warning that the Dioxus markup also has is silenced on that element with `<!-- svelte-ignore <code> -->`, not by changing the markup.)

- [ ] **Step 5: Commit**

```bash
git add apps/tauri/src/App.svelte apps/tauri/src/App.test.ts apps/tauri/src/screens/Rules.svelte apps/tauri/src/screens/RuleEditor.svelte apps/tauri/src/screens/RuleProblems.svelte apps/tauri/src/screens/ValueField.svelte apps/tauri/src/screens/BookTypeSelect.svelte apps/tauri/src/screens/Rules.test.ts apps/tauri/src/screens/RuleEditor.test.ts
git commit -m "feat(tauri): rules list and rule editor with revisions and the conflict dialog" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 10: Themes and Settings (Batch D)

Dioxus `screens/themes.rs` (`Themes`, `ThemeTile`) and `screens/settings.rs`.

**Files (under `apps/tauri/src`):**
- Modify: `App.svelte` (routes `themes`, `settings`)
- Create: `screens/Themes.svelte`, `screens/ThemeTile.svelte`, `screens/Settings.svelte`, `screens/Themes.test.ts`, `screens/Settings.test.ts`

- [ ] **Step 1: Write the tests**

- `Themes.test.ts` / `previews each theme and marks the one in use`: `themes` → `[MIDNIGHT, OCEAN]`, active Midnight felt → two `iframe.theme-preview` (`Preview of Midnight felt`, `Preview of Ocean`); after `load`, Ocean's preview `#theme` text is `OCEAN.css` and Midnight's is `""`; `by Kim`; `In use` exactly once; `Upload a theme…`; `Reset to Midnight felt` disabled; the `Make your own theme` details with its example. (Dioxus `themes_preview_each_theme_and_mark_the_one_in_use`.) *Mock:* `themes`.
- `Themes.test.ts` / `Use switches the app's theme and Reset goes back`: `Use` on Ocean → `switch_theme` with `{ slug: "ocean" }` → `#active-theme` text is `OCEAN.css`, Ocean's card is `.theme-card.active` with `In use`; `Reset to Midnight felt` → `switch_theme` with `{ slug: "midnight-felt" }`. *Mock:* `themes`, `switch_theme`.
- `Themes.test.ts` / `upload adds a theme or says why not`: `upload_theme` answers `OCEAN.meta` → `themes` asked again, info `Added “Ocean”. Choose Use to switch to it.`; then it throws `commandError("theme", "Couldn't add bad.css: themes cannot use @import")` → that error toast; then `null` → no new toast. The button is disabled while an upload is open. *Mock:* `themes`, `upload_theme`.
- `Themes.test.ts` / `deleting the theme in use goes back to Midnight felt`: `setActiveTheme({ slug: "ocean", css: OCEAN.css })` first; `Delete…` on Ocean → `Delete this theme?`, `Delete`, `Keep`; `Delete` → `delete_theme` with `{ slug: "ocean" }` → `{ slug: "midnight-felt", css: "" }` → `#active-theme` text `""`, `app.activeTheme === "midnight-felt"`, Ocean's card gone, info `Theme deleted.` *Mock:* `themes`, `delete_theme`.
- `Settings.test.ts` / `shows the theme, the data folder and the version`: `settings` → themes Midnight felt and Ocean, `data_dir: "/tmp/hkf"`, `version: "0.1.0"` → the `Theme` select's value is `midnight-felt` with an `Ocean` option; `Reset to Midnight felt` disabled; `Manage themes` to `#/themes`; `--reset-theme` in a `code`; `code.path` `/tmp/hkf`; `Open data folder`; `Hand, Knee & Foot scorer, version 0.1.0.` (Dioxus `settings_show_the_theme_and_the_data_folder`.) *Mock:* `settings`.
- `Settings.test.ts` / `the menu switches theme and a failure puts it back`: choose `Ocean` → `switch_theme` with `{ slug: "ocean" }`, `#active-theme` is Ocean's CSS; mock now throws for `midnight-felt`; choose `Midnight felt` → error toast `Couldn't switch theme: …` and the select shows `ocean` again. *Mock:* `settings`, `switch_theme`.
- `Settings.test.ts` / `opens the data folder or says why not`: `Open data folder` → `open_data_folder` called; then it throws `commandError("store", "no program to open it")` → error `Couldn't open the folder: no program to open it`. *Mock:* `settings`, `open_data_folder`.

Both `Themes.test.ts` and `Settings.test.ts` reset `app.activeTheme = "midnight-felt"` (and `toasts.list = []`, `clearMocks()`) in `afterEach`, since several tests switch the theme.

- [ ] **Step 2: Implement**

- `screens/Themes.svelte`: `api.themes()` on mount (notices → `error`); `active = app.activeTheme`. Dioxus `Themes` markup: `page-header` (`h1` `Themes`; `div.row` with `button.ghost` `Reset to Midnight felt` disabled when Midnight felt is active, and **`button.primary` `Upload a theme…`** instead of the Dioxus label-wrapped file input: the picker is the system dialog, opened by the backend), `div.grid.themes` of `ThemeTile` keyed by slug, and the `details.card` `Make your own theme` (`summary`, `p.muted` with the Dioxus text, `pre.code` with the example from a script constant, since its braces can't be written as Svelte text). Use / Reset → `switchTheme(slug)`, ignored while a switch is pending (a `switching` flag). A `deleting` flag likewise ignores `Delete` while a delete is pending. Upload → `uploading = true`; `api.uploadTheme()`; a meta → reload the list and info `Added “{name}”. Choose Use to switch to it.`; `null` → nothing; an error → `error(message)` (it already says `Couldn't add {file}: …`); `uploading = false`. Delete → `api.deleteTheme(slug)` → `setActiveTheme(result)`, drop the card, info `Theme deleted.`; failure → `Couldn't delete the theme: {message}`; `confirming = null` either way.
- `screens/ThemeTile.svelte` (`card: ThemeCard, active, confirming, onUse, onDelete, onKeep`): Dioxus `ThemeTile`: `div.card.theme-card` (+ ` active`), `ThemePreview` (`name`, `css`), `card-title` (`h3` name, `span.muted` `by {author}`, `span.tag.success` `In use`), `div.row` with `button.primary` `Use` (not active) and, for custom themes, the delete confirmation (`Delete this theme?`).
- `screens/Settings.svelte`: `api.settings()` on mount (notices → `error`). Dioxus `Settings` markup: `page-header` `h1` `Settings`; `Theme` card (`select aria-label="Theme"` with `value={app.activeTheme}`, one option per theme; on change `switchTheme(value)`, and on `false` set the select's value back to `app.activeTheme`; `button.ghost` `Reset to Midnight felt`, ignored while a switch is pending; `a.button.ghost` `Manage themes`; `p.faint` with `code` `--reset-theme`); `Your data` card (`p.muted` text, `code.path` `data_dir`, `button` `Open data folder` → `api.openDataFolder()`, failure → `Couldn't open the folder: {message}`); `About` card (`p.muted` `Hand, Knee & Foot scorer, version {version}.`).
- `App.svelte`: routes `themes` → `Themes`, `settings` → `Settings`.

- [ ] **Step 3: Run the tests**

Run (in `apps/tauri`): `npm test`
Expected: `Tests  102 passed (102)`.

- [ ] **Step 4: Check and build**

Run (in `apps/tauri`): `npm run check && npm run build`
Expected: `0 ERRORS 0 WARNINGS`; the build lists exactly two `.woff2` files under `dist/assets/` (the previews reuse them).

- [ ] **Step 5: Commit**

```bash
git add apps/tauri/src/App.svelte apps/tauri/src/screens/Themes.svelte apps/tauri/src/screens/ThemeTile.svelte apps/tauri/src/screens/Settings.svelte apps/tauri/src/screens/Themes.test.ts apps/tauri/src/screens/Settings.test.ts
git commit -m "feat(tauri): themes with live previews, upload and delete; settings" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 11: The live check covers Themes; README; smoke test (Batch D)

Spec §13 (live check), §12. The script already resumes a game, scores a round and opens New Game; it now goes on to Themes through the nav bar, checks every preview's colour and fonts, and uses a theme.

**Files:**
- Modify: `apps/tauri/src-tauri/src/live_check.rs`, `README.md`, `docs/smoke-test.md`

- [ ] **Step 1: `src/live_check.rs`**

- Module doc: the click-through now ends on Themes (previews get their CSS, fonts load inside them, Use restyles the app and is saved).
- `prepare()` also imports `rose.css` = `/* @name Rose */ :root { --accent: #c2185b; }` (Ocean stays the applied theme). The theme list is then Midnight felt, `ocean` (no `@name`), Rose.
- `SCRIPT`: after `out.accent = …`, append exactly:

```js
    click('nav.topnav a', 'Themes');
    await wait(1500);
    out.themes = document.querySelector('h1')?.textContent;
    const frames = [...document.querySelectorAll('iframe.theme-preview')];
    out.preview_accents = frames.map(f => f.contentDocument
        ? f.contentWindow.getComputedStyle(f.contentDocument.documentElement).getPropertyValue('--accent').trim() : null);
    let previewFonts = frames.length > 0;
    for (const f of frames) {
        await f.contentDocument.fonts.ready;
        previewFonts = previewFonts && f.contentDocument.fonts.check('16px "Playfair Display"')
            && f.contentDocument.fonts.check('16px Inter');
    }
    out.preview_fonts = previewFonts;
    const rose = [...document.querySelectorAll('.theme-card')].find(c => c.querySelector('h3')?.textContent.trim() === 'Rose');
    [...(rose?.querySelectorAll('button') ?? [])].find(b => b.textContent.trim() === 'Use')?.click();
    await wait(500);
    out.used = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim();
    out.in_use = document.querySelector('.theme-card.active h3')?.textContent.trim();
```

(A preview's styles are read with the preview's own window, `f.contentWindow.getComputedStyle`; the parent can reach it because an about:srcdoc document has the app's origin.)
- `EXPECTED` gains `"themes":"Themes"`, `"preview_accents":["#d4af37","#3fa7d6","#c2185b"]`, `"preview_fonts":true`, `"used":"#c2185b"`, `"in_use":"Rose"` (13 in all).
- `live_check_report(state: tauri::State<'_, AppState>, json: String)`: also `persisted = state.store.load_settings().is_ok_and(|(s, _)| s.active_theme == "rose")`; `ok` needs every `EXPECTED` part and `persisted`; prints `LIVE_CHECK ok {json} persisted=true` (or `FAILED … persisted=false`).

- [ ] **Step 2: Lint with and without the feature**

Run: `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked --features live-check -- -D warnings && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings && cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check`
Expected: exit 0.

- [ ] **Step 3: README**

- Replace the "Part 3a limits" paragraph: the two apps have the same screens; both share the data folder, so players, rules and themes made in one show in the other.
- The Tauri live-check paragraph now says it also opens Themes, checks each preview's theme and fonts and switches theme; "It prints `LIVE_CHECK ok … persisted=true`".
- `## Themes`: "Upload one from **Themes** (the Tauri app opens the system's file dialog)".
- `## Test it` ends with: CI (`.github/workflows/ci.yml`) runs all of the above (both workspaces, the frontend checks, and the bindings check) on Linux, macOS and Windows.

- [ ] **Step 4: Smoke test**

In `docs/smoke-test.md`, `## Tauri app`: step 0 names the extended live check; after step 12 insert steps for the part-2 screens, word for word from the Dioxus steps 13–18 where they apply (navigation and tiles; History; Players & Stats; Rules with the "-" bonus, Cancel and Delete…; Themes with the same `ocean.css`, the refused `@import`, Reset, deleting the theme in use; Settings with "Open data folder"), with these Tauri differences: "Upload a theme…" opens the **system file dialog** (only `.css` files are offered); **Rules conflict:** edit the same custom rules in both apps' editors (or two Tauri windows), save in one, then the other: "Reload theirs" or "Overwrite with mine". The "Both apps on one folder" step now also says: a theme chosen in either app is the one the other starts in. Keep `--reset-theme` last.

- [ ] **Step 5: Run everything**

Run: `cargo test --workspace --locked && cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`
Expected: 187 passed (1 ignored) and 61 passed.

Run (in `apps/tauri`): `npm test`
Expected: `Tests  102 passed (102)`.

- [ ] **Step 6: Commit**

```bash
git add apps/tauri/src-tauri/src/live_check.rs README.md docs/smoke-test.md
git commit -m "feat(tauri): live check covers themes; README and smoke test for part 2" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 12: CI for both apps, and stable line endings (Batch D)

Spec §12: "a CI workflow (GitHub Actions) that builds both apps and runs all tests on macOS, Linux, and Windows". `actions/checkout` moves to `@v7` (its current major, `using: node24`). The existing job keeps its id (`test`), so existing required-check names don't change; a second job, `tauri`, builds the frontend first (so the real `dist` is embedded, not the placeholder), checks the bindings, then runs fmt, clippy (with and without `live-check`) and the tests of the Tauri workspace.

**Files:**
- Modify: `.github/workflows/ci.yml`, `.gitattributes`

- [ ] **Step 1: `.gitattributes`, exactly**

```
# LF everywhere, on every platform: rustfmt, the byte-for-byte bindings check
# (apps/tauri/src-tauri/tests/bindings.rs) and ?raw imports see the same bytes
# on Windows as on Linux.
* text=auto eol=lf
```

Then check that nothing needs renormalizing (without staging anything):

Run: `git ls-files --eol | grep -v -e 'i/lf' -e 'i/-text'`
Expected: no output (every tracked text file is already LF in the index; binaries are `-text`).

- [ ] **Step 2: `.github/workflows/ci.yml`, exactly**

```yaml
name: CI
on:
  push:
    branches: [master]
  pull_request:

permissions:
  contents: read

defaults:
  run:
    # Git Bash on Windows too: a multi-line step stops at the first failing
    # command (PowerShell would only check the last one).
    shell: bash

jobs:
  test:
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-latest, macos-latest, windows-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v7
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
      - name: Linux webview libraries (Dioxus desktop)
        if: runner.os == 'Linux'
        run: |
          sudo apt-get update
          sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev
      - run: cargo fmt --all --check
      - run: cargo clippy --workspace --all-targets --locked -- -D warnings
      - run: cargo test --workspace --locked
      - name: TypeScript derives (the ts feature)
        run: |
          cargo clippy -p hkf-core -p hkf-app --features ts --all-targets --locked -- -D warnings
          cargo test -p hkf-core -p hkf-app --features ts --locked

  tauri:
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-latest, macos-latest, windows-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v7
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
        with:
          workspaces: apps/tauri/src-tauri -> target
      - uses: actions/setup-node@v7
        with:
          node-version: 24
          cache: npm
          cache-dependency-path: apps/tauri/package-lock.json
      - name: Linux webview libraries (Tauri)
        if: runner.os == 'Linux'
        run: |
          sudo apt-get update
          sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libdbus-1-dev pkg-config
      - name: Frontend (install, check, test, build)
        working-directory: apps/tauri
        run: |
          npm ci
          npm run check
          npm test
          npm run build
      - name: Bindings and fixtures are up to date
        run: cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --locked --test bindings
      - run: cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check
      - run: cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings
      - run: cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked --features live-check -- -D warnings
      - run: cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --locked
```

The Tauri Linux packages: `webkit2gtk-sys` 3.x (webkit2gtk-4.1, which brings javascriptcore), `soup3-sys`, `gtk-sys` (with gdk, atk, pango, gdk-pixbuf) and `libdbus-sys` (tao's `dbus` feature) are the system libraries in the Tauri lockfile; `libappindicator-sys` loads its library at run time, and nothing links OpenSSL, xdo or librsvg. If a runner still asks for something, Tauri's documented list is `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`.

- [ ] **Step 3: Check the workflow parses**

Run: `python3 -c 'import yaml; d = yaml.safe_load(open(".github/workflows/ci.yml")); print(sorted(d["jobs"]))'`
Expected: `['tauri', 'test']`. (If `actionlint` is installed, `actionlint .github/workflows/ci.yml` prints nothing.)

- [ ] **Step 4: Run each CI command locally once** (Linux)

Run, from the root: the `test` job's four `cargo` commands, then (in `apps/tauri`) `npm ci && npm run check && npm test && npm run build`, then the `tauri` job's five `cargo` commands.
Expected: exit 0 throughout; 187 (1 ignored), 138, 4 (bindings), 61.

- [ ] **Step 5: Commit**

```bash
git add .gitattributes .github/workflows/ci.yml
git commit -m "ci: build and test both apps on Linux, macOS and Windows; LF everywhere" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

The repository has no remote yet, so the workflow is validated by YAML parsing (Step 3) and by running its commands locally (Step 4) only. Once the user adds a GitHub remote, its first run is the real test of the macOS and Windows legs.

### Task 13: Look at it (Batch D)

- [ ] **Step 1: The fresh-clone gate**

In a fresh clone of the branch, from the local repository (from the repository root: `git clone -b phase3b-tauri "$PWD" /tmp/hkf-fresh && cd /tmp/hkf-fresh`, or any scratch folder), without `npm install`:

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked`
Expected: exit 0; 187 passed, 1 ignored.

Run: `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all --check && cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings && cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --locked`
Expected: exit 0; 61 passed; `git status --short` is empty afterwards (the placeholder `dist` is ignored).

- [ ] **Step 2: Check the real window**

Run (in the working copy): `cd apps/tauri && npm ci && npm run check && npm test && npm run build && cd ../.. && cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml --features live-check`
Expected, within about 30 s, and exit 0:
`LIVE_CHECK ok {"violations":[],"home":"Hand, Knee & Foot","scoreboard":"Hand & Foot","score_round":"Score round 1","summary":"Round 1","new_game":"New game","fonts":true,"accent":"#3fa7d6","themes":"Themes","preview_accents":["#d4af37","#3fa7d6","#c2185b"],"preview_fonts":true,"used":"#c2185b","in_use":"Rose"} persisted=true`
If a preview accent is `#d4af37` where a theme was expected, the theme text never reached the preview: check that `ThemePreview` applies on every `load`. If `preview_fonts` is false, check the `?url` font paths in `PREVIEW_DOC` against `dist/assets`. If `themes` is missing, the nav bar wasn't there on New Game.

- [ ] **Step 3: Run the app on a throwaway data folder and compare with Dioxus**

Run: `HKF_DATA_DIR=$(mktemp -d) cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml`
Expected: follow the Tauri section of `docs/smoke-test.md`, including the upload through the system dialog and "Open data folder". Then run `cargo run -p hkf-dioxus` on the same `HKF_DATA_DIR` next to it and compare each part-2 screen side by side (the nav bar and its active link, Home tiles, History, Players & Stats, Rules, the rule editor with a problem showing, Themes with three previews, Settings): same layout, wording, colours and fonts. Note anything that differs; differences are bugs in the Tauri screen unless the Dioxus one is wrong. The one intended difference: Tauri's "Upload a theme…" is a `button`, not a `label` around a file input.

No commit: this task only checks the result.

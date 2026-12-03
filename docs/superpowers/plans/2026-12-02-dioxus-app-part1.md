# Dioxus app, part 1 (playable scorer) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Dioxus desktop app that scores a whole game of Hand & Foot or Hand, Knee & Foot: Home with Resume, New Game, Scoreboard, Score Round (with the card counter) and Round summary, in the Midnight felt theme.

**Architecture:** `apps/dioxus` depends on `hkf-core` for every rule, score, validation and save. The app splits into a plain-Rust `model` layer (form state, sessions holding store revisions; unit-tested), small `components`, and one module per screen under `screens`, routed by `routes::Route`. Screens are tested by rendering the whole app at a URL over a temp store (`testing::render_route`). Styling comes only from `shared/theme/base.css` design tokens; fonts are embedded as `data:` URLs.

**Tech Stack:** Rust 2024 (MSRV 1.89), Dioxus 0.7.10 (`desktop`, `router`), dioxus-ssr 0.7.10 (tests), base64 0.22, chrono, tempfile (tests).

**Spec:** `docs/superpowers/specs/2026-12-02-hand-knee-foot-scorer-design.md` (§2, §4.5, §5–§10). Part 2 (History, Players & Stats, Rules editor with `RuleSet::validate_all`, Themes manager, Settings) gets its own plan.

---

## Before you start

- Work on the plan's branch: `git switch phase2a-dioxus` (it exists; it holds this plan).
- **Linux** needs the webview libraries: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev` (macOS and Windows need nothing extra).
- Stage files **by explicit path** as each Commit step shows. Never `git add -A` or `git add .`.
- Every file in this plan is already `rustfmt`-clean and was compiled, linted and tested task by task. Type it exactly; if `cargo fmt --all --check` complains, something was mistyped.
- After the last task, `cargo test --workspace` runs 153 tests.

## Things that will surprise you in Dioxus 0.7

- **Hooks before early returns.** `use_signal`, `use_hook`, `use_game` etc. must run on every render in the same order, so call them before any `return rsx! { ... }` (see `ScoreRound`).
- **Tests must render through a `VirtualDom`.** A component with an `EventHandler` prop panics with "Must be called from inside a Dioxus runtime" under `dioxus_ssr::render_element`. Use `testing::render` (a root component) or `testing::render_route` (the whole app at a URL).
- **SSR escapes `&` and `'`** as `&#38;` / `&#39;`; `testing::render_route` unescapes them and returns only the page markup, so failure messages stay readable.
- **The `Routable` derive trips `unreachable_code`.** An attribute on the enum doesn't reach the generated code, so `routes.rs` has a module-level `#![allow(unreachable_code)]`.
- **Context:** the store reaches the app as `Arc<Store>` (`LaunchBuilder::with_context` needs `Send + Sync`); tests pass it with `VirtualDom::with_root_context`, plus an `Rc<dyn History>` (`MemoryHistory::with_initial_path`) to choose the route.
- **The CSP must allow `ws://127.0.0.1:*`.** Dioxus desktop sends every screen update over a local
  WebSocket; block it and the window stays blank while every SSR test still passes. That's
  why `theme.rs` tests the CSP and Task 12 adds `examples/live_check.rs`.
- **Theme CSS goes in as the text of a `<style>` element** (`style { {css} }`), never as HTML, per spec §7.

## File map

```
shared/theme/base.css            Midnight felt: tokens + component styles (shared with the Tauri app later)
shared/theme/fonts/              Inter + Playfair Display (woff2, OFL)
apps/dioxus/src/
  main.rs                        window, CSP, store (HKF_DATA_DIR override), --reset-theme
  lib.rs                         module list
  theme.rs                       base CSS, @font-face data URLs, CSP, active theme with fallback
  state.rs                       AppState (store, roster, theme css, toasts) via context
  routes.rs                      Route enum
  app.rs                         App root, Shell (styles, top bar, toasts), NotFound
  testing.rs                     (tests) render helpers, temp store, saved games
  snapshots.rs                   (tests, ignored) HTML snapshots for visual review
  model/                         plain Rust, unit-tested
    format.rs counter.rs setup.rs round_draft.rs session.rs players.rs
  components/                    conflict.rs inputs.rs card_counter.rs player_picker.rs
  screens/                       mod.rs (GameHandle, ConflictResolver, LoadFailed)
    home.rs new_game.rs scoreboard.rs score_round.rs round_summary.rs
```

## Tasks

### Task 1: Core: parse game ids from URLs

Routes carry the game id (`/game/<id>`), so the router needs `FromStr` on the id types.

**Files:**
- Modify: `crates/hkf-core/src/ids.rs`

- [ ] **Step 1: Change `crates/hkf-core/src/ids.rs`**

Add `use std::str::FromStr;` under `use std::fmt;`, then inside `macro_rules! uuid_id`, right after
the `impl fmt::Display for $name` block, add:

```rust
        /// Parses the `Display` form, so ids can travel in URLs (app routes).
        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(s).map(Self)
            }
        }
```

At the end of the file add:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_ids_round_trip_through_strings() {
        let id = GameId::new();
        assert_eq!(id.to_string().parse::<GameId>().unwrap(), id);
        assert!("not-a-uuid".parse::<GameId>().is_err());
    }
}
```

- [ ] **Step 2: Run the tests**

Run: `cargo test -p hkf-core --lib ids::`
Expected: all pass, 1 in total across the test binaries it runs.

- [ ] **Step 3: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 4: Commit**

```bash
git add crates/hkf-core/src/ids.rs
git commit -m "feat(core): parse uuid ids from strings"
```

### Task 2: App crate, Midnight felt stylesheet, bundled fonts

Creates `apps/dioxus` with the shared `base.css` (every design token from spec §7), the fonts as `data:` URLs (offline, no asset server, usable in theme previews later), the CSP, and the Midnight-felt fallback for a missing theme. CI gets the Linux webview libraries.

**Files:**
- Modify: `Cargo.toml`
- Create: `apps/dioxus/Cargo.toml`
- Create: `shared/theme/base.css`
- Create: `apps/dioxus/src/theme.rs`
- Create: `apps/dioxus/src/lib.rs`
- Create: `apps/dioxus/src/main.rs`
- Modify: `.github/workflows/ci.yml`
- Create: `shared/theme/fonts/inter-variable.woff2`
- Create: `shared/theme/fonts/playfair-display-variable.woff2`
- Create: `shared/theme/fonts/OFL-inter.txt`
- Create: `shared/theme/fonts/OFL-playfair-display.txt`

- [ ] **Step 1: Download the fonts (SIL Open Font License) and check them**

```bash
mkdir -p shared/theme/fonts
cd shared/theme/fonts
curl -fsSL -o inter-variable.woff2 https://cdn.jsdelivr.net/npm/@fontsource-variable/inter@5.3.0/files/inter-latin-wght-normal.woff2
curl -fsSL -o playfair-display-variable.woff2 https://cdn.jsdelivr.net/npm/@fontsource-variable/playfair-display@5.3.0/files/playfair-display-latin-wght-normal.woff2
curl -fsSL -o OFL-inter.txt https://cdn.jsdelivr.net/npm/@fontsource-variable/inter@5.3.0/LICENSE
curl -fsSL -o OFL-playfair-display.txt https://cdn.jsdelivr.net/npm/@fontsource-variable/playfair-display@5.3.0/LICENSE
# macOS has no sha256sum: use `shasum -a 256 -c -` instead.
sha256sum -c - <<'SUMS'
3100e775e8616cd2611beecfa23a4263d7037586789b43f035236a2e6fbd4c62  inter-variable.woff2
e0c764a8e9e1cce92163c55bac4b2ad6cd4cf8c696ce2289ab5c41565e65b7e2  playfair-display-variable.woff2
SUMS
cd ../../..
```

- [ ] **Step 2: Replace `Cargo.toml` with exactly this**

```toml
[workspace]
resolver = "3"
members = ["crates/hkf-core", "apps/dioxus"]
```

- [ ] **Step 3: Create `apps/dioxus/Cargo.toml` with exactly this**

```toml
[package]
name = "hkf-dioxus"
version = "0.1.0"
edition = "2024"
rust-version = "1.89"
description = "Hand & Foot / Hand, Knee & Foot scorer: Dioxus desktop app"

[[bin]]
name = "hand-knee-foot"
path = "src/main.rs"

[dependencies]
hkf-core = { path = "../../crates/hkf-core" }
dioxus = { version = "=0.7.10", features = ["desktop", "router"] }
base64 = "0.22"
chrono = "0.4"
# Already in the tree through dioxus-desktop; used for toast timers.
tokio = { version = "1", features = ["time"] }

[dev-dependencies]
dioxus-ssr = "=0.7.10"
tempfile = "3"
```

- [ ] **Step 4: Create `shared/theme/base.css` with exactly this**

```css
/* @name Midnight felt  @author Hand, Knee & Foot */
/*
 * The base theme, shared by both apps. It is always loaded first; a custom
 * theme is layered on top and only needs to override tokens on :root.
 * Components below use tokens only: no raw colors, fonts or radii.
 * Fonts are declared by each app (bundled, offline) as "Inter" and
 * "Playfair Display".
 */

:root {
  /* Surfaces */
  --bg: #0f1f1a;
  --bg-felt: radial-gradient(ellipse at 50% 0%, #1d4033 0%, #12281f 45%, #0b1612 100%);
  --bg-elevated: #16302a;
  --bg-sunken: #0b1813;
  --border: rgba(212, 175, 55, 0.18);
  --border-strong: rgba(212, 175, 55, 0.45);

  /* Text */
  --text: #f3efe2;
  --text-muted: #a9b8ae;
  --text-faint: #6f8378;

  /* Accents */
  --accent: #d4af37;
  --accent-hover: #e6c45a;
  --accent-contrast: #1a1405;
  --accent-soft: rgba(212, 175, 55, 0.12);
  --danger: #e5605c;
  --danger-soft: rgba(229, 96, 92, 0.14);
  --success: #5fc48d;
  --success-soft: rgba(95, 196, 141, 0.14);
  --suit-red: #e5605c;
  --suit-black: #dfe6e1;

  /* Book colors (spec: clean = red, dirty = black) */
  --book-clean: #b8322f;
  --book-dirty: #22302b;
  --book-wild: #6b4fa8;
  --book-special: #2a6f8f;

  /* Type */
  --font-body: "Inter", system-ui, -apple-system, "Segoe UI", sans-serif;
  --font-display: "Playfair Display", Georgia, "Times New Roman", serif;
  --font-numeric: var(--font-body);
  --text-xs: 0.75rem;
  --text-sm: 0.875rem;
  --text-md: 1rem;
  --text-lg: 1.25rem;
  --text-xl: 1.75rem;
  --text-2xl: 2.5rem;

  /* Shape and depth */
  --radius: 14px;
  --radius-sm: 8px;
  --radius-pill: 999px;
  --shadow: 0 10px 30px rgba(0, 0, 0, 0.45), 0 1px 0 rgba(255, 255, 255, 0.04) inset;
  --shadow-sm: 0 2px 8px rgba(0, 0, 0, 0.35);
  --leader-glow: 0 0 0 1px var(--accent), 0 0 28px rgba(212, 175, 55, 0.35);
  --focus-ring: 0 0 0 3px rgba(212, 175, 55, 0.55);

  /* Layout */
  --topbar-height: 56px;

  /* Space and motion */
  --space-1: 4px;
  --space-2: 8px;
  --space-3: 12px;
  --space-4: 16px;
  --space-5: 24px;
  --space-6: 36px;
  --ease: cubic-bezier(0.2, 0.8, 0.2, 1);
  --duration: 180ms;
}

/* ---------- Base ---------- */

*, *::before, *::after { box-sizing: border-box; }

html, body {
  margin: 0;
  min-height: 100%;
  background: var(--bg);
  color: var(--text);
  font-family: var(--font-body);
  font-size: var(--text-md);
  line-height: 1.5;
  -webkit-font-smoothing: antialiased;
}

body { background: var(--bg-felt), var(--bg); background-attachment: fixed; }

h1, h2, h3 { font-family: var(--font-display); font-weight: 700; letter-spacing: 0.01em; margin: 0; }
h1 { font-size: var(--text-2xl); }
h2 { font-size: var(--text-xl); }
h3 { font-size: var(--text-lg); }
p { margin: 0; }
a { color: var(--accent); }
.muted { color: var(--text-muted); }
.faint { color: var(--text-faint); }
.num { font-family: var(--font-numeric); font-variant-numeric: tabular-nums; }

:focus-visible { outline: none; box-shadow: var(--focus-ring); }

@media (prefers-reduced-motion: reduce) {
  *, *::before, *::after { animation: none !important; transition: none !important; }
}

/* ---------- Layout ---------- */

.app { min-height: 100vh; display: flex; flex-direction: column; }

.topbar {
  display: flex; align-items: center; gap: var(--space-4);
  min-height: var(--topbar-height);
  padding: var(--space-2) var(--space-5);
  border-bottom: 1px solid var(--border);
  background: color-mix(in srgb, var(--bg) 70%, transparent);
  backdrop-filter: blur(8px);
  position: sticky; top: 0; z-index: 10;
}
.brand { font-family: var(--font-display); font-size: var(--text-lg); color: var(--accent); text-decoration: none; }
.brand .suits { letter-spacing: 0.15em; margin-right: var(--space-2); }
.topbar .spacer { flex: 1; }

.page { width: 100%; max-width: 1100px; margin: 0 auto; padding: var(--space-5); display: flex; flex-direction: column; gap: var(--space-5); }
.page-header { display: flex; align-items: flex-end; justify-content: space-between; gap: var(--space-4); flex-wrap: wrap; }
.row { display: flex; gap: var(--space-3); align-items: center; flex-wrap: wrap; }
.row.spread { gap: var(--space-6); }
/* Keeps Save in reach while scrolling through several team columns. */
.page-header.sticky {
  position: sticky; top: var(--topbar-height); z-index: 5;
  margin: calc(-1 * var(--space-3)) calc(-1 * var(--space-5)) 0;
  padding: var(--space-3) var(--space-5);
  background: color-mix(in srgb, var(--bg) 88%, transparent);
  backdrop-filter: blur(8px);
  border-bottom: 1px solid var(--border);
}
.stack { display: flex; flex-direction: column; gap: var(--space-3); }
.grid { display: grid; gap: var(--space-4); grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); }
.columns { display: grid; gap: var(--space-4); grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); align-items: start; }

@media (max-width: 768px) {
  .page { padding: var(--space-4); }
  .columns { grid-template-columns: 1fr; }
  h1 { font-size: var(--text-xl); }
}

/* ---------- Surfaces ---------- */

.card {
  background: var(--bg-elevated);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow);
  padding: var(--space-5);
  display: flex; flex-direction: column; gap: var(--space-4);
}
.card.hero { border-color: var(--border-strong); background: linear-gradient(160deg, var(--accent-soft), transparent 60%), var(--bg-elevated); }
.card-title { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); }

.tag {
  display: inline-flex; align-items: center; gap: var(--space-1);
  padding: 2px var(--space-2); border-radius: var(--radius-pill);
  font-size: var(--text-xs); font-weight: 600; letter-spacing: 0.04em; text-transform: uppercase;
  background: var(--accent-soft); color: var(--accent);
}
.tag.success { background: var(--success-soft); color: var(--success); }
.tag.danger { background: var(--danger-soft); color: var(--danger); }

/* ---------- Buttons and inputs ---------- */

button, .button {
  font: inherit; cursor: pointer;
  display: inline-flex; align-items: center; justify-content: center; gap: var(--space-2);
  padding: var(--space-2) var(--space-4);
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-strong);
  background: transparent; color: var(--text);
  text-decoration: none;
  transition: background var(--duration) var(--ease), transform var(--duration) var(--ease), border-color var(--duration) var(--ease);
}
button:hover:not(:disabled), .button:hover { background: var(--accent-soft); border-color: var(--accent); }
button:active:not(:disabled) { transform: translateY(1px); }
button:disabled { opacity: 0.45; cursor: not-allowed; }
button.primary, .button.primary { background: var(--accent); color: var(--accent-contrast); border-color: var(--accent); font-weight: 600; }
button.primary:hover:not(:disabled), .button.primary:hover { background: var(--accent-hover); }
button.danger { border-color: var(--danger); color: var(--danger); }
button.danger:hover:not(:disabled) { background: var(--danger-soft); }
button.ghost { border-color: transparent; }
button.big, .button.big { padding: var(--space-3) var(--space-5); font-size: var(--text-lg); }
button.selected { background: var(--accent-soft); border-color: var(--accent); color: var(--accent); }

input, select {
  font: inherit; color: var(--text);
  background: var(--bg-sunken);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: var(--space-2) var(--space-3);
  min-width: 0;
}
input:focus, select:focus { border-color: var(--accent); }
input[type="number"] { width: 7em; font-variant-numeric: tabular-nums; }
label.field { display: flex; flex-direction: column; gap: var(--space-1); font-size: var(--text-sm); color: var(--text-muted); }
label.check { display: inline-flex; align-items: center; gap: var(--space-2); cursor: pointer; }
input[type="checkbox"] { accent-color: var(--accent); width: 1.1em; height: 1.1em; }

.stepper { display: inline-flex; align-items: center; border: 1px solid var(--border); border-radius: var(--radius-pill); overflow: hidden; }
.stepper button { border: none; border-radius: 0; padding: var(--space-1) var(--space-3); }
.stepper .value { min-width: 2.2em; text-align: center; font-variant-numeric: tabular-nums; }
.stepper-row { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); }

.error { color: var(--danger); font-size: var(--text-sm); }
.issues { margin: 0; padding-left: var(--space-5); color: var(--danger); font-size: var(--text-sm); }

/* ---------- Scoreboard ---------- */

.standings { display: flex; flex-direction: column; gap: var(--space-3); }
.standing {
  display: grid; grid-template-columns: 3rem 1fr auto; align-items: center; gap: var(--space-4);
  padding: var(--space-4) var(--space-5);
  background: var(--bg-elevated); border: 1px solid var(--border); border-radius: var(--radius);
  transition: box-shadow var(--duration) var(--ease);
}
.standing.leader { box-shadow: var(--leader-glow); border-color: var(--accent); }
.standing .rank { font-family: var(--font-display); font-size: var(--text-xl); color: var(--text-faint); text-align: center; }
.standing.leader .rank { color: var(--accent); }
.standing .team-name { font-weight: 600; font-size: var(--text-lg); }
.standing .players { color: var(--text-muted); font-size: var(--text-sm); }
.standing .total { font-family: var(--font-display); font-size: var(--text-2xl); font-variant-numeric: tabular-nums; }

.meta-strip { display: flex; gap: var(--space-5); flex-wrap: wrap; color: var(--text-muted); }
.meta-strip strong { color: var(--text); font-variant-numeric: tabular-nums; }

table.rounds { width: 100%; border-collapse: collapse; font-variant-numeric: tabular-nums; }
table.rounds th, table.rounds td { padding: var(--space-2) var(--space-3); text-align: right; border-bottom: 1px solid var(--border); }
table.rounds th:first-child, table.rounds td:first-child { text-align: left; }
table.rounds th { color: var(--text-muted); font-weight: 600; font-size: var(--text-sm); }
table.rounds tbody tr { cursor: pointer; }
table.rounds tbody tr:hover { background: var(--accent-soft); }
table.rounds tfoot td { font-weight: 700; border-bottom: none; }
.neg { color: var(--danger); }
.pos { color: var(--success); }

/* ---------- Score Round ---------- */

.team-column h3 { display: flex; justify-content: space-between; align-items: baseline; }
.subtotal { font-family: var(--font-display); color: var(--accent); font-variant-numeric: tabular-nums; }
.chips { display: flex; flex-wrap: wrap; gap: var(--space-1); }
.chip { padding: var(--space-1) var(--space-2); min-width: 2.4em; border-radius: var(--radius-sm); font-weight: 600; }
.chip.wild { border-color: var(--book-wild); }

.books { display: flex; flex-direction: column; gap: var(--space-2); }
.book {
  display: grid; grid-template-columns: auto 1fr auto; gap: var(--space-3); align-items: center;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  border-left: 4px solid var(--book-dirty);
  background: var(--bg-sunken);
}
.book.clean { border-left-color: var(--book-clean); }
.book.wild { border-left-color: var(--book-wild); }
.book.special { border-left-color: var(--book-special); }
.book.invalid { border-left-color: var(--danger); background: var(--danger-soft); }
.book .face {
  width: 2.4em; height: 3.2em; display: grid; place-items: center;
  border-radius: 6px; background: var(--text); color: var(--accent-contrast);
  font-family: var(--font-display); font-weight: 700; box-shadow: var(--shadow-sm);
}
.book .wilds { display: flex; gap: var(--space-3); flex-wrap: wrap; font-size: var(--text-sm); color: var(--text-muted); }
.book .value { text-align: right; font-variant-numeric: tabular-nums; }
.book .kind { font-size: var(--text-xs); color: var(--text-muted); }

.counter-panel { border: 1px dashed var(--border-strong); border-radius: var(--radius-sm); padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-2); }
.counter-grid { display: grid; gap: var(--space-2) var(--space-4); align-items: center; }

/* ---------- Summary ---------- */

@keyframes reveal { from { opacity: 0; transform: translateY(12px) scale(0.98); } to { opacity: 1; transform: none; } }
.reveal { animation: reveal 420ms var(--ease) both; }
.reveal:nth-child(2) { animation-delay: 120ms; }
.reveal:nth-child(3) { animation-delay: 240ms; }
.reveal:nth-child(4) { animation-delay: 360ms; }
.reveal:nth-child(n + 5) { animation-delay: 480ms; }
.winner { text-align: center; padding: var(--space-6) var(--space-5); }
.winner .trophy { font-size: 4rem; filter: drop-shadow(0 0 18px rgba(212, 175, 55, 0.6)); }
.winner h1 { color: var(--accent); }
pre.ascii { font-family: ui-monospace, "SFMono-Regular", Consolas, monospace; color: var(--accent); line-height: 1.1; margin: 0; text-align: center; }

/* ---------- Home ---------- */

.home-hero { display: flex; flex-direction: column; align-items: center; gap: var(--space-3); padding: var(--space-6) 0 var(--space-4); text-align: center; }
.home-hero .suits { font-size: var(--text-xl); letter-spacing: 0.4em; }
.suit-red { color: var(--suit-red); }
.suit-black { color: var(--suit-black); }
.nav-tiles .button { flex-direction: column; padding: var(--space-5); border-radius: var(--radius); background: var(--bg-elevated); border-color: var(--border); }

/* ---------- Toasts and dialogs ---------- */

.toasts { position: fixed; right: var(--space-5); bottom: var(--space-5); display: flex; flex-direction: column; gap: var(--space-2); z-index: 50; max-width: 420px; }
.toast { background: var(--bg-elevated); border: 1px solid var(--border-strong); border-left: 4px solid var(--accent); border-radius: var(--radius-sm); padding: var(--space-3) var(--space-4); box-shadow: var(--shadow); display: flex; gap: var(--space-3); align-items: start; animation: reveal 240ms var(--ease) both; }
.toast.error { border-left-color: var(--danger); }
.toast .message { flex: 1; }

.backdrop { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.55); display: grid; place-items: center; z-index: 40; padding: var(--space-5); }
.dialog { max-width: 520px; width: 100%; }
.round-total { font-family: var(--font-display); font-size: var(--text-2xl); font-variant-numeric: tabular-nums; }
```

- [ ] **Step 5: Create `apps/dioxus/src/theme.rs` with exactly this**

```rust
//! Stylesheets: bundled fonts, the Midnight felt base and the active theme (spec §7).
//!
//! Fonts are embedded as `data:` URLs so the app works offline, needs no asset
//! server, and the same `@font-face` CSS can go into theme previews later.

use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hkf_core::error::{StoreError, ThemeError};
use hkf_core::store::Store;
use hkf_core::theme::BUILTIN_THEME_SLUG;

pub const BASE_CSS: &str = include_str!("../../../shared/theme/base.css");

const INTER: &[u8] = include_bytes!("../../../shared/theme/fonts/inter-variable.woff2");
const PLAYFAIR: &[u8] =
    include_bytes!("../../../shared/theme/fonts/playfair-display-variable.woff2");

/// The webview's Content-Security-Policy (spec §7): nothing remote, ever.
/// `'unsafe-inline'` scripts are needed by the Dioxus desktop bridge, and
/// `ws://127.0.0.1:*` is how Dioxus desktop 0.7 sends every screen update to
/// the webview (dioxus-desktop `edits.rs`): without it the window stays blank.
pub const CSP: &str = "default-src 'self'; \
    script-src 'self' 'unsafe-inline'; \
    style-src 'self' 'unsafe-inline'; \
    img-src 'self' data:; \
    font-src 'self' data:; \
    connect-src 'self' ipc: http://ipc.localhost ws://127.0.0.1:*; \
    object-src 'none'; base-uri 'none'; form-action 'none'";

/// `@font-face` rules for the bundled fonts.
pub static FONT_FACES: LazyLock<String> = LazyLock::new(|| {
    let face = |family: &str, bytes: &[u8]| {
        format!(
            "@font-face {{ font-family: \"{family}\"; font-style: normal; font-weight: 100 900; \
             font-display: swap; src: url(\"data:font/woff2;base64,{}\") format(\"woff2\"); }}\n",
            STANDARD.encode(bytes)
        )
    };
    face("Inter", INTER) + &face("Playfair Display", PLAYFAIR)
});

/// The active theme's CSS, layered over the base. Midnight felt (the base
/// itself) has none. A theme that is missing or unreadable falls back to
/// Midnight felt; the second value says so, for a toast.
pub fn active_theme_css(store: &Store, slug: &str) -> (String, Option<String>) {
    if slug == BUILTIN_THEME_SLUG || slug.is_empty() {
        return (String::new(), None);
    }
    match store.theme_css(slug) {
        Ok(css) => (css, None),
        Err(StoreError::Theme(ThemeError::NotFound(_)) | StoreError::NotFound(_)) => (
            String::new(),
            Some(format!("Theme “{slug}” is gone, so Midnight felt is back.")),
        ),
        Err(e) => (
            String::new(),
            Some(format!("Couldn't load theme “{slug}”: {e}")),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csp_allows_the_dioxus_bridge_and_nothing_remote() {
        assert!(CSP.contains("connect-src 'self' ipc: http://ipc.localhost ws://127.0.0.1:*;"));
        assert!(!CSP.contains("https:"));
        assert_eq!(
            CSP.matches('*').count(),
            1,
            "only the local websocket port is open-ended"
        );
        assert!(!CSP.contains("unsafe-eval"));
    }

    #[test]
    fn base_css_passes_theme_validation() {
        // Not uploaded, but it must follow the same rules as any theme.
        hkf_core::theme::validate_css(BASE_CSS).unwrap();
    }

    #[test]
    fn base_declares_every_token_the_spec_names() {
        for token in [
            "--bg:",
            "--bg-elevated:",
            "--text:",
            "--text-muted:",
            "--accent:",
            "--accent-contrast:",
            "--danger:",
            "--success:",
            "--font-body:",
            "--font-display:",
            "--radius:",
            "--shadow:",
            "--leader-glow:",
        ] {
            assert!(BASE_CSS.contains(token), "missing {token}");
        }
    }

    #[test]
    fn fonts_are_inline_woff2() {
        assert_eq!(FONT_FACES.matches("data:font/woff2;base64,").count(), 2);
        hkf_core::theme::validate_css(&FONT_FACES).unwrap();
    }

    #[test]
    fn missing_theme_falls_back_with_a_message() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        assert_eq!(
            active_theme_css(&store, BUILTIN_THEME_SLUG),
            (String::new(), None)
        );
        let (css, message) = active_theme_css(&store, "ocean");
        assert!(css.is_empty());
        assert!(message.unwrap().contains("Midnight felt"));

        store
            .import_theme("ocean.css", ":root { --accent: #3fa7d6; }")
            .unwrap();
        let (css, message) = active_theme_css(&store, "ocean");
        assert!(css.contains("#3fa7d6"));
        assert!(message.is_none());
    }
}
```

- [ ] **Step 6: Create `apps/dioxus/src/lib.rs` with exactly this**

```rust
//! The Dioxus desktop app for scoring Hand & Foot and Hand, Knee & Foot.
//! All scoring, validation and saving lives in `hkf-core`; this crate only
//! holds UI state and renders what the core returns.

pub mod theme;
```

- [ ] **Step 7: Create `apps/dioxus/src/main.rs` with exactly this**

```rust
//! Replaced in Task 7.

fn main() {}
```

- [ ] **Step 8: Replace `.github/workflows/ci.yml` with exactly this**

```yaml
name: CI
on:
  push:
    branches: [master]
  pull_request:

permissions:
  contents: read

jobs:
  test:
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-latest, macos-latest, windows-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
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
```

- [ ] **Step 9: Run the tests**

Run: `cargo test -p hkf-dioxus theme`
Expected: all pass, 5 in total across the test binaries it runs.

- [ ] **Step 10: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 11: Commit**

```bash
git add Cargo.toml apps/dioxus/Cargo.toml shared/theme/base.css apps/dioxus/src/theme.rs apps/dioxus/src/lib.rs apps/dioxus/src/main.rs .github/workflows/ci.yml shared/theme/fonts/inter-variable.woff2 shared/theme/fonts/playfair-display-variable.woff2 shared/theme/fonts/OFL-inter.txt shared/theme/fonts/OFL-playfair-display.txt Cargo.lock
git commit -m "feat(dioxus): app crate, Midnight felt base theme and bundled fonts"
```

### Task 3: Model: score formatting and the card counter

Pure helpers: `4,860`-style numbers, and the card-counter maths (spec §4.5).

**Files:**
- Create: `apps/dioxus/src/model/mod.rs`
- Create: `apps/dioxus/src/model/format.rs`
- Create: `apps/dioxus/src/model/counter.rs`
- Modify: `apps/dioxus/src/lib.rs`

- [ ] **Step 1: Create `apps/dioxus/src/model/mod.rs` with exactly this**

```rust
//! UI-independent state and helpers. Everything here is plain Rust and unit-tested.

pub mod counter;
pub mod format;
```

- [ ] **Step 2: Create `apps/dioxus/src/model/format.rs` with exactly this**

```rust
//! Number formatting for scores.

use hkf_core::Points;

/// `4860` → `"4,860"`, `-305` → `"-305"`.
pub fn points(value: Points) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    if value < 0 {
        format!("-{grouped}")
    } else {
        grouped
    }
}

/// Like [`points`], with a `+` on positive values: `"+1,240"`, `"-305"`, `"0"`.
pub fn signed(value: Points) -> String {
    if value > 0 {
        format!("+{}", points(value))
    } else {
        points(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_thousands() {
        assert_eq!(points(0), "0");
        assert_eq!(points(999), "999");
        assert_eq!(points(4860), "4,860");
        assert_eq!(points(1_234_567), "1,234,567");
        assert_eq!(points(-305), "-305");
        assert_eq!(points(-10_365), "-10,365");
        assert_eq!(points(i64::MIN), "-9,223,372,036,854,775,808");
    }

    #[test]
    fn signs() {
        assert_eq!(signed(1240), "+1,240");
        assert_eq!(signed(-305), "-305");
        assert_eq!(signed(0), "0");
    }
}
```

- [ ] **Step 3: Create `apps/dioxus/src/model/counter.rs` with exactly this**

```rust
//! The card-counter helper (spec §4.5): +/− per card category, one column per pile.

use hkf_core::cards::{CardCounts, CardValues, count_points};
use hkf_core::rules::Pile;

pub fn pile_label(pile: Pile) -> &'static str {
    match pile {
        Pile::Hand => "Hand",
        Pile::Knee => "Knee",
        Pile::Foot => "Foot",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardCategory {
    Joker,
    Two,
    Ace,
    EightToKing,
    FourToSeven,
    BlackThree,
}

impl CardCategory {
    /// Red 3s are not here: they have their own fields on a round entry.
    pub const ALL: [CardCategory; 6] = [
        CardCategory::Joker,
        CardCategory::Two,
        CardCategory::Ace,
        CardCategory::EightToKing,
        CardCategory::FourToSeven,
        CardCategory::BlackThree,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CardCategory::Joker => "Joker",
            CardCategory::Two => "2",
            CardCategory::Ace => "A",
            CardCategory::EightToKing => "8–K",
            CardCategory::FourToSeven => "4–7",
            CardCategory::BlackThree => "Black 3",
        }
    }

    pub fn value(self, values: &CardValues) -> i32 {
        match self {
            CardCategory::Joker => values.joker,
            CardCategory::Two => values.two,
            CardCategory::Ace => values.ace,
            CardCategory::EightToKing => values.eight_to_king,
            CardCategory::FourToSeven => values.four_to_seven,
            CardCategory::BlackThree => values.black_three,
        }
    }

    pub fn get(self, counts: &CardCounts) -> u32 {
        match self {
            CardCategory::Joker => counts.jokers,
            CardCategory::Two => counts.twos,
            CardCategory::Ace => counts.aces,
            CardCategory::EightToKing => counts.eight_to_king,
            CardCategory::FourToSeven => counts.four_to_seven,
            CardCategory::BlackThree => counts.black_threes,
        }
    }

    pub fn set(self, counts: &mut CardCounts, n: u32) {
        let field = match self {
            CardCategory::Joker => &mut counts.jokers,
            CardCategory::Two => &mut counts.twos,
            CardCategory::Ace => &mut counts.aces,
            CardCategory::EightToKing => &mut counts.eight_to_king,
            CardCategory::FourToSeven => &mut counts.four_to_seven,
            CardCategory::BlackThree => &mut counts.black_threes,
        };
        *field = n;
    }
}

/// Points for all piles together, as the non-negative number a round-entry
/// field holds (custom rules with negative card values clamp at 0).
pub fn total(values: &CardValues, piles: &[CardCounts]) -> u32 {
    let sum = piles
        .iter()
        .map(|counts| count_points(values, counts))
        .fold(0i64, i64::saturating_add);
    u32::try_from(sum.max(0)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_and_set_every_category() {
        let mut counts = CardCounts::default();
        for (i, category) in CardCategory::ALL.into_iter().enumerate() {
            category.set(&mut counts, i as u32 + 1);
        }
        let read: Vec<u32> = CardCategory::ALL.iter().map(|c| c.get(&counts)).collect();
        assert_eq!(read, [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn totals_add_up_across_piles() {
        let values = CardValues::default();
        let hand = CardCounts {
            jokers: 1,
            aces: 2,
            ..CardCounts::default()
        }; // 50 + 40
        let foot = CardCounts {
            four_to_seven: 3,
            black_threes: 1,
            ..CardCounts::default()
        }; // 15 + 5
        assert_eq!(total(&values, &[hand, foot]), 110);
        assert_eq!(total(&values, &[]), 0);
    }

    #[test]
    fn negative_totals_clamp_to_zero() {
        let values = CardValues {
            joker: -50,
            ..CardValues::default()
        };
        let counts = CardCounts {
            jokers: 2,
            ..CardCounts::default()
        };
        assert_eq!(total(&values, &[counts]), 0);
    }
}
```

- [ ] **Step 4: Replace `apps/dioxus/src/lib.rs` with exactly this**

```rust
//! The Dioxus desktop app for scoring Hand & Foot and Hand, Knee & Foot.
//! All scoring, validation and saving lives in `hkf-core`; this crate only
//! holds UI state and renders what the core returns.

pub mod model;
pub mod theme;
```

- [ ] **Step 5: Run the tests**

Run: `cargo test -p hkf-dioxus model::`
Expected: all pass, 5 in total across the test binaries it runs.

- [ ] **Step 6: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 7: Commit**

```bash
git add apps/dioxus/src/model/mod.rs apps/dioxus/src/model/format.rs apps/dioxus/src/model/counter.rs apps/dioxus/src/lib.rs
git commit -m "feat(dioxus): score formatting and card-counter model"
```

### Task 4: Model: the New Game form

Rule set, team layout, seats, default team names. One player per seat; seating someone again moves them.

**Files:**
- Modify: `apps/dioxus/src/model/mod.rs`
- Create: `apps/dioxus/src/model/setup.rs`

- [ ] **Step 1: Replace `apps/dioxus/src/model/mod.rs` with exactly this**

```rust
//! UI-independent state and helpers. Everything here is plain Rust and unit-tested.

pub mod counter;
pub mod format;
pub mod setup;
```

- [ ] **Step 2: Create `apps/dioxus/src/model/setup.rs` with exactly this**

```rust
//! The New Game form: rule set, team layout and seats (spec §5, §8.2).

use std::collections::HashSet;

use hkf_core::game::{Team, default_team_name};
use hkf_core::ids::{PlayerId, PresetId};
use hkf_core::roster::Roster;

/// Quick layouts offered as buttons: (label, teams, players per team).
/// Anything else (5–6 players, uneven teams) is built with add/remove team
/// and the per-team seat stepper.
pub const LAYOUTS: [(&str, usize, usize); 6] = [
    ("2 teams of 2", 2, 2),
    ("3 teams of 2", 3, 2),
    ("2 teams of 3", 2, 3),
    ("2 players", 2, 1),
    ("3 players", 3, 1),
    ("4 players", 4, 1),
];

pub const MAX_TEAMS: usize = 6;
pub const MAX_PER_TEAM: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamDraft {
    /// Optional; blank means "use the players' names".
    pub name: String,
    pub seats: Vec<Option<PlayerId>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGameDraft {
    pub preset: Option<PresetId>,
    pub teams: Vec<TeamDraft>,
}

impl NewGameDraft {
    pub fn new(teams: usize, per_team: usize) -> Self {
        let mut draft = Self {
            preset: None,
            teams: Vec::new(),
        };
        draft.set_layout(teams, per_team);
        draft
    }

    /// `(teams, players per team)` when every team has the same number of
    /// seats; `None` for uneven teams.
    pub fn layout(&self) -> Option<(usize, usize)> {
        let per_team = self.teams.first()?.seats.len();
        self.teams
            .iter()
            .all(|t| t.seats.len() == per_team)
            .then_some((self.teams.len(), per_team))
    }

    /// True when every team has exactly one seat (a game of individuals).
    pub fn individuals(&self) -> bool {
        self.teams.iter().all(|t| t.seats.len() == 1)
    }

    /// Add a team with as many seats as the last one. Up to `MAX_TEAMS`.
    pub fn add_team(&mut self) {
        if self.teams.len() < MAX_TEAMS {
            let seats = self.teams.last().map_or(1, |t| t.seats.len());
            self.teams.push(TeamDraft {
                name: String::new(),
                seats: vec![None; seats],
            });
        }
    }

    /// Remove a team (its players are unseated). At least 2 teams stay.
    pub fn remove_team(&mut self, team: usize) {
        if self.teams.len() > 2 && team < self.teams.len() {
            self.teams.remove(team);
        }
    }

    /// Give one team `seats` seats (1..=`MAX_PER_TEAM`), keeping who fits.
    pub fn set_seats(&mut self, team: usize, seats: usize) {
        if let Some(t) = self.teams.get_mut(team) {
            t.seats.resize(seats.clamp(1, MAX_PER_TEAM), None);
        }
    }

    /// Change the layout, keeping names and seated players that still fit.
    pub fn set_layout(&mut self, teams: usize, per_team: usize) {
        let teams = teams.clamp(2, MAX_TEAMS);
        let per_team = per_team.clamp(1, MAX_PER_TEAM);
        self.teams.resize_with(teams, || TeamDraft {
            name: String::new(),
            seats: Vec::new(),
        });
        for team in &mut self.teams {
            team.seats.resize(per_team, None);
        }
    }

    /// Seat a player. A player can only sit in one seat, so seating someone
    /// who is already seated elsewhere moves them.
    pub fn seat(&mut self, team: usize, seat: usize, player: Option<PlayerId>) {
        if let Some(p) = player {
            for t in &mut self.teams {
                for s in &mut t.seats {
                    if *s == Some(p) {
                        *s = None;
                    }
                }
            }
        }
        if let Some(slot) = self.teams.get_mut(team).and_then(|t| t.seats.get_mut(seat)) {
            *slot = player;
        }
    }

    pub fn seated(&self) -> HashSet<PlayerId> {
        self.teams
            .iter()
            .flat_map(|t| t.seats.iter().flatten().copied())
            .collect()
    }

    /// What still stops the game from starting. Empty = ready.
    pub fn problems(&self) -> Vec<&'static str> {
        let mut problems = Vec::new();
        if self.preset.is_none() {
            problems.push("Pick a rule set.");
        }
        if self
            .teams
            .iter()
            .any(|t| t.seats.iter().any(Option::is_none))
        {
            problems.push("Fill every seat.");
        }
        problems
    }

    /// The team's name: what was typed, or the players' names joined.
    pub fn team_name(&self, team: usize, roster: &Roster) -> String {
        let Some(draft) = self.teams.get(team) else {
            return String::new();
        };
        let typed = draft.name.trim();
        if !typed.is_empty() {
            return typed.to_string();
        }
        let names: Vec<&str> = draft
            .seats
            .iter()
            .flatten()
            .filter_map(|id| roster.get(*id).map(|p| p.name.as_str()))
            .collect();
        if names.is_empty() {
            format!("Team {}", team + 1)
        } else {
            default_team_name(&names)
        }
    }

    pub fn build_teams(&self, roster: &Roster) -> Result<Vec<Team>, &'static str> {
        if let Some(problem) = self.problems().first() {
            return Err(problem);
        }
        Ok(self
            .teams
            .iter()
            .enumerate()
            .map(|(i, t)| {
                Team::new(
                    self.team_name(i, roster),
                    t.seats.iter().flatten().copied().collect(),
                )
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn roster(names: &[&str]) -> (Roster, Vec<PlayerId>) {
        let mut roster = Roster::default();
        let ids = names
            .iter()
            .map(|n| roster.add(n, Utc::now()).unwrap())
            .collect();
        (roster, ids)
    }

    #[test]
    fn layout_resizes_and_keeps_what_fits() {
        let (_, p) = roster(&["Jason", "Kim"]);
        let mut draft = NewGameDraft::new(2, 2);
        draft.seat(0, 0, Some(p[0]));
        draft.teams[0].name = "Aces".into();
        draft.set_layout(3, 1);
        assert_eq!(draft.layout(), Some((3, 1)));
        assert_eq!(draft.teams[0].seats, vec![Some(p[0])]);
        assert_eq!(draft.teams[0].name, "Aces");
        draft.set_layout(1, 9); // clamped
        assert_eq!(draft.layout(), Some((2, MAX_PER_TEAM)));
    }

    #[test]
    fn custom_layouts_allow_uneven_teams_and_more_players() {
        let (roster, p) = roster(&["A", "B", "C"]);
        let mut draft = NewGameDraft::new(2, 2);
        draft.set_seats(1, 1);
        assert_eq!(draft.layout(), None);
        assert!(!draft.individuals());
        draft.seat(0, 0, Some(p[0]));
        draft.seat(0, 1, Some(p[1]));
        draft.seat(1, 0, Some(p[2]));
        draft.preset = Some(PresetId::new("builtin-hf"));
        let teams = draft.build_teams(&roster).unwrap();
        assert_eq!((teams[0].players.len(), teams[1].players.len()), (2, 1));

        let mut six = NewGameDraft::new(4, 1);
        six.add_team();
        six.add_team();
        six.add_team(); // capped
        assert_eq!(six.layout(), Some((MAX_TEAMS, 1)));
        assert!(six.individuals());
        six.remove_team(0);
        assert_eq!(six.teams.len(), 5);
        let mut two = NewGameDraft::new(2, 1);
        two.remove_team(0); // at least two teams stay
        assert_eq!(two.teams.len(), 2);
    }

    #[test]
    fn seating_a_player_again_moves_them() {
        let (_, p) = roster(&["Jason"]);
        let mut draft = NewGameDraft::new(2, 2);
        draft.seat(0, 0, Some(p[0]));
        draft.seat(1, 1, Some(p[0]));
        assert_eq!(draft.teams[0].seats[0], None);
        assert_eq!(draft.teams[1].seats[1], Some(p[0]));
        assert_eq!(draft.seated().len(), 1);
    }

    #[test]
    fn problems_until_ready() {
        let (_, p) = roster(&["A", "B"]);
        let mut draft = NewGameDraft::new(2, 1);
        assert_eq!(draft.problems(), ["Pick a rule set.", "Fill every seat."]);
        draft.preset = Some(PresetId::new("builtin-hf"));
        draft.seat(0, 0, Some(p[0]));
        draft.seat(1, 0, Some(p[1]));
        assert!(draft.problems().is_empty());
    }

    #[test]
    fn team_names_default_to_players() {
        let (roster, p) = roster(&["Jason", "Kim", "Pat"]);
        let mut draft = NewGameDraft::new(2, 2);
        draft.preset = Some(PresetId::new("builtin-hf"));
        draft.seat(0, 0, Some(p[0]));
        draft.seat(0, 1, Some(p[1]));
        assert_eq!(draft.team_name(0, &roster), "Jason & Kim");
        assert_eq!(draft.team_name(1, &roster), "Team 2");
        draft.teams[1].name = "  The Deuces ".into();
        assert_eq!(draft.team_name(1, &roster), "The Deuces");
        assert_eq!(draft.build_teams(&roster), Err("Fill every seat."));
    }

    #[test]
    fn builds_teams() {
        let (roster, p) = roster(&["A", "B", "C", "D"]);
        let mut draft = NewGameDraft::new(2, 2);
        draft.preset = Some(PresetId::new("builtin-hf"));
        for (i, id) in p.iter().enumerate() {
            draft.seat(i / 2, i % 2, Some(*id));
        }
        let teams = draft.build_teams(&roster).unwrap();
        assert_eq!(teams.len(), 2);
        assert_eq!(teams[1].name, "C & D");
        assert_eq!(teams[1].players, vec![p[2], p[3]]);
    }
}
```

- [ ] **Step 3: Run the tests**

Run: `cargo test -p hkf-dioxus model::setup`
Expected: all pass, 6 in total across the test binaries it runs.

- [ ] **Step 4: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 5: Commit**

```bash
git add apps/dioxus/src/model/mod.rs apps/dioxus/src/model/setup.rs
git commit -m "feat(dioxus): new-game form model"
```

### Task 5: Model: the Score Round form

One editable `RoundEntry` per team. Scores and validation always come from the core; this only holds what was typed and keeps went-out / went-down-first exclusive.

**Files:**
- Modify: `apps/dioxus/src/model/mod.rs`
- Create: `apps/dioxus/src/model/round_draft.rs`

- [ ] **Step 1: Replace `apps/dioxus/src/model/mod.rs` with exactly this**

```rust
//! UI-independent state and helpers. Everything here is plain Rust and unit-tested.

pub mod counter;
pub mod format;
pub mod round_draft;
pub mod setup;
```

- [ ] **Step 2: Create `apps/dioxus/src/model/round_draft.rs` with exactly this**

```rust
//! The Score Round form's state: one editable `RoundEntry` per team.
//! Scoring and validation always come from `hkf-core`.

use hkf_core::book::{BookEntry, BookFace};
use hkf_core::error::{Field, ValidationIssue};
use hkf_core::ids::TeamId;
use hkf_core::rules::RuleSet;
use hkf_core::scoring::{RoundEntry, RoundScore, score_entry};
use hkf_core::validate::validate_round;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundDraft {
    /// In team order.
    pub entries: Vec<RoundEntry>,
}

impl RoundDraft {
    /// A blank entry for every team.
    pub fn new(teams: &[TeamId]) -> Self {
        Self {
            entries: teams.iter().map(|t| RoundEntry::empty(*t)).collect(),
        }
    }

    /// Start from a recorded round (for editing), in team order; teams
    /// without an entry get a blank one.
    pub fn from_entries(teams: &[TeamId], existing: &[RoundEntry]) -> Self {
        let entries = teams
            .iter()
            .map(|t| {
                existing
                    .iter()
                    .find(|e| e.team == *t)
                    .cloned()
                    .unwrap_or_else(|| RoundEntry::empty(*t))
            })
            .collect();
        Self { entries }
    }

    pub fn entry(&self, team: TeamId) -> Option<&RoundEntry> {
        self.entries.iter().find(|e| e.team == team)
    }

    /// Edit one team's entry. Does nothing for an unknown team.
    pub fn edit(&mut self, team: TeamId, change: impl FnOnce(&mut RoundEntry)) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.team == team) {
            change(entry);
        }
    }

    /// Add a book. A wild book starts as all 2s, a rank book as clean.
    pub fn add_book(&mut self, rules: &RuleSet, team: TeamId, face: BookFace) {
        let book = match face {
            BookFace::Wild => BookEntry::wild(rules.book_size, 0),
            BookFace::Rank(rank) => BookEntry::clean(rank),
        };
        self.edit(team, |e| e.books.push(book));
    }

    pub fn remove_book(&mut self, team: TeamId, index: usize) {
        self.edit(team, |e| {
            if index < e.books.len() {
                e.books.remove(index);
            }
        });
    }

    /// Only one team can go out: turning it on for one turns it off for the rest.
    pub fn set_went_out(&mut self, team: TeamId, on: bool) {
        for entry in &mut self.entries {
            entry.went_out = if entry.team == team {
                on
            } else {
                entry.went_out && !on
            };
        }
    }

    /// Only one team can go down first.
    pub fn set_went_down_first(&mut self, team: TeamId, on: bool) {
        for entry in &mut self.entries {
            entry.went_down_first = if entry.team == team {
                on
            } else {
                entry.went_down_first && !on
            };
        }
    }

    pub fn scores(&self, rules: &RuleSet) -> Vec<RoundScore> {
        self.entries.iter().map(|e| score_entry(rules, e)).collect()
    }

    pub fn issues(&self, rules: &RuleSet, teams: &[TeamId]) -> Vec<ValidationIssue> {
        validate_round(rules, teams, &self.entries)
    }
}

/// The issues for one team, e.g. to show under its column.
pub fn issues_for(issues: &[ValidationIssue], team: TeamId) -> Vec<ValidationIssue> {
    issues
        .iter()
        .filter(|i| i.team == Some(team))
        .cloned()
        .collect()
}

/// The message for one book, if it has a problem.
pub fn book_issue(issues: &[ValidationIssue], index: usize) -> Option<&str> {
    issues
        .iter()
        .find(|i| i.field == Field::Book { index })
        .map(|i| i.message.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hkf_core::cards::Rank;
    use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};

    fn teams() -> Vec<TeamId> {
        vec![TeamId::new(), TeamId::new()]
    }

    #[test]
    fn new_and_from_entries_follow_team_order() {
        let t = teams();
        assert_eq!(RoundDraft::new(&t).entries.len(), 2);
        let existing = vec![RoundEntry {
            other_table_points: 5,
            ..RoundEntry::empty(t[1])
        }];
        let draft = RoundDraft::from_entries(&t, &existing);
        assert_eq!(draft.entries[0], RoundEntry::empty(t[0]));
        assert_eq!(draft.entries[1].other_table_points, 5);
    }

    #[test]
    fn books_are_added_and_removed() {
        let t = teams();
        let rules = hand_knee_and_foot();
        let mut draft = RoundDraft::new(&t);
        draft.add_book(&rules, t[0], BookFace::Rank(Rank::King));
        draft.add_book(&rules, t[0], BookFace::Wild);
        let books = &draft.entry(t[0]).unwrap().books;
        assert_eq!(books[0], BookEntry::clean(Rank::King));
        assert_eq!(books[1], BookEntry::wild(7, 0));
        draft.remove_book(t[0], 0);
        draft.remove_book(t[0], 9); // ignored
        assert_eq!(
            draft.entry(t[0]).unwrap().books,
            vec![BookEntry::wild(7, 0)]
        );
    }

    #[test]
    fn going_out_and_down_first_are_exclusive() {
        let t = teams();
        let mut draft = RoundDraft::new(&t);
        draft.set_went_out(t[0], true);
        draft.set_went_out(t[1], true);
        assert!(!draft.entries[0].went_out && draft.entries[1].went_out);
        draft.set_went_out(t[1], false);
        assert!(!draft.entries[1].went_out);
        draft.set_went_down_first(t[0], true);
        draft.set_went_down_first(t[1], true);
        assert!(!draft.entries[0].went_down_first && draft.entries[1].went_down_first);
    }

    #[test]
    fn scores_and_issues_come_from_the_core() {
        let t = teams();
        let rules = hand_and_foot();
        let mut draft = RoundDraft::new(&t);
        draft.add_book(&rules, t[0], BookFace::Rank(Rank::Eight));
        draft.edit(t[0], |e| e.held_points = 30);
        assert_eq!(draft.scores(&rules)[0].total, 540);
        assert!(draft.issues(&rules, &t).is_empty());

        draft.add_book(&rules, t[1], BookFace::Wild); // no wild books in Hand & Foot
        let issues = draft.issues(&rules, &t);
        assert_eq!(issues_for(&issues, t[1]).len(), 1);
        assert!(issues_for(&issues, t[0]).is_empty());
        assert!(book_issue(&issues_for(&issues, t[1]), 0).is_some());
        assert!(book_issue(&issues_for(&issues, t[1]), 1).is_none());
    }
}
```

- [ ] **Step 3: Run the tests**

Run: `cargo test -p hkf-dioxus model::round_draft`
Expected: all pass, 4 in total across the test binaries it runs.

- [ ] **Step 4: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 5: Commit**

```bash
git add apps/dioxus/src/model/mod.rs apps/dioxus/src/model/round_draft.rs
git commit -m "feat(dioxus): score-round form model"
```

### Task 6: Model: game and roster sessions (revisions, conflicts)

Spec §9: the caller holds the revision. `GameSession::update` saves before it accepts a change, and turns `Conflict` / `Deleted` into choices for the UI (Reload / Overwrite, Discard / Keep). Adding a player merges cleanly, so `RosterSession::find_or_add` reloads and retries instead of asking.

**Files:**
- Modify: `apps/dioxus/src/model/mod.rs`
- Create: `apps/dioxus/src/model/session.rs`
- Create: `apps/dioxus/src/model/players.rs`

- [ ] **Step 1: Replace `apps/dioxus/src/model/mod.rs` with exactly this**

```rust
//! UI-independent state and helpers. Everything here is plain Rust and unit-tested.

pub mod counter;
pub mod format;
pub mod players;
pub mod round_draft;
pub mod session;
pub mod setup;
```

- [ ] **Step 2: Create `apps/dioxus/src/model/session.rs` with exactly this**

```rust
//! A game being played or viewed, with the revision it was loaded at
//! (spec §9: caller-held revisions). All changes go through `update`, which
//! saves before it accepts the change, so the screen never shows unsaved state.

use chrono::Utc;
use hkf_core::error::{GameError, StoreError};
use hkf_core::game::Game;
use hkf_core::ids::GameId;
use hkf_core::roster::Roster;
use hkf_core::store::{Revision, Store};

#[derive(Debug, Clone, PartialEq)]
pub struct GameSession {
    pub game: Game,
    pub revision: Revision,
}

#[derive(Debug)]
pub enum SessionError {
    /// The change itself was refused (e.g. invalid round); nothing was saved.
    Game(GameError),
    /// The file changed since we loaded it (the other app, or another window).
    /// `pending` is our version, for "Overwrite".
    Conflict {
        pending: Box<Game>,
    },
    /// The file was deleted since we loaded it. `pending` is for "Keep".
    Deleted {
        pending: Box<Game>,
    },
    Store(StoreError),
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::Game(e) => e.fmt(f),
            SessionError::Conflict { .. } => f.write_str("This game was changed somewhere else."),
            SessionError::Deleted { .. } => f.write_str("This game was deleted somewhere else."),
            SessionError::Store(e) => e.fmt(f),
        }
    }
}

impl GameSession {
    pub fn load(store: &Store, id: GameId) -> Result<Self, StoreError> {
        let loaded = store.load_game(id)?;
        Ok(Self {
            game: loaded.value,
            revision: loaded.revision,
        })
    }

    /// Save a brand-new game. Fails with `Conflict` if its file already exists.
    pub fn create(store: &Store, game: Game) -> Result<Self, StoreError> {
        let revision = store.save_game(&game, &Revision::absent())?;
        Ok(Self { game, revision })
    }

    /// Apply `change` to a copy, save it, and only then keep it.
    pub fn update(
        &mut self,
        store: &Store,
        change: impl FnOnce(&mut Game) -> Result<(), GameError>,
    ) -> Result<(), SessionError> {
        let mut next = self.game.clone();
        change(&mut next).map_err(SessionError::Game)?;
        match store.save_game(&next, &self.revision) {
            Ok(revision) => {
                self.game = next;
                self.revision = revision;
                Ok(())
            }
            Err(StoreError::Conflict { .. }) => Err(SessionError::Conflict {
                pending: Box::new(next),
            }),
            Err(StoreError::Deleted { .. }) => Err(SessionError::Deleted {
                pending: Box::new(next),
            }),
            Err(e) => Err(SessionError::Store(e)),
        }
    }

    /// "Overwrite" after a conflict, or "Keep" after a delete.
    pub fn overwrite(&mut self, store: &Store, game: Game) -> Result<(), StoreError> {
        self.revision = store.save_game_overwrite(&game)?;
        self.game = game;
        Ok(())
    }

    /// "Reload" after a conflict: take the version on disk.
    pub fn reload(&mut self, store: &Store) -> Result<(), StoreError> {
        *self = Self::load(store, self.game.id)?;
        Ok(())
    }
}

/// The most recently updated game that is still in progress, for Home's
/// Resume card.
pub fn latest_in_progress(games: &[Game]) -> Option<&Game> {
    games
        .iter()
        .filter(|g| !g.is_finished())
        .max_by_key(|g| g.updated_at)
}

/// Record a round now (convenience for `update`).
pub fn record(
    game: &mut Game,
    entries: Vec<hkf_core::scoring::RoundEntry>,
) -> Result<(), GameError> {
    game.record_round(entries, Utc::now())
}

/// "Jason & Kim" style list of a team's players, by roster name.
pub fn player_names(roster: &Roster, players: &[hkf_core::ids::PlayerId]) -> String {
    let names: Vec<&str> = players
        .iter()
        .filter_map(|id| roster.get(*id).map(|p| p.name.as_str()))
        .collect();
    names.join(" & ")
}

/// What to call a team everywhere: its name, or (for a blank name, e.g.
/// from a game saved by another app) its players, or "Team".
pub fn team_label(team: &hkf_core::game::Team, roster: &Roster) -> String {
    let name = team.name.trim();
    if !name.is_empty() {
        return name.to_string();
    }
    let players = player_names(roster, &team.players);
    if players.is_empty() {
        "Team".to_string()
    } else {
        players
    }
}

/// "Round 3 of 4", plus "(+1 optional)" when the rules have optional
/// rounds. `round` is 1-based; a finished game shows the rounds played.
pub fn round_progress(game: &Game) -> String {
    use hkf_core::game::GamePhase;
    let round = match game.phase() {
        GamePhase::NeedsRound { index } | GamePhase::OptionalRound { index } => index + 1,
        GamePhase::Finished => game.rounds.len(),
    };
    let required = game.rules.rounds.iter().filter(|r| !r.optional).count();
    let optional = game.rules.rounds.len() - required;
    if optional == 0 {
        format!("Round {round} of {required}")
    } else {
        format!("Round {round} of {required} (+{optional} optional)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hkf_core::game::Team;
    use hkf_core::ids::PlayerId;
    use hkf_core::presets::hand_and_foot;
    use hkf_core::scoring::RoundEntry;

    fn new_game() -> Game {
        let teams = vec![
            Team::new("A", vec![PlayerId::new()]),
            Team::new("B", vec![PlayerId::new()]),
        ];
        Game::new(hand_and_foot(), teams, Utc::now()).unwrap()
    }

    fn blank_round(game: &Game) -> Vec<RoundEntry> {
        game.team_ids().into_iter().map(RoundEntry::empty).collect()
    }

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        (dir, store)
    }

    #[test]
    fn create_update_and_reload() {
        let (_dir, store) = store();
        let mut session = GameSession::create(&store, new_game()).unwrap();
        let entries = blank_round(&session.game);
        session.update(&store, |g| record(g, entries)).unwrap();
        assert_eq!(session.game.rounds.len(), 1);
        let again = GameSession::load(&store, session.game.id).unwrap();
        assert_eq!(again, session);
    }

    #[test]
    fn refused_changes_leave_the_session_alone() {
        let (_dir, store) = store();
        let mut session = GameSession::create(&store, new_game()).unwrap();
        let before = session.clone();
        let err = session
            .update(&store, |g| g.finish(Utc::now()))
            .unwrap_err();
        assert!(matches!(
            err,
            SessionError::Game(GameError::NoRoundsToFinish)
        ));
        assert_eq!(session, before);
    }

    #[test]
    fn conflicts_offer_reload_or_overwrite() {
        let (_dir, store) = store();
        let mut mine = GameSession::create(&store, new_game()).unwrap();
        let mut theirs = GameSession::load(&store, mine.game.id).unwrap();
        let entries = blank_round(&theirs.game);
        theirs.update(&store, |g| record(g, entries)).unwrap();

        let entries = blank_round(&mine.game);
        let pending = match mine.update(&store, |g| record(g, entries)) {
            Err(SessionError::Conflict { pending }) => pending,
            other => panic!("expected a conflict, got {other:?}"),
        };
        assert!(
            mine.game.rounds.is_empty(),
            "nothing accepted until resolved"
        );

        let mut reloaded = mine.clone();
        reloaded.reload(&store).unwrap();
        assert_eq!(reloaded, theirs);

        mine.overwrite(&store, *pending).unwrap();
        assert_eq!(GameSession::load(&store, mine.game.id).unwrap(), mine);
    }

    #[test]
    fn deleted_games_offer_keep() {
        let (_dir, store) = store();
        let mut session = GameSession::create(&store, new_game()).unwrap();
        store.delete_game(session.game.id).unwrap();
        let entries = blank_round(&session.game);
        let pending = match session.update(&store, |g| record(g, entries)) {
            Err(SessionError::Deleted { pending }) => pending,
            other => panic!("expected deleted, got {other:?}"),
        };
        session.overwrite(&store, *pending).unwrap();
        assert_eq!(
            GameSession::load(&store, session.game.id)
                .unwrap()
                .game
                .rounds
                .len(),
            1
        );
    }

    #[test]
    fn creating_twice_is_a_conflict() {
        let (_dir, store) = store();
        let game = new_game();
        GameSession::create(&store, game.clone()).unwrap();
        assert!(matches!(
            GameSession::create(&store, game),
            Err(StoreError::Conflict { .. })
        ));
    }

    #[test]
    fn team_labels_fall_back_to_players() {
        let mut roster = Roster::default();
        let jo = roster.add("Jo", Utc::now()).unwrap();
        assert_eq!(team_label(&Team::new(" Aces ", vec![jo]), &roster), "Aces");
        assert_eq!(team_label(&Team::new("", vec![jo]), &roster), "Jo");
        assert_eq!(
            team_label(&Team::new("", vec![PlayerId::new()]), &roster),
            "Team"
        );
    }

    #[test]
    fn round_progress_counts_required_and_optional_rounds() {
        let game = new_game(); // Hand & Foot: 4 rounds
        assert_eq!(round_progress(&game), "Round 1 of 4");
        let teams = vec![
            Team::new("A", vec![PlayerId::new()]),
            Team::new("B", vec![PlayerId::new()]),
        ];
        let hkf = Game::new(hkf_core::presets::hand_knee_and_foot(), teams, Utc::now()).unwrap();
        assert_eq!(round_progress(&hkf), "Round 1 of 4 (+1 optional)");
    }

    #[test]
    fn resume_picks_the_latest_unfinished_game() {
        let mut old = new_game();
        old.updated_at -= chrono::Duration::hours(1);
        let new = new_game();
        let mut done = new_game();
        done.updated_at += chrono::Duration::hours(1);
        done.finished_at = Some(done.updated_at);
        let games = vec![old, new.clone(), done];
        assert_eq!(latest_in_progress(&games).map(|g| g.id), Some(new.id));
        assert!(latest_in_progress(&[]).is_none());
    }
}
```

- [ ] **Step 3: Create `apps/dioxus/src/model/players.rs` with exactly this**

```rust
//! The roster with its revision. Players can be added from anywhere (spec §6).

use chrono::Utc;
use hkf_core::error::StoreError;
use hkf_core::ids::PlayerId;
use hkf_core::roster::Roster;
use hkf_core::store::{Revision, Store};

#[derive(Debug, Clone, PartialEq)]
pub struct RosterSession {
    pub roster: Roster,
    pub revision: Revision,
}

impl RosterSession {
    /// The second value names a quarantined roster file, for a toast.
    pub fn load(store: &Store) -> Result<(Self, Option<String>), StoreError> {
        let (loaded, quarantined) = store.load_roster()?;
        Ok((
            Self {
                roster: loaded.value,
                revision: loaded.revision,
            },
            quarantined,
        ))
    }

    /// Seat-ready id for `name`: an active player with that name, or a new
    /// player saved at once. Adding merges cleanly, so if the roster changed
    /// elsewhere we reload and add again instead of asking.
    pub fn find_or_add(&mut self, store: &Store, name: &str) -> Result<PlayerId, String> {
        for _ in 0..3 {
            if let Some(player) = self.roster.find_active_by_name(name) {
                return Ok(player.id);
            }
            let mut next = self.roster.clone();
            let id = next.add(name, Utc::now()).map_err(|e| e.to_string())?;
            match store.save_roster(&next, &self.revision) {
                Ok(revision) => {
                    *self = Self {
                        roster: next,
                        revision,
                    };
                    return Ok(id);
                }
                Err(StoreError::Conflict { .. } | StoreError::Deleted { .. }) => {
                    let (fresh, _) = Self::load(store).map_err(|e| e.to_string())?;
                    *self = fresh;
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        Err("The player list keeps changing somewhere else. Try again.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        (dir, store)
    }

    #[test]
    fn adds_and_saves_new_players() {
        let (_dir, store) = store();
        let (mut session, _) = RosterSession::load(&store).unwrap();
        let id = session.find_or_add(&store, "Jason").unwrap();
        let (reloaded, _) = RosterSession::load(&store).unwrap();
        assert_eq!(reloaded, session);
        assert_eq!(reloaded.roster.get(id).unwrap().name, "Jason");
    }

    #[test]
    fn finds_existing_players_by_name() {
        let (_dir, store) = store();
        let (mut session, _) = RosterSession::load(&store).unwrap();
        let id = session.find_or_add(&store, "Jason").unwrap();
        assert_eq!(session.find_or_add(&store, "jason").unwrap(), id);
        assert_eq!(session.roster.active().count(), 1);
    }

    #[test]
    fn merges_with_players_added_elsewhere() {
        let (_dir, store) = store();
        let (mut mine, _) = RosterSession::load(&store).unwrap();
        let (mut theirs, _) = RosterSession::load(&store).unwrap();
        let kim = theirs.find_or_add(&store, "Kim").unwrap();
        let jason = mine.find_or_add(&store, "Jason").unwrap();
        let (on_disk, _) = RosterSession::load(&store).unwrap();
        assert!(on_disk.roster.get(kim).is_some() && on_disk.roster.get(jason).is_some());
        assert_eq!(on_disk, mine);
    }

    #[test]
    fn blank_names_are_refused() {
        let (_dir, store) = store();
        let (mut session, _) = RosterSession::load(&store).unwrap();
        assert!(session.find_or_add(&store, "   ").is_err());
    }
}
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p hkf-dioxus model::`
Expected: all pass, 27 in total across the test binaries it runs.

- [ ] **Step 5: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 6: Commit**

```bash
git add apps/dioxus/src/model/mod.rs apps/dioxus/src/model/session.rs apps/dioxus/src/model/players.rs
git commit -m "feat(dioxus): game and roster sessions with conflict handling"
```

### Task 7: App shell: state, routes, conflict dialog, test helpers, launch

Everything around the screens. Screens are placeholders here and are replaced one by one in Tasks 9–12, so every task builds and passes on its own.

**Files:**
- Create: `apps/dioxus/src/state.rs`
- Create: `apps/dioxus/src/routes.rs`
- Create: `apps/dioxus/src/app.rs`
- Create: `apps/dioxus/src/testing.rs`
- Create: `apps/dioxus/src/components/mod.rs`
- Create: `apps/dioxus/src/components/conflict.rs`
- Create: `apps/dioxus/src/screens/mod.rs`
- Create: `apps/dioxus/src/screens/home.rs`
- Create: `apps/dioxus/src/screens/new_game.rs`
- Create: `apps/dioxus/src/screens/scoreboard.rs`
- Create: `apps/dioxus/src/screens/score_round.rs`
- Create: `apps/dioxus/src/screens/round_summary.rs`
- Modify: `apps/dioxus/src/main.rs`
- Modify: `apps/dioxus/src/lib.rs`

- [ ] **Step 1: Create `apps/dioxus/src/state.rs` with exactly this**

```rust
//! App-wide state, shared with every screen through Dioxus context.

use std::sync::Arc;

use dioxus::prelude::*;
use hkf_core::store::Store;

use crate::model::players::RosterSession;
use crate::theme;

/// How long an info toast stays up.
const INFO_TOAST_TIME: std::time::Duration = std::time::Duration::from_secs(4);

#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub message: String,
    pub error: bool,
}

#[derive(Clone, Copy)]
pub struct AppState {
    /// Set at launch (`LaunchBuilder::with_context`); tests give a temp store.
    pub store: Signal<Arc<Store>>,
    pub roster: Signal<RosterSession>,
    /// The active theme's CSS (empty for Midnight felt).
    pub theme_css: Signal<String>,
    pub toasts: Signal<Vec<Toast>>,
    next_toast: Signal<u64>,
}

impl AppState {
    /// Build the state from the store, with toasts for anything that went
    /// wrong while loading (nothing here is fatal).
    pub fn load(store: Arc<Store>) -> Self {
        let mut messages = Vec::new();
        let roster = match RosterSession::load(&store) {
            Ok((roster, quarantined)) => {
                if let Some(file) = quarantined {
                    messages.push(format!(
                        "The player list was unreadable and was set aside as {file}."
                    ));
                }
                roster
            }
            Err(e) => {
                messages.push(format!("Couldn't load players: {e}"));
                RosterSession {
                    roster: Default::default(),
                    revision: hkf_core::store::Revision::absent(),
                }
            }
        };
        let active = match store.load_settings() {
            Ok((settings, quarantined)) => {
                if let Some(file) = quarantined {
                    messages.push(format!(
                        "Settings were unreadable and were set aside as {file}."
                    ));
                }
                settings.active_theme
            }
            Err(e) => {
                messages.push(format!("Couldn't load settings: {e}"));
                String::new()
            }
        };
        let (css, theme_message) = theme::active_theme_css(&store, &active);
        messages.extend(theme_message);

        let mut state = Self {
            store: Signal::new(store),
            roster: Signal::new(roster),
            theme_css: Signal::new(css),
            toasts: Signal::new(Vec::new()),
            next_toast: Signal::new(0),
        };
        for message in messages {
            state.error(message);
        }
        state
    }

    pub fn store(&self) -> Arc<Store> {
        self.store.peek().clone()
    }

    pub fn info(&mut self, message: impl Into<String>) {
        self.push(message.into(), false);
    }

    pub fn error(&mut self, message: impl Into<String>) {
        self.push(message.into(), true);
    }

    fn push(&mut self, message: String, error: bool) {
        let id = *self.next_toast.peek();
        self.next_toast.set(id + 1);
        let mut toasts = self.toasts.write();
        toasts.push(Toast { id, message, error });
        // Keep the newest few.
        let excess = toasts.len().saturating_sub(4);
        toasts.drain(..excess);
        drop(toasts);
        // Info clears itself; errors stay until dismissed, so they get read.
        if !error {
            let mut state = *self;
            // `spawn_forever`: the timer must outlive the screen that showed
            // the toast (a plain `spawn` dies with its component).
            dioxus::core::spawn_forever(async move {
                tokio::time::sleep(INFO_TOAST_TIME).await;
                state.dismiss(id);
            });
        }
    }

    pub fn dismiss(&mut self, id: u64) {
        self.toasts.write().retain(|t| t.id != id);
    }
}

/// The state, from any component below `App`.
pub fn use_app() -> AppState {
    use_context::<AppState>()
}
```

- [ ] **Step 2: Create `apps/dioxus/src/routes.rs` with exactly this**

```rust
//! Every screen's URL.
// The `Routable` derive in Dioxus 0.7.10 expands to code that rustc flags as
// unreachable; an attribute on the enum doesn't reach it, a module-level one does.
#![allow(unreachable_code)]

use dioxus::prelude::*;
use hkf_core::ids::GameId;

use crate::app::{NotFound, Shell};
use crate::screens::home::Home;
use crate::screens::new_game::NewGame;
use crate::screens::round_summary::RoundSummary;
use crate::screens::score_round::ScoreRound;
use crate::screens::scoreboard::Scoreboard;

#[derive(Clone, Debug, PartialEq, Routable)]
#[rustfmt::skip]
pub enum Route {
    #[layout(Shell)]
        #[route("/")]
        Home {},
        #[route("/new")]
        NewGame {},
        #[route("/game/:id")]
        Scoreboard { id: GameId },
        /// `index` is 0-based; recording a new round uses `index == rounds.len()`.
        #[route("/game/:id/round/:index")]
        ScoreRound { id: GameId, index: usize },
        #[route("/game/:id/summary/:index")]
        RoundSummary { id: GameId, index: usize },
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}
```

- [ ] **Step 3: Create `apps/dioxus/src/app.rs` with exactly this**

```rust
//! The root component, routes and the shell around every screen.

use std::sync::Arc;

use dioxus::prelude::*;
use hkf_core::store::Store;

use crate::state::{AppState, use_app};
use crate::theme::{BASE_CSS, FONT_FACES};

pub use crate::routes::Route;

/// The store comes from context (`LaunchBuilder::with_context` in `main`,
/// `VirtualDom::with_root_context` in tests).
#[component]
pub fn App() -> Element {
    let store = use_context::<Arc<Store>>();
    use_context_provider(|| AppState::load(store));
    rsx! { Router::<Route> {} }
}

#[component]
pub fn Shell() -> Element {
    let app = use_app();
    // Theme CSS goes in as the text of a <style> element (never parsed as
    // HTML), so `</style` in a theme couldn't escape it even if it got past
    // the core's check (spec §7).
    rsx! {
        style { {FONT_FACES.as_str()} }
        style { {BASE_CSS} }
        style { id: "active-theme", {app.theme_css.read().clone()} }
        div { class: "app",
            header { class: "topbar",
                Link { class: "brand", to: Route::Home {},
                    span { class: "suits",
                        span { class: "suit-black", "♠" }
                        span { class: "suit-red", "♥" }
                        span { class: "suit-black", "♣" }
                        span { class: "suit-red", "♦" }
                    }
                    "Hand, Knee & Foot"
                }
                div { class: "spacer" }
            }
            Outlet::<Route> {}
            Toasts {}
        }
    }
}

#[component]
fn Toasts() -> Element {
    let mut app = use_app();
    let toasts = app.toasts.read().clone();
    rsx! {
        div { class: "toasts", role: "status",
            for toast in toasts {
                div { key: "{toast.id}", class: if toast.error { "toast error" } else { "toast" },
                    span { class: "message", "{toast.message}" }
                    button { class: "ghost", "aria-label": "Dismiss", onclick: move |_| app.dismiss(toast.id), "✕" }
                }
            }
        }
    }
}

#[component]
pub fn NotFound(segments: Vec<String>) -> Element {
    rsx! {
        main { class: "page",
            div { class: "card",
                h2 { "Nothing here" }
                p { class: "muted", "That page doesn't exist." }
                Link { class: "button primary", to: Route::Home {}, "Home" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{render_route, temp_store};

    #[test]
    fn unknown_pages_fail_gently() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/no/such/page");
        assert!(html.contains("Nothing here"), "{html}");
    }
}
```

- [ ] **Step 4: Create `apps/dioxus/src/testing.rs` with exactly this**

```rust
//! Test helpers: render components and whole routes to HTML.
//!
//! Components that take event handlers need a Dioxus runtime, so tests
//! always render through a `VirtualDom` (never `dioxus_ssr::render_element`).

use std::rc::Rc;
use std::sync::Arc;

use chrono::Utc;
use dioxus::history::{History, MemoryHistory};
use dioxus::prelude::*;
use hkf_core::game::{Game, Team};
use hkf_core::ids::{GameId, PlayerId};
use hkf_core::rules::RuleSet;
use hkf_core::scoring::RoundEntry;
use hkf_core::store::Store;

use crate::app::App;
use crate::model::players::RosterSession;
use crate::model::session::GameSession;

/// Render a root component once.
pub fn render(root: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(root);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

/// Render the whole app at `path` (e.g. `/game/<id>`) over `store`.
/// Returns the full document, styles included.
pub fn render_route_full(store: &Arc<Store>, path: &str) -> String {
    let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(path));
    let mut dom = VirtualDom::new(App)
        .with_root_context(store.clone())
        .with_root_context(history);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

/// Like [`render_route_full`], but only the page markup (no `<style>`s, so
/// failure messages stay readable), with `&` and `'` unescaped.
pub fn render_route(store: &Arc<Store>, path: &str) -> String {
    let html = render_route_full(store, path);
    let start = html.find(r#"<div class="app""#).unwrap_or(0);
    html[start..]
        .replace("&#38;", "&")
        .replace("&amp;", "&")
        .replace("&#39;", "'")
}

/// A store in a temp folder (keep the guard alive for the test).
pub fn temp_store() -> (tempfile::TempDir, Arc<Store>) {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    (dir, store)
}

/// A saved two-team game with roster players "Ann & Bo" vs "Cy & Di".
pub fn saved_game(store: &Store, rules: RuleSet) -> Game {
    let (mut roster, _) = RosterSession::load(store).unwrap();
    let ids: Vec<PlayerId> = ["Ann", "Bo", "Cy", "Di"]
        .iter()
        .map(|n| roster.find_or_add(store, n).unwrap())
        .collect();
    let teams = vec![
        Team::new("Ann & Bo", vec![ids[0], ids[1]]),
        Team::new("Cy & Di", vec![ids[2], ids[3]]),
    ];
    let game = Game::new(rules, teams, Utc::now()).unwrap();
    GameSession::create(store, game).unwrap().game
}

/// Record the next round of a saved game; `entries(i)` is team `i`'s entry.
pub fn play_round(store: &Store, id: GameId, entries: impl Fn(usize) -> RoundEntry) {
    let mut session = GameSession::load(store, id).unwrap();
    let all: Vec<RoundEntry> = (0..session.game.teams.len()).map(entries).collect();
    session
        .update(store, |g| g.record_round(all, Utc::now()))
        .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use hkf_core::presets::hand_and_foot;

    #[test]
    fn helpers_save_a_game_and_record_rounds() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        play_round(&store, game.id, |i| RoundEntry::empty(teams[i]));
        let saved = GameSession::load(&store, game.id).unwrap().game;
        assert_eq!(saved.rounds.len(), 1);
        assert_eq!(saved.teams[1].name, "Cy & Di");
    }

    #[test]
    fn render_runs_components_inside_a_runtime() {
        fn root() -> Element {
            let count = use_signal(|| 3);
            rsx! { p { "count {count}" } }
        }
        assert_eq!(render(root), "<p>count 3</p>");
    }
}
```

- [ ] **Step 5: Create `apps/dioxus/src/components/mod.rs` with exactly this**

```rust
//! Reusable widgets.

pub mod conflict;
```

- [ ] **Step 6: Create `apps/dioxus/src/components/conflict.rs` with exactly this**

```rust
//! The dialog for a save that hit a conflict or a deleted file (spec §9).

use dioxus::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    /// Changed elsewhere: Reload or Overwrite.
    Changed,
    /// Deleted elsewhere: Keep (save it again) or Discard.
    Deleted,
}

#[component]
pub fn ConflictDialog(
    kind: ConflictKind,
    /// Reload (Changed) or Discard (Deleted).
    on_theirs: EventHandler<()>,
    /// Overwrite (Changed) or Keep (Deleted).
    on_mine: EventHandler<()>,
) -> Element {
    let (title, body, theirs, mine) = match kind {
        ConflictKind::Changed => (
            "Changed somewhere else",
            "This game was saved from another window or app since you opened it.",
            "Reload theirs",
            "Overwrite with mine",
        ),
        ConflictKind::Deleted => (
            "Deleted somewhere else",
            "This game was deleted from another window or app.",
            "Discard",
            "Keep it",
        ),
    };
    rsx! {
        div { class: "backdrop",
            div { class: "card dialog", role: "alertdialog", "aria-modal": "true",
                h3 { "{title}" }
                p { class: "muted", "{body}" }
                div { class: "row",
                    button { onclick: move |_| on_theirs.call(()), "{theirs}" }
                    button { class: "primary", onclick: move |_| on_mine.call(()), "{mine}" }
                }
            }
        }
    }
}
```

- [ ] **Step 7: Create `apps/dioxus/src/screens/mod.rs` with exactly this**

```rust
//! One module per screen (spec §8), plus what the game screens share.

pub mod home;
pub mod new_game;
pub mod round_summary;
pub mod score_round;
pub mod scoreboard;

use dioxus::prelude::*;
use hkf_core::error::GameError;
use hkf_core::game::Game;
use hkf_core::ids::GameId;

use crate::app::Route;
use crate::components::conflict::{ConflictDialog, ConflictKind};
use crate::model::session::{GameSession, SessionError};
use crate::state::{AppState, use_app};

/// A game screen's state: the loaded session (or why it couldn't load) and
/// a save waiting on the conflict dialog.
#[derive(Clone, Copy)]
pub struct GameHandle {
    pub session: Signal<Result<GameSession, String>>,
    pending: Signal<Option<(ConflictKind, Game)>>,
}

/// Load the game for a route. Loads once per mounted screen.
pub fn use_game(id: GameId) -> GameHandle {
    let app = use_app();
    let session =
        use_signal(move || GameSession::load(&app.store(), id).map_err(|e| e.to_string()));
    let pending = use_signal(|| None);
    GameHandle { session, pending }
}

impl GameHandle {
    /// Save a change. `true` if it was saved; otherwise the reason is shown
    /// (a toast, or the conflict dialog) and the screen keeps its state.
    pub fn apply(
        mut self,
        mut app: AppState,
        change: impl FnOnce(&mut Game) -> Result<(), GameError>,
    ) -> bool {
        let store = app.store();
        let result = match &mut *self.session.write() {
            Ok(session) => session.update(&store, change),
            Err(_) => return false,
        };
        match result {
            Ok(()) => true,
            Err(SessionError::Conflict { pending }) => {
                self.pending.set(Some((ConflictKind::Changed, *pending)));
                false
            }
            Err(SessionError::Deleted { pending }) => {
                self.pending.set(Some((ConflictKind::Deleted, *pending)));
                false
            }
            Err(e) => {
                app.error(e.to_string());
                false
            }
        }
    }
}

/// Renders the conflict dialog while a save is waiting on it.
/// `on_resolved(true)`: our version was saved after all (carry on as if the
/// save succeeded). `on_resolved(false)`: we took the version on disk.
#[component]
pub fn ConflictResolver(handle: GameHandle, on_resolved: EventHandler<bool>) -> Element {
    let mut app = use_app();
    let nav = use_navigator();
    let mut handle = handle;
    let Some((kind, _)) = handle.pending.read().clone() else {
        return rsx! {};
    };

    let theirs = move |_| {
        handle.pending.set(None);
        let store = app.store();
        match kind {
            ConflictKind::Changed => {
                let result = match &mut *handle.session.write() {
                    Ok(session) => session.reload(&store).map_err(|e| e.to_string()),
                    Err(e) => Err(e.clone()),
                };
                match result {
                    Ok(()) => app.info("Reloaded the saved version."),
                    Err(e) => app.error(e),
                }
                on_resolved.call(false);
            }
            ConflictKind::Deleted => {
                nav.push(Route::Home {});
            }
        }
    };
    let mine = move |_| {
        let Some((_, game)) = handle.pending.take() else {
            return;
        };
        let store = app.store();
        let result = match &mut *handle.session.write() {
            Ok(session) => session.overwrite(&store, game).map_err(|e| e.to_string()),
            Err(e) => Err(e.clone()),
        };
        match result {
            Ok(()) => on_resolved.call(true),
            Err(e) => app.error(e),
        }
    };
    rsx! { ConflictDialog { kind, on_theirs: theirs, on_mine: mine } }
}

impl PartialEq for GameHandle {
    fn eq(&self, other: &Self) -> bool {
        self.session == other.session && self.pending == other.pending
    }
}

/// Shown when a game can't be opened.
#[component]
pub fn LoadFailed(message: String) -> Element {
    rsx! {
        main { class: "page",
            div { class: "card",
                h2 { "Couldn't open this game" }
                p { class: "error", "{message}" }
                Link { class: "button primary", to: Route::Home {}, "Home" }
            }
        }
    }
}
```

- [ ] **Step 8: Create `apps/dioxus/src/screens/home.rs` with exactly this**

```rust
//! Placeholder until Task 9.

use dioxus::prelude::*;

#[component]
pub fn Home() -> Element {
    rsx! {
        main { class: "page", "Home" }
    }
}
```

- [ ] **Step 9: Create `apps/dioxus/src/screens/new_game.rs` with exactly this**

```rust
//! Placeholder until Task 9.

use dioxus::prelude::*;

#[component]
pub fn NewGame() -> Element {
    rsx! {
        main { class: "page", "NewGame" }
    }
}
```

- [ ] **Step 10: Create `apps/dioxus/src/screens/scoreboard.rs` with exactly this**

```rust
//! Placeholder until Task 10.

use dioxus::prelude::*;
use hkf_core::ids::GameId;

#[component]
pub fn Scoreboard(id: GameId) -> Element {
    rsx! {
        main { class: "page", "Scoreboard" }
    }
}
```

- [ ] **Step 11: Create `apps/dioxus/src/screens/score_round.rs` with exactly this**

```rust
//! Placeholder until Task 11.

use dioxus::prelude::*;
use hkf_core::ids::GameId;

#[component]
pub fn ScoreRound(id: GameId, index: usize) -> Element {
    rsx! {
        main { class: "page", "ScoreRound" }
    }
}
```

- [ ] **Step 12: Create `apps/dioxus/src/screens/round_summary.rs` with exactly this**

```rust
//! Placeholder until Task 12.

use dioxus::prelude::*;
use hkf_core::ids::GameId;

#[component]
pub fn RoundSummary(id: GameId, index: usize) -> Element {
    rsx! {
        main { class: "page", "RoundSummary" }
    }
}
```

- [ ] **Step 13: Replace `apps/dioxus/src/main.rs` with exactly this**

```rust
//! `hand-knee-foot [--reset-theme]`
//!
//! `HKF_DATA_DIR=<folder>` uses that folder instead of the OS data folder
//! (for trying things out without touching real games).

use std::sync::Arc;

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use hkf_core::store::Store;
use hkf_core::theme::BUILTIN_THEME_SLUG;
use hkf_dioxus::app::App;
use hkf_dioxus::theme::CSP;

fn main() {
    let opened = match std::env::var_os("HKF_DATA_DIR") {
        Some(dir) => Store::open(dir),
        None => Store::open_default(),
    };
    let store = match opened {
        Ok(store) => store,
        Err(e) => {
            eprintln!("hand-knee-foot: can't open the data folder: {e}");
            std::process::exit(1);
        }
    };
    if std::env::args().any(|a| a == "--reset-theme") {
        reset_theme(&store);
    }

    let window = WindowBuilder::new()
        .with_title("Hand, Knee & Foot")
        .with_inner_size(LogicalSize::new(1180.0, 820.0))
        .with_min_inner_size(LogicalSize::new(768.0, 560.0));
    let config = Config::new()
        .with_window(window)
        .with_menu(None)
        .with_background_color((15, 31, 26, 255))
        .with_custom_head(format!(
            r#"<meta http-equiv="Content-Security-Policy" content="{CSP}">"#
        ));

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .with_context(Arc::new(store))
        .launch(App);
}

/// `--reset-theme`: back to Midnight felt, for a theme that made the app unusable.
fn reset_theme(store: &Store) {
    let result = store.load_settings().and_then(|(mut settings, _)| {
        settings.active_theme = BUILTIN_THEME_SLUG.to_string();
        store.save_settings(&settings)
    });
    if let Err(e) = result {
        eprintln!("hand-knee-foot: couldn't reset the theme: {e}");
    }
}
```

- [ ] **Step 14: Replace `apps/dioxus/src/lib.rs` with exactly this**

```rust
//! The Dioxus desktop app for scoring Hand & Foot and Hand, Knee & Foot.
//! All scoring, validation and saving lives in `hkf-core`; this crate only
//! holds UI state and renders what the core returns.

pub mod app;
pub mod components;
pub mod model;
pub mod routes;
pub mod screens;
pub mod state;
#[cfg(test)]
pub(crate) mod testing;
pub mod theme;
```

- [ ] **Step 15: Run the tests**

Run: `cargo test -p hkf-dioxus`
Expected: all pass, 35 in total across the test binaries it runs.

- [ ] **Step 16: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 17: Commit**

```bash
git add apps/dioxus/src/state.rs apps/dioxus/src/routes.rs apps/dioxus/src/app.rs apps/dioxus/src/testing.rs apps/dioxus/src/components/mod.rs apps/dioxus/src/components/conflict.rs apps/dioxus/src/screens/mod.rs apps/dioxus/src/screens/home.rs apps/dioxus/src/screens/new_game.rs apps/dioxus/src/screens/scoreboard.rs apps/dioxus/src/screens/score_round.rs apps/dioxus/src/screens/round_summary.rs apps/dioxus/src/main.rs apps/dioxus/src/lib.rs
git commit -m "feat(dioxus): app shell, routes, state and conflict dialog"
```

### Task 8: Widgets: steppers, points input, card counter, player picker

The card counter keeps its counts only while open (spec §4.5: only the total is saved). The player picker adds a new player to the roster on the spot (spec §6).

**Files:**
- Modify: `apps/dioxus/src/components/mod.rs`
- Create: `apps/dioxus/src/components/inputs.rs`
- Create: `apps/dioxus/src/components/card_counter.rs`
- Create: `apps/dioxus/src/components/player_picker.rs`

- [ ] **Step 1: Replace `apps/dioxus/src/components/mod.rs` with exactly this**

```rust
//! Reusable widgets.

pub mod card_counter;
pub mod conflict;
pub mod inputs;
pub mod player_picker;
```

- [ ] **Step 2: Create `apps/dioxus/src/components/inputs.rs` with exactly this**

```rust
//! Small input widgets.

use dioxus::prelude::*;

/// − value + with bounds. Steppers are easier than typing at a card table.
#[component]
pub fn Stepper(
    value: u32,
    #[props(default = 0)] min: u32,
    #[props(default = u32::MAX)] max: u32,
    label: String,
    on_change: EventHandler<u32>,
) -> Element {
    rsx! {
        span { class: "stepper", role: "group", "aria-label": "{label}",
            button {
                "aria-label": "Fewer {label}",
                disabled: value <= min,
                onclick: move |_| on_change.call(value.saturating_sub(1).max(min)),
                "−"
            }
            span { class: "value num", "{value}" }
            button {
                "aria-label": "More {label}",
                disabled: value >= max,
                onclick: move |_| on_change.call(value.saturating_add(1).min(max)),
                "+"
            }
        }
    }
}

/// A whole number ≥ 0. Blank or junk reads as 0.
pub fn parse_points(text: &str) -> u32 {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits
        .parse()
        .unwrap_or(if digits.is_empty() { 0 } else { u32::MAX })
}

#[component]
pub fn PointsInput(value: u32, label: String, on_change: EventHandler<u32>) -> Element {
    rsx! {
        input {
            r#type: "number",
            min: "0",
            step: "5",
            inputmode: "numeric",
            "aria-label": "{label}",
            value: "{value}",
            oninput: move |e| on_change.call(parse_points(&e.value())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_points_forgivingly() {
        assert_eq!(parse_points(""), 0);
        assert_eq!(parse_points("85"), 85);
        assert_eq!(parse_points("-85"), 85);
        assert_eq!(parse_points("1,240"), 1240);
        assert_eq!(parse_points("99999999999"), u32::MAX);
    }

    #[test]
    fn stepper_disables_at_its_bounds() {
        fn root() -> Element {
            rsx! { Stepper { value: 0, max: 1, label: "jokers", on_change: |_| {} } }
        }
        let html = crate::testing::render(root);
        assert!(
            html.contains(r#"aria-label="Fewer jokers" disabled"#),
            "{html}"
        );
        assert!(
            !html.contains(r#"aria-label="More jokers" disabled"#),
            "{html}"
        );
    }
}
```

- [ ] **Step 3: Create `apps/dioxus/src/components/card_counter.rs` with exactly this**

```rust
//! A points field with the card-counter helper (spec §4.5). "Use" writes
//! the counted total into the field and clears the counts.

use dioxus::prelude::*;
use hkf_core::cards::{CardCounts, CardValues};

use crate::components::inputs::{PointsInput, Stepper};
use crate::model::counter::{CardCategory, total};

/// `piles` are the column names: one ("Table") for table points, one per
/// pile (Hand / Knee / Foot) for held cards.
#[component]
pub fn CountedPoints(
    label: String,
    value: u32,
    values: CardValues,
    piles: Vec<String>,
    on_change: EventHandler<u32>,
) -> Element {
    let mut open = use_signal(|| false);
    let mut counts = use_signal(|| vec![CardCounts::default(); piles.len()]);
    let counted = total(&values, &counts.read());
    let columns = format!("grid-template-columns: auto repeat({}, auto)", piles.len());

    rsx! {
        div { class: "stack",
            div { class: "stepper-row",
                span { "{label}" }
                div { class: "row",
                    PointsInput { value, label: label.clone(), on_change }
                    button {
                        class: if open() { "ghost selected" } else { "ghost" },
                        title: "Count cards",
                        "aria-expanded": "{open}",
                        onclick: move |_| open.toggle(),
                        "Count"
                    }
                }
            }
            if open() {
                div { class: "counter-panel",
                    div { class: "counter-grid", style: "{columns}",
                        span {}
                        for pile in piles.iter() {
                            strong { class: "muted", "{pile}" }
                        }
                        for category in CardCategory::ALL {
                            span { "{category.label()} ", span { class: "faint", "({category.value(&values)})" } }
                            for (pile_index, pile) in piles.iter().enumerate() {
                                Stepper {
                                    value: category.get(&counts.read()[pile_index]),
                                    label: format!("{} in {pile}", category.label()),
                                    on_change: move |n| category.set(&mut counts.write()[pile_index], n),
                                }
                            }
                        }
                    }
                    div { class: "stepper-row",
                        span { class: "muted", "Counted " strong { class: "num", "{counted}" } }
                        // Counting never overwrites the field by itself: the
                        // number already there may have been typed on purpose.
                        button {
                            class: "primary",
                            onclick: move |_| {
                                on_change.call(counted);
                                open.set(false);
                                let piles = counts.peek().len();
                                counts.set(vec![CardCounts::default(); piles]);
                            },
                            "Use {counted}"
                        }
                    }
                }
            }
        }
    }
}
```

- [ ] **Step 4: Create `apps/dioxus/src/components/player_picker.rs` with exactly this**

```rust
//! A seat: type-ahead over the roster, or add a new player on the spot.

use std::collections::HashSet;

use dioxus::prelude::*;
use hkf_core::ids::PlayerId;

use crate::state::use_app;

#[component]
pub fn PlayerPicker(
    label: String,
    selected: Option<PlayerId>,
    /// Players already seated elsewhere (hidden from suggestions).
    taken: Vec<PlayerId>,
    on_select: EventHandler<Option<PlayerId>>,
) -> Element {
    let mut app = use_app();
    let mut query = use_signal(String::new);

    if let Some(id) = selected {
        let name = app
            .roster
            .read()
            .roster
            .get(id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        return rsx! {
            div { class: "row",
                span { class: "tag", "{name}" }
                button { class: "ghost", "aria-label": "Clear {label}", onclick: move |_| on_select.call(None), "✕" }
            }
        };
    }

    let taken: HashSet<PlayerId> = taken.into_iter().collect();
    let text = query.read().trim().to_string();
    let roster = app.roster.read();
    let matches: Vec<(PlayerId, String)> = if text.is_empty() {
        roster
            .roster
            .active()
            .filter(|p| !taken.contains(&p.id))
            .take(6)
            .map(|p| (p.id, p.name.clone()))
            .collect()
    } else {
        roster
            .roster
            .search(&text)
            .into_iter()
            .filter(|p| !taken.contains(&p.id))
            .take(6)
            .map(|p| (p.id, p.name.clone()))
            .collect()
    };
    // An exact name match that is free to seat.
    let exact = roster
        .roster
        .find_active_by_name(&text)
        .map(|p| p.id)
        .filter(|id| !taken.contains(id));
    let exact_exists = roster.roster.find_active_by_name(&text).is_some();
    drop(roster);

    let mut add = move |name: String| {
        let store = app.store();
        let result = app.roster.write().find_or_add(&store, &name);
        match result {
            Ok(id) => {
                query.set(String::new());
                on_select.call(Some(id));
            }
            Err(message) => app.error(message),
        }
    };

    let first_match = exact
        .or(matches.first().map(|(id, _)| *id))
        .filter(|_| !text.is_empty());
    let text_for_enter = text.clone();

    rsx! {
        div { class: "stack",
            input {
                placeholder: "{label}: type a name",
                "aria-label": "{label}",
                value: "{query}",
                oninput: move |e| query.set(e.value()),
                // Enter takes the first suggestion; it only creates a player
                // when nothing matches (a typo shouldn't add "Jas" for good).
                onkeydown: move |e| {
                    if e.key() != Key::Enter || text_for_enter.is_empty() {
                        return;
                    }
                    match first_match {
                        Some(id) => {
                            query.set(String::new());
                            on_select.call(Some(id));
                        }
                        None => add(text_for_enter.clone()),
                    }
                },
            }
            div { class: "chips",
                for (id, name) in matches {
                    button { key: "{id}", class: "chip", onclick: move |_| { query.set(String::new()); on_select.call(Some(id)); }, "{name}" }
                }
                if !text.is_empty() && !exact_exists {
                    button { class: "chip selected", onclick: move |_| add(text.clone()), "＋ Add “{text}”" }
                }
            }
        }
    }
}
```

- [ ] **Step 5: Run the tests**

Run: `cargo test -p hkf-dioxus components::`
Expected: all pass, 2 in total across the test binaries it runs.

- [ ] **Step 6: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 7: Commit**

```bash
git add apps/dioxus/src/components/mod.rs apps/dioxus/src/components/inputs.rs apps/dioxus/src/components/card_counter.rs apps/dioxus/src/components/player_picker.rs
git commit -m "feat(dioxus): stepper, points, card-counter and player-picker widgets"
```

### Task 9: Screens: Home and New Game

Home resumes the latest unfinished game. New Game: rules → layout → seats → Start.

**Files:**
- Modify: `apps/dioxus/src/screens/home.rs`
- Modify: `apps/dioxus/src/screens/new_game.rs`

- [ ] **Step 1: Replace `apps/dioxus/src/screens/home.rs` with exactly this**

```rust
//! Home: Resume card and New Game (spec §8.1).

use dioxus::prelude::*;
use hkf_core::game::Game;

use crate::app::Route;
use crate::model::format;
use crate::model::session::{latest_in_progress, round_progress, team_label};
use crate::state::use_app;

#[component]
pub fn Home() -> Element {
    let mut app = use_app();
    let games = use_hook(move || match app.store().list_games() {
        Ok(listing) => {
            for file in &listing.quarantined {
                app.error(format!(
                    "A saved game was unreadable and was set aside as {file}."
                ));
            }
            if !listing.newer.is_empty() {
                app.error(format!(
                    "{} saved game(s) are from a newer version of the app and are hidden.",
                    listing.newer.len()
                ));
            }
            listing
                .items
                .into_iter()
                .map(|loaded| loaded.value)
                .collect::<Vec<Game>>()
        }
        Err(e) => {
            app.error(format!("Couldn't list saved games: {e}"));
            Vec::new()
        }
    });
    let resume = latest_in_progress(&games).cloned();

    rsx! {
        main { class: "page",
            section { class: "home-hero",
                pre { class: "ascii", "aria-hidden": "true",
    "┌─────┐┌─────┐┌─────┐\n│A    ││K    ││Q    │\n│  ♠  ││  ♥  ││  ♣  │\n│    A││    K││    Q│\n└─────┘└─────┘└─────┘"
                }
                h1 { "Hand, Knee & Foot" }
                p { class: "muted", "Score Hand & Foot and Hand, Knee & Foot without the scratch pad." }
            }
            div { class: "columns",
                if let Some(game) = resume {
                    ResumeCard { game }
                }
                div { class: "card",
                    h2 { "New game" }
                    p { class: "muted", "Pick the rules, seat the players, and deal." }
                    div { class: "row",
                        Link { class: "button primary big", to: Route::NewGame {}, "New game" }
                    }
                }
            }
        }
    }
}

#[component]
fn ResumeCard(game: Game) -> Element {
    let app = use_app();
    let progress = round_progress(&game);
    let roster = app.roster.read().roster.clone();
    let rows: Vec<(String, String)> = game
        .standings()
        .iter()
        .filter_map(|s| {
            let team = game.teams.iter().find(|t| t.id == s.team)?;
            Some((team_label(team, &roster), format::points(s.total)))
        })
        .collect();

    rsx! {
        div { class: "card hero",
            div { class: "card-title",
                h2 { "Resume" }
                span { class: "tag", "{progress}" }
            }
            p { class: "muted", "{game.rules.name}" }
            div { class: "stack",
                for (name, total) in rows {
                    div { class: "stepper-row",
                        span { "{name}" }
                        strong { class: "num", "{total}" }
                    }
                }
            }
            div { class: "row",
                Link { class: "button primary big", to: Route::Scoreboard { id: game.id }, "Resume" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use hkf_core::presets::hand_and_foot;

    use crate::testing::{render_route, render_route_full, saved_game, temp_store};

    #[test]
    fn home_without_games_offers_a_new_game() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/");
        assert!(html.contains("New game"), "{html}");
        assert!(!html.contains("Resume"), "{html}");
        // The theme and fonts are in the document.
        let full = render_route_full(&store, "/");
        assert!(full.contains("--accent: #d4af37"));
        assert!(full.contains("data:font/woff2;base64,"));
    }

    #[test]
    fn home_resumes_the_game_in_progress() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let html = render_route(&store, "/");
        assert!(html.contains("Resume"), "{html}");
        assert!(html.contains(&format!("/game/{}", game.id)), "{html}");
        assert!(html.contains("Round 1 of 4"), "{html}");
    }
}
```

- [ ] **Step 2: Replace `apps/dioxus/src/screens/new_game.rs` with exactly this**

```rust
//! New Game: rule set → team layout → seats → Start (spec §8.2).

use chrono::Utc;
use dioxus::prelude::*;
use hkf_core::game::Game;
use hkf_core::rules::RuleSet;

use crate::components::inputs::Stepper;
use crate::components::player_picker::PlayerPicker;
use crate::model::session::GameSession;
use crate::model::setup::{LAYOUTS, MAX_PER_TEAM, MAX_TEAMS, NewGameDraft};
use crate::routes::Route;
use crate::state::use_app;

#[component]
pub fn NewGame() -> Element {
    let mut app = use_app();
    let nav = use_navigator();
    let presets: Vec<RuleSet> = use_hook(move || match app.store().list_presets() {
        Ok(listing) => {
            for file in &listing.quarantined {
                app.error(format!(
                    "A rule set was unreadable and was set aside as {file}."
                ));
            }
            listing.items
        }
        Err(e) => {
            app.error(format!("Couldn't list rule sets: {e}"));
            hkf_core::presets::builtin_presets()
        }
    });
    let mut draft = use_signal(|| {
        let mut draft = NewGameDraft::new(2, 2);
        draft.preset = presets.first().map(|p| p.id.clone());
        draft
    });
    // Set on the first click so a double click can't create two games.
    let mut starting = use_signal(|| false);

    let start = {
        let presets = presets.clone();
        move |_| {
            if starting() {
                return;
            }
            starting.set(true);
            let current = draft.read().clone();
            let store = app.store();
            let roster = app.roster.read().roster.clone();
            let Some(rules) = presets
                .iter()
                .find(|p| Some(&p.id) == current.preset.as_ref())
                .cloned()
            else {
                starting.set(false);
                return;
            };
            let result = current
                .build_teams(&roster)
                .map_err(str::to_string)
                .and_then(|teams| Game::new(rules, teams, Utc::now()).map_err(|e| e.to_string()))
                .and_then(|game| GameSession::create(&store, game).map_err(|e| e.to_string()));
            match result {
                Ok(session) => {
                    nav.push(Route::Scoreboard {
                        id: session.game.id,
                    });
                }
                Err(message) => {
                    starting.set(false);
                    app.error(message);
                }
            }
        }
    };

    let current = draft.read().clone();
    let layout = current.layout();
    let individuals = current.individuals();
    let problems = current.problems();
    let ready = problems.is_empty() && !starting();
    let seated: Vec<_> = current.seated().into_iter().collect();
    let roster = app.roster.read().roster.clone();
    let team_count = current.teams.len();

    rsx! {
        main { class: "page",
            div { class: "page-header",
                h1 { "New game" }
                Link { class: "button ghost", to: Route::Home {}, "Cancel" }
            }

            section { class: "card",
                h3 { "1. Rules" }
                div { class: "row",
                    for preset in presets.iter().cloned() {
                        button {
                            key: "{preset.id}",
                            class: if current.preset.as_ref() == Some(&preset.id) { "selected" } else { "" },
                            onclick: move |_| draft.write().preset = Some(preset.id.clone()),
                            "{preset.name}"
                        }
                    }
                }
            }

            section { class: "card",
                h3 { "2. Teams" }
                div { class: "row",
                    for (label, teams, per_team) in LAYOUTS {
                        button {
                            class: if layout == Some((teams, per_team)) { "selected" } else { "" },
                            onclick: move |_| draft.write().set_layout(teams, per_team),
                            "{label}"
                        }
                    }
                }
                div { class: "row",
                    button {
                        disabled: team_count >= MAX_TEAMS,
                        onclick: move |_| draft.write().add_team(),
                        if individuals { "＋ Add a player" } else { "＋ Add a team" }
                    }
                    span { class: "faint", "Change a team's size below for uneven teams." }
                }
            }

            section { class: "card",
                h3 { "3. Players" }
                p { class: "muted", "Type to find someone, or add a new player right here." }
                div { class: "columns",
                    for (team_index , team) in current.teams.iter().enumerate() {
                        div { key: "{team_index}", class: "stack",
                            div { class: "stepper-row",
                                input {
                                    "aria-label": "Team {team_index + 1} name",
                                    placeholder: "{current.team_name(team_index, &roster)}",
                                    value: "{team.name}",
                                    oninput: move |e| draft.write().teams[team_index].name = e.value(),
                                }
                                if team_count > 2 {
                                    button {
                                        class: "ghost",
                                        "aria-label": "Remove team {team_index + 1}",
                                        onclick: move |_| draft.write().remove_team(team_index),
                                        "✕"
                                    }
                                }
                            }
                            div { class: "stepper-row",
                                span { class: "muted", "Players" }
                                Stepper {
                                    value: team.seats.len() as u32,
                                    min: 1,
                                    max: MAX_PER_TEAM as u32,
                                    label: "players on team {team_index + 1}",
                                    on_change: move |n: u32| draft.write().set_seats(team_index, n as usize),
                                }
                            }
                            for (seat_index , seat) in team.seats.iter().enumerate() {
                                PlayerPicker {
                                    key: "{team_index}-{seat_index}",
                                    label: if individuals { format!("Player {}", team_index + 1) } else { format!("Team {} player {}", team_index + 1, seat_index + 1) },
                                    selected: *seat,
                                    taken: seated.clone(),
                                    on_select: move |player| draft.write().seat(team_index, seat_index, player),
                                }
                            }
                        }
                    }
                }
            }

            div { class: "row",
                button {
                    class: "primary big",
                    disabled: !ready,
                    onclick: start,
                    if starting() { "Starting…" } else { "Start game" }
                }
                for problem in problems {
                    span { class: "muted", "{problem}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{render_route, temp_store};

    #[test]
    fn new_game_lists_both_presets_and_seats() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/new");
        assert!(html.contains(">Hand & Foot<"), "{html}");
        assert!(html.contains("Knee"), "{html}");
        assert!(html.contains("Team 2 player 2"), "{html}");
        assert!(html.contains("2 teams of 3"), "{html}");
        assert!(html.contains("Add a team"), "{html}");
        assert!(html.contains("Fill every seat."), "{html}");
    }
}
```

- [ ] **Step 3: Run the tests**

Run: `cargo test -p hkf-dioxus screens::`
Expected: all pass, 3 in total across the test binaries it runs.

- [ ] **Step 4: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 5: Commit**

```bash
git add apps/dioxus/src/screens/home.rs apps/dioxus/src/screens/new_game.rs
git commit -m "feat(dioxus): home and new-game screens"
```

### Task 10: Screen: Scoreboard

Standings (leader glow), round X of Y, meld minimum, the next round, the round grid (click to edit), Finish with a confirm step.

**Files:**
- Modify: `apps/dioxus/src/screens/scoreboard.rs`

- [ ] **Step 1: Replace `apps/dioxus/src/screens/scoreboard.rs` with exactly this**

```rust
//! Scoreboard: standings, round grid, next round, finish (spec §8.3).

use chrono::Utc;
use dioxus::prelude::*;
use hkf_core::game::{Game, GamePhase};
use hkf_core::ids::GameId;

use crate::app::Route;
use crate::model::format;
use crate::model::session::{player_names, round_progress, team_label};
use crate::screens::{ConflictResolver, LoadFailed, use_game};
use crate::state::use_app;

#[component]
pub fn Scoreboard(id: GameId) -> Element {
    let app = use_app();
    let handle = use_game(id);
    let mut confirm_finish = use_signal(|| false);
    let nav = use_navigator();

    let game = match &*handle.session.read() {
        Ok(session) => session.game.clone(),
        Err(message) => return rsx! { LoadFailed { message: message.clone() } },
    };
    let phase = game.phase();
    let finish = move |_| {
        confirm_finish.set(false);
        if handle.apply(app, |g| g.finish(Utc::now())) {
            // Finishing early still ends on the winner screen (spec §8.5).
            let last = handle
                .session
                .peek()
                .as_ref()
                .map_or(0, |s| s.game.rounds.len().saturating_sub(1));
            nav.push(Route::RoundSummary { id, index: last });
        }
    };

    rsx! {
        main { class: "page",
            div { class: "page-header",
                div { class: "stack",
                    h1 { "{game.rules.name}" }
                    MetaStrip { game: game.clone() }
                }
                div { class: "row",
                    match phase {
                        GamePhase::NeedsRound { index } => rsx! {
                            Link { class: "button primary big", to: Route::ScoreRound { id, index }, "Score round {index + 1}" }
                        },
                        GamePhase::OptionalRound { index } => rsx! {
                            Link { class: "button primary big", to: Route::ScoreRound { id, index }, "Play round {index + 1} (optional)" }
                        },
                        GamePhase::Finished => rsx! { span { class: "tag success", "Finished" } },
                    }
                    if phase != GamePhase::Finished && !game.rounds.is_empty() {
                        if confirm_finish() {
                            span { class: "muted", "Finish now?" }
                            button { class: "danger", onclick: finish, "Yes, finish" }
                            button { onclick: move |_| confirm_finish.set(false), "Keep playing" }
                        } else {
                            button { onclick: move |_| confirm_finish.set(true), "Finish game" }
                        }
                    }
                }
            }
            Standings { game: game.clone() }
            if !game.rounds.is_empty() {
                RoundGrid { game: game.clone() }
            }
            ConflictResolver { handle, on_resolved: |_| {} }
        }
    }
}

#[component]
fn MetaStrip(game: Game) -> Element {
    let progress = round_progress(&game);
    rsx! {
        div { class: "meta-strip",
            strong { "{progress}" }
            if let Some(rule) = game.current_round_rule() {
                span { "Meld minimum " strong { "{format::points(rule.meld_minimum.into())}" } }
            }
        }
    }
}

/// Ranked teams, leader glowing. Shared with the round summary, which
/// animates them in (`animate`).
#[component]
pub fn Standings(game: Game, #[props(default)] animate: bool) -> Element {
    let app = use_app();
    let roster = app.roster.read().roster.clone();
    let finished = game.is_finished();
    let has_scores = !game.rounds.is_empty();
    rsx! {
        div { class: "standings",
            for standing in game.standings() {
                if let Some(team) = game.teams.iter().find(|t| t.id == standing.team) {
                    div {
                        key: "{team.id}",
                        class: format!(
                            "standing{}{}",
                            if has_scores && standing.rank == 1 { " leader" } else { "" },
                            if animate { " reveal" } else { "" },
                        ),
                        span { class: "rank", if finished && standing.rank == 1 { "🏆" } else { "{standing.rank}" } }
                        div {
                            div { class: "team-name", "{team_label(team, &roster)}" }
                            if player_names(&roster, &team.players) != team_label(team, &roster) {
                                div { class: "players", "{player_names(&roster, &team.players)}" }
                            }
                        }
                        span { class: "total num", "{format::points(standing.total)}" }
                    }
                }
            }
        }
    }
}

#[component]
fn RoundGrid(game: Game) -> Element {
    let nav = use_navigator();
    let app = use_app();
    let roster = app.roster.read().roster.clone();
    let id = game.id;
    rsx! {
        section { class: "card",
            div { class: "card-title",
                h3 { "Rounds" }
                span { class: "faint", "Click a round to fix it." }
            }
            table { class: "rounds",
                thead {
                    tr {
                        th { "Round" }
                        for team in game.teams.iter() {
                            th { key: "{team.id}", "{team_label(team, &roster)}" }
                        }
                    }
                }
                tbody {
                    for index in 0..game.rounds.len() {
                        tr {
                            key: "{index}",
                            title: "Edit round {index + 1}",
                            onclick: move |_| { nav.push(Route::ScoreRound { id, index }); },
                            td { "{index + 1}" }
                            for team in game.teams.iter() {
                                {
                                    let total = game.round_score(index, team.id).map_or(0, |s| s.total);
                                    rsx! {
                                        td { key: "{team.id}", class: if total < 0 { "neg" } else { "" }, "{format::signed(total)}" }
                                    }
                                }
                            }
                        }
                    }
                }
                tfoot {
                    tr {
                        td { "Total" }
                        for (team, total) in game.totals() {
                            td { key: "{team}", "{format::points(total)}" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use hkf_core::book::BookEntry;
    use hkf_core::cards::Rank;
    use hkf_core::ids::GameId;
    use hkf_core::presets::hand_and_foot;
    use hkf_core::scoring::RoundEntry;

    use crate::testing::{play_round, render_route, saved_game, temp_store};

    #[test]
    fn scoreboard_shows_standings_and_the_next_round() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        play_round(&store, game.id, |i| RoundEntry {
            books: vec![BookEntry::clean(Rank::King)],
            held_points: if i == 0 { 0 } else { 40 },
            ..RoundEntry::empty(teams[i])
        });
        let html = render_route(&store, &format!("/game/{}", game.id));
        assert!(html.contains("Score round 2"), "{html}");
        assert!(html.contains("Meld minimum"), "{html}");
        assert!(html.contains("standing leader"), "{html}");
        assert!(html.contains("570") && html.contains("530"), "{html}"); // 500 + 70, minus 40 held
        assert!(html.contains("Finish game"), "{html}");
    }

    #[test]
    fn a_missing_game_fails_gently() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, &format!("/game/{}", GameId::new()));
        assert!(html.contains("Couldn't open this game"), "{html}");
    }
}
```

- [ ] **Step 2: Run the tests**

Run: `cargo test -p hkf-dioxus screens::scoreboard`
Expected: all pass, 2 in total across the test binaries it runs.

- [ ] **Step 3: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 4: Commit**

```bash
git add apps/dioxus/src/screens/scoreboard.rs
git commit -m "feat(dioxus): scoreboard screen"
```

### Task 11: Screen: Score Round

One column per team: book builder (rank chips, Wild when the rules have wild books, 2s/jokers steppers, derived type and value), red 3s, counted points, toggles, live subtotal, inline messages. Save is disabled until the core says the round is valid.

**Files:**
- Modify: `apps/dioxus/src/screens/score_round.rs`

- [ ] **Step 1: Replace `apps/dioxus/src/screens/score_round.rs` with exactly this**

```rust
//! Score Round: one column per team (spec §8.4). The core scores and
//! validates every keystroke; Save stays disabled until the round is valid.

use std::cmp::Ordering;

use chrono::Utc;
use dioxus::prelude::*;
use hkf_core::book::{BookEntry, BookFace};
use hkf_core::cards::Rank;
use hkf_core::error::{GameError, ValidationIssue};
use hkf_core::ids::GameId;
use hkf_core::rules::{BookKind, RuleSet};
use hkf_core::scoring::{BookLine, RoundEntry, RoundScore};

use crate::app::Route;
use crate::components::card_counter::CountedPoints;
use crate::components::inputs::Stepper;
use crate::model::counter::pile_label;
use crate::model::format;
use crate::model::round_draft::{RoundDraft, book_issue, issues_for};
use crate::model::session::team_label;
use crate::screens::{ConflictResolver, LoadFailed, use_game};
use crate::state::use_app;

#[component]
pub fn ScoreRound(id: GameId, index: usize) -> Element {
    let app = use_app();
    let nav = use_navigator();
    let handle = use_game(id);
    // Hooks first, before any early return (hook order must not change).
    let draft = use_signal(move || match &*handle.session.peek() {
        Ok(session) => {
            let teams = session.game.team_ids();
            match session.game.rounds.get(index) {
                Some(round) => RoundDraft::from_entries(&teams, &round.entries),
                None => RoundDraft::new(&teams),
            }
        }
        Err(_) => RoundDraft::new(&[]),
    });
    // What the form started as (to warn before Cancel throws changes away),
    // and whether we opened it to record a new round (vs. edit an old one).
    let initial = use_hook(move || draft.peek().clone());
    let opened_new = use_hook(move || match &*handle.session.peek() {
        Ok(session) => index >= session.game.rounds.len(),
        Err(_) => false,
    });
    let mut confirm_cancel = use_signal(|| false);

    let game = match &*handle.session.read() {
        Ok(session) => session.game.clone(),
        Err(message) => return rsx! { LoadFailed { message: message.clone() } },
    };
    let editing = index < game.rounds.len();
    let teams = game.team_ids();

    if !editing && (index > game.rounds.len() || game.is_finished()) {
        return rsx! {
            main { class: "page",
                div { class: "card",
                    h2 { "Round {index + 1} can't be scored" }
                    p { class: "muted", "It isn't the next round of this game." }
                    Link { class: "button primary", to: Route::Scoreboard { id }, "Back to the scoreboard" }
                }
            }
        };
    }

    let rules = game.rules.clone();
    let round_rule = rules.rounds.get(index).copied();
    let scores = draft.read().scores(&rules);
    let issues = draft.read().issues(&rules, &teams);
    let general: Vec<ValidationIssue> = issues
        .iter()
        .filter(|i| i.team.is_none())
        .cloned()
        .collect();
    let can_save = issues.is_empty();
    let dirty = *draft.read() != initial;
    let roster = app.roster.read().roster.clone();

    let after_save = move || {
        if opened_new {
            nav.push(Route::RoundSummary { id, index });
        } else {
            nav.push(Route::Scoreboard { id });
        }
    };
    let save = move |_| {
        let entries = draft.read().entries.clone();
        // Decide record vs. edit from the game as it is now, not as it was
        // when the screen rendered: a second click (or a reload after a
        // conflict) then edits round `index` instead of adding another round.
        let saved = handle.apply(app, move |g| match index.cmp(&g.rounds.len()) {
            Ordering::Less => g.edit_round(index, entries, Utc::now()),
            Ordering::Equal => g.record_round(entries, Utc::now()),
            Ordering::Greater => Err(GameError::RoundNotFound(index)),
        });
        if saved {
            after_save();
        }
    };
    // "Reload theirs" keeps what was typed here, unless the round we were
    // recording now exists (someone else recorded it): then saving would
    // overwrite their round, so go back to the scoreboard instead.
    let mut toasts = app;
    let mut reloaded = move || {
        let taken = match &*handle.session.peek() {
            Ok(session) => opened_new && index < session.game.rounds.len(),
            Err(_) => true,
        };
        if taken {
            toasts.error(format!(
                "Round {} was recorded somewhere else, so your entries weren't saved.",
                index + 1
            ));
            nav.push(Route::Scoreboard { id });
        } else if opened_new {
            toasts.info("Your entries are still here. Save again to keep them.");
        } else {
            toasts.error(format!(
                "Round {} may have been changed elsewhere too. Your entries are still here; \
                 saving replaces their version.",
                index + 1
            ));
        }
    };

    rsx! {
        main { class: "page",
            div { class: "page-header sticky",
                div { class: "stack",
                    h1 { if editing { "Edit round {index + 1}" } else { "Score round {index + 1}" } }
                    div { class: "meta-strip",
                        span { "{rules.name}" }
                        if let Some(rule) = round_rule {
                            span { "Meld minimum " strong { "{format::points(rule.meld_minimum.into())}" } }
                            if rule.optional { span { class: "tag", "Optional round" } }
                        }
                    }
                }
                div { class: "row spread",
                    if confirm_cancel() {
                        span { class: "muted", "Discard this round's entries?" }
                        button { class: "danger", onclick: move |_| { nav.push(Route::Scoreboard { id }); }, "Discard" }
                        button { onclick: move |_| confirm_cancel.set(false), "Keep editing" }
                    } else {
                        button {
                            class: "ghost",
                            onclick: move |_| {
                                if dirty {
                                    confirm_cancel.set(true);
                                } else {
                                    nav.push(Route::Scoreboard { id });
                                }
                            },
                            "Cancel"
                        }
                    }
                    button { class: "primary big", disabled: !can_save, onclick: save, "Save round" }
                }
            }
            if !rules.notes.is_empty() {
                p { class: "muted", "{rules.notes}" }
            }
            div { class: "columns",
                for ((team, entry), score) in game.teams.iter().zip(draft.read().entries.iter().cloned()).zip(scores) {
                    TeamColumn {
                        key: "{team.id}",
                        name: team_label(team, &roster),
                        entry,
                        score,
                        issues: issues_for(&issues, team.id),
                        rules: rules.clone(),
                        draft,
                    }
                }
            }
            if !general.is_empty() {
                ul { class: "issues",
                    for issue in general {
                        li { "{issue.message}" }
                    }
                }
            }
            ConflictResolver {
                handle,
                on_resolved: move |mine: bool| if mine { after_save() } else { reloaded() },
            }
        }
    }
}

#[component]
fn TeamColumn(
    name: String,
    entry: RoundEntry,
    score: RoundScore,
    issues: Vec<ValidationIssue>,
    rules: RuleSet,
    draft: Signal<RoundDraft>,
) -> Element {
    let team = entry.team;
    let mut draft = draft;
    let has_wild_books = rules.book_type_of_kind(BookKind::Wild).is_some();
    let book_size = u32::from(rules.book_size);
    let piles: Vec<String> = rules
        .piles
        .iter()
        .map(|p| pile_label(*p).to_string())
        .collect();
    let field_issues: Vec<String> = issues
        .iter()
        .filter(|i| !matches!(i.field, hkf_core::error::Field::Book { .. }))
        .map(|i| i.message.clone())
        .collect();
    let mut edit = move |change: Box<dyn FnOnce(&mut RoundEntry)>| draft.write().edit(team, change);

    rsx! {
        section { class: "card team-column",
            h3 {
                span { "{name}" }
                span { class: "subtotal", "{format::signed(score.total)}" }
            }

            div { class: "stack",
                strong { "Books" }
                div { class: "chips",
                    for rank in Rank::ALL {
                        button {
                            class: "chip",
                            title: "Add a book of {rank.label()}",
                            onclick: {
                                let rules = rules.clone();
                                move |_| draft.write().add_book(&rules, team, BookFace::Rank(rank))
                            },
                            "{rank.label()}"
                        }
                    }
                    if has_wild_books {
                        button {
                            class: "chip wild",
                            title: "Add a book of wild cards",
                            onclick: {
                                let rules = rules.clone();
                                move |_| draft.write().add_book(&rules, team, BookFace::Wild)
                            },
                            "Wild"
                        }
                    }
                }
                div { class: "books",
                    for (book_index, (book, line)) in entry.books.iter().cloned().zip(score.books.iter().cloned()).enumerate() {
                        BookRow {
                            key: "{book_index}",
                            kind: line.value().and_then(|v| rules.book_type(&v.book_type)).map(|t| t.kind),
                            book,
                            line,
                            problem: book_issue(&issues, book_index).map(str::to_string),
                            book_size,
                            on_change: move |next: BookEntry| edit(Box::new(move |e| e.books[book_index] = next)),
                            on_remove: move |_| draft.write().remove_book(team, book_index),
                        }
                    }
                }
                if !entry.books.is_empty() {
                    div { class: "stepper-row",
                        span { class: "muted", "Books" }
                        strong { class: "num", "{format::points(score.books_total)}" }
                    }
                }
            }

            div { class: "stack",
                strong { "Red 3s" }
                div { class: "stepper-row",
                    span { "Laid down" }
                    Stepper {
                        value: u32::from(entry.red_threes_laid),
                        max: u32::from(u8::MAX),
                        label: "red 3s laid down",
                        on_change: move |n: u32| edit(Box::new(move |e| e.red_threes_laid = u8::try_from(n).unwrap_or(u8::MAX))),
                    }
                }
                div { class: "stepper-row",
                    span { "Caught in hand" }
                    Stepper {
                        value: u32::from(entry.red_threes_caught),
                        max: u32::from(u8::MAX),
                        label: "red 3s caught",
                        on_change: move |n: u32| edit(Box::new(move |e| e.red_threes_caught = u8::try_from(n).unwrap_or(u8::MAX))),
                    }
                }
            }

            div { class: "stack",
                CountedPoints {
                    label: "Other cards on the table",
                    value: entry.other_table_points,
                    values: rules.card_values,
                    piles: vec!["Table".to_string()],
                    on_change: move |n| edit(Box::new(move |e| e.other_table_points = n)),
                }
                CountedPoints {
                    label: "Cards left in hand",
                    value: entry.held_points,
                    values: rules.card_values,
                    piles,
                    on_change: move |n| edit(Box::new(move |e| e.held_points = n)),
                }
            }

            div { class: "stack",
                if rules.going_down_first_bonus != 0 {
                    label { class: "check",
                        input {
                            r#type: "checkbox",
                            checked: entry.went_down_first,
                            onchange: move |e| draft.write().set_went_down_first(team, e.checked()),
                        }
                        "Went down first ({format::signed(rules.going_down_first_bonus.into())})"
                    }
                }
                label { class: "check",
                    input {
                        r#type: "checkbox",
                        checked: entry.went_out,
                        onchange: move |e| draft.write().set_went_out(team, e.checked()),
                    }
                    "Went out ({format::signed(rules.going_out_bonus.into())})"
                }
            }

            if !field_issues.is_empty() {
                ul { class: "issues",
                    for message in field_issues {
                        li { "{message}" }
                    }
                }
            }
        }
    }
}

#[component]
fn BookRow(
    kind: Option<BookKind>,
    book: BookEntry,
    line: BookLine,
    problem: Option<String>,
    book_size: u32,
    on_change: EventHandler<BookEntry>,
    on_remove: EventHandler<()>,
) -> Element {
    let face = match book.face {
        BookFace::Rank(rank) => rank.label().to_string(),
        BookFace::Wild => "★".to_string(),
    };
    let (class, label, value) = match &line {
        BookLine::Valid(v) => {
            let class = match kind {
                Some(BookKind::Clean) => "book clean",
                Some(BookKind::Wild) => "book wild",
                Some(BookKind::Special) => "book special",
                _ => "book",
            };
            (class, v.label.clone(), format::points(v.total))
        }
        BookLine::Invalid { .. } => (
            "book invalid",
            "Not a valid book".to_string(),
            "—".to_string(),
        ),
    };
    let message = problem.or(match line {
        BookLine::Invalid { error } => Some(error),
        BookLine::Valid(_) => None,
    });

    rsx! {
        div { class: "{class}",
            div { class: "face", "{face}" }
            div { class: "stack",
                div { class: "kind", "{label}" }
                if book.face == BookFace::Wild {
                    // A wild book is all wild cards: pick the jokers and the
                    // rest are 2s, so the book always stays full.
                    div { class: "wilds",
                        span { "Jokers " Stepper {
                            value: u32::from(book.jokers),
                            max: book_size,
                            label: "jokers in this wild book",
                            on_change: move |n: u32| {
                                let jokers = u8::try_from(n.min(book_size)).unwrap_or(u8::MAX);
                                let twos = u8::try_from(book_size.saturating_sub(n)).unwrap_or(0);
                                on_change.call(BookEntry::wild(twos, jokers))
                            },
                        } }
                        span { class: "faint", "2s: {book.twos}" }
                    }
                } else {
                    div { class: "wilds",
                        span { "2s " Stepper {
                            value: u32::from(book.twos),
                            max: book_size,
                            label: "2s in this book",
                            on_change: {
                                let book = book.clone();
                                move |n: u32| on_change.call(BookEntry { twos: u8::try_from(n).unwrap_or(u8::MAX), ..book.clone() })
                            },
                        } }
                        span { "Jokers " Stepper {
                            value: u32::from(book.jokers),
                            max: book_size,
                            label: "jokers in this book",
                            on_change: {
                                let book = book.clone();
                                move |n: u32| on_change.call(BookEntry { jokers: u8::try_from(n).unwrap_or(u8::MAX), ..book.clone() })
                            },
                        } }
                    }
                }
                if let Some(message) = message {
                    span { class: "error", "{message}" }
                }
            }
            div { class: "stack",
                span { class: "value num", "{value}" }
                button { class: "ghost", "aria-label": "Remove this book", onclick: move |_| on_remove.call(()), "✕" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};

    use crate::testing::{render_route, saved_game, temp_store};

    #[test]
    fn score_round_has_a_column_per_team_and_save_starts_valid() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_knee_and_foot());
        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert!(html.contains("Score round 1"), "{html}");
        assert!(html.contains("Ann & Bo"), "{html}");
        assert!(html.contains(">Wild<"), "HKF offers wild books: {html}");
        assert!(html.contains("Went down first"), "{html}");
        // An empty round is valid, so Save starts enabled.
        assert!(html.contains("Save round"), "{html}");
        assert!(!html.contains(r#"class="primary big" disabled"#), "{html}");
    }

    #[test]
    fn score_round_for_a_round_that_isnt_next_says_so() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let html = render_route(&store, &format!("/game/{}/round/3", game.id));
        assert!(html.contains("can't be scored"), "{html}");
    }
}
```

- [ ] **Step 2: Run the tests**

Run: `cargo test -p hkf-dioxus screens::score_round`
Expected: all pass, 2 in total across the test binaries it runs.

- [ ] **Step 3: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 4: Commit**

```bash
git add apps/dioxus/src/screens/score_round.rs
git commit -m "feat(dioxus): score-round screen"
```

### Task 12: Screen: Round summary and winner; snapshots, README, smoke test

Round scores and standings animate in → next round, the optional-round prompt, or the winner (which also shows the last round's scores). Plus a snapshot writer for visual reviews, `examples/live_check.rs` (opens the real window under the real CSP and checks it: the only check that catches a blank window), the README and the manual smoke checklist (spec §12).

**Files:**
- Modify: `apps/dioxus/src/screens/round_summary.rs`
- Create: `apps/dioxus/src/snapshots.rs`
- Modify: `apps/dioxus/src/lib.rs`
- Create: `README.md`
- Create: `docs/smoke-test.md`
- Create: `apps/dioxus/examples/live_check.rs`

- [ ] **Step 1: Replace `apps/dioxus/src/screens/round_summary.rs` with exactly this**

```rust
//! Round summary: animated round scores and new standings → Continue, the
//! optional-round prompt, or the winner (spec §8.5).

use chrono::Utc;
use dioxus::prelude::*;
use hkf_core::game::{Game, GamePhase};
use hkf_core::ids::{GameId, TeamId};

use crate::app::Route;
use crate::model::format;
use crate::model::session::team_label;
use crate::screens::scoreboard::Standings;
use crate::screens::{ConflictResolver, LoadFailed, use_game};
use crate::state::use_app;

const TROPHY: &str = r#"   ___________
  '._==_==_=_.'
  .-\:      /-.
 | (|:.     |) |
  '-|:.     |-'
    \::.    /
     '::. .'
       ) (
     _.' '._
    `"""""""`"#;

#[component]
pub fn RoundSummary(id: GameId, index: usize) -> Element {
    let app = use_app();
    let handle = use_game(id);

    let game = match &*handle.session.read() {
        Ok(session) => session.game.clone(),
        Err(message) => return rsx! { LoadFailed { message: message.clone() } },
    };
    if index >= game.rounds.len() {
        return rsx! { LoadFailed { message: format!("Round {} hasn't been played yet.", index + 1) } };
    }
    let finish = move |_| {
        handle.apply(app, |g| g.finish(Utc::now()));
    };

    rsx! {
        main { class: "page",
            if game.is_finished() {
                Winner { game: game.clone() }
            }
            div { class: "page-header",
                h2 { "Round {index + 1}" }
            }
            RoundScores { game: game.clone(), index }
            h3 { "Standings" }
            Standings { game: game.clone(), animate: true }
            div { class: "row",
                match game.phase() {
                    GamePhase::NeedsRound { index: next } => rsx! {
                        Link { class: "button primary big", to: Route::ScoreRound { id, index: next }, "Score round {next + 1}" }
                        Link { class: "button", to: Route::Scoreboard { id }, "Scoreboard" }
                    },
                    GamePhase::OptionalRound { index: next } => rsx! {
                        p { class: "muted", "The required rounds are done. Play the optional round {next + 1}?" }
                        Link { class: "button primary big", to: Route::ScoreRound { id, index: next }, "Play round {next + 1}" }
                        button { class: "big", onclick: finish, "Finish the game" }
                    },
                    GamePhase::Finished => rsx! {
                        Link { class: "button primary big", to: Route::NewGame {}, "New game" }
                        Link { class: "button", to: Route::Scoreboard { id }, "Scoreboard" }
                        Link { class: "button", to: Route::Home {}, "Home" }
                    },
                }
            }
            ConflictResolver { handle, on_resolved: |_| {} }
        }
    }
}

#[component]
fn RoundScores(game: Game, index: usize) -> Element {
    let app = use_app();
    let roster = app.roster.read().roster.clone();
    let mut rows: Vec<(TeamId, String, i64)> = game
        .teams
        .iter()
        .map(|t| {
            let total = game.round_score(index, t.id).map_or(0, |s| s.total);
            (t.id, team_label(t, &roster), total)
        })
        .collect();
    rows.sort_by_key(|(_, _, total)| std::cmp::Reverse(*total));
    rsx! {
        div { class: "grid",
            for (team, name, total) in rows {
                div { key: "{team}", class: "card reveal",
                    span { class: "muted", "{name}" }
                    span {
                        class: if total < 0 { "round-total num neg" } else { "round-total num" },
                        "{format::signed(total)}"
                    }
                }
            }
        }
    }
}

#[component]
fn Winner(game: Game) -> Element {
    let app = use_app();
    let roster = app.roster.read().roster.clone();
    let winners: Vec<String> = game
        .winners()
        .iter()
        .filter_map(|id| {
            game.teams
                .iter()
                .find(|t| t.id == *id)
                .map(|t| team_label(t, &roster))
        })
        .collect();
    let headline = match winners.as_slice() {
        [one] => format!("Winner: {one}"),
        many => format!("It's a tie: {}", many.join(" and ")),
    };
    rsx! {
        section { class: "card hero winner reveal",
            pre { class: "ascii", "aria-hidden": "true", "{TROPHY}" }
            h1 { "{headline}" }
            p { class: "muted", "{game.rules.name} · {game.rounds.len()} rounds" }
        }
    }
}

#[cfg(test)]
mod tests {
    use hkf_core::book::BookEntry;
    use hkf_core::cards::Rank;
    use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};
    use hkf_core::scoring::RoundEntry;

    use crate::testing::{play_round, render_route, saved_game, temp_store};

    #[test]
    fn summary_after_the_last_round_crowns_the_winner() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        for _ in 0..4 {
            play_round(&store, game.id, |i| RoundEntry {
                books: if i == 0 {
                    vec![BookEntry::clean(Rank::Ace)]
                } else {
                    vec![]
                },
                ..RoundEntry::empty(teams[i])
            });
        }
        let html = render_route(&store, &format!("/game/{}/summary/3", game.id));
        assert!(html.contains("Winner: Ann & Bo"), "{html}");
        assert!(
            html.contains("Round 4"),
            "the last round's scores are shown too: {html}"
        );
        assert!(html.contains("New game"), "{html}");
    }

    #[test]
    fn summary_offers_the_optional_round() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_knee_and_foot());
        let teams = game.team_ids();
        for _ in 0..4 {
            play_round(&store, game.id, |i| RoundEntry::empty(teams[i]));
        }
        let html = render_route(&store, &format!("/game/{}/summary/3", game.id));
        assert!(html.contains("Play round 5"), "{html}");
        assert!(html.contains("Finish the game"), "{html}");
    }
}
```

- [ ] **Step 2: Create `apps/dioxus/src/snapshots.rs` with exactly this**

```rust
//! A visual-review tool, not a check: writes each screen, with a game in
//! progress, as a standalone HTML file to open in any browser. Run with
//! `HKF_SNAPSHOT_DIR=/some/dir cargo test -p hkf-dioxus write_snapshots -- --ignored`.

use hkf_core::book::BookEntry;
use hkf_core::cards::Rank;
use hkf_core::presets::hand_knee_and_foot;
use hkf_core::scoring::RoundEntry;

use crate::testing::{play_round, render_route_full, saved_game, temp_store};

#[test]
#[ignore]
fn write_snapshots() {
    let out =
        std::path::PathBuf::from(std::env::var("HKF_SNAPSHOT_DIR").expect("set HKF_SNAPSHOT_DIR"));
    std::fs::create_dir_all(&out).unwrap();
    let (_dir, store) = temp_store();

    let game = saved_game(&store, hand_knee_and_foot());
    let teams = game.team_ids();
    play_round(&store, game.id, |i| RoundEntry {
        books: if i == 0 {
            vec![
                BookEntry::clean(Rank::King),
                BookEntry::dirty(Rank::Eight, 2, 1),
                BookEntry::wild(5, 2),
                BookEntry::clean(Rank::Five),
                BookEntry::clean(Rank::Seven),
            ]
        } else {
            vec![
                BookEntry::clean(Rank::Ace),
                BookEntry::dirty(Rank::Nine, 1, 0),
            ]
        },
        red_threes_laid: 1,
        other_table_points: 85,
        held_points: if i == 0 { 0 } else { 120 },
        went_down_first: i == 1,
        went_out: i == 0,
        ..RoundEntry::empty(teams[i])
    });
    play_round(&store, game.id, |i| RoundEntry {
        books: vec![BookEntry::clean(Rank::Queen)],
        held_points: if i == 0 { 35 } else { 0 },
        ..RoundEntry::empty(teams[i])
    });

    let pages = [
        ("home", "/".to_string()),
        ("new-game", "/new".to_string()),
        ("scoreboard", format!("/game/{}", game.id)),
        ("score-round", format!("/game/{}/round/0", game.id)),
        ("summary", format!("/game/{}/summary/1", game.id)),
    ];
    for (name, path) in pages {
        let body = render_route_full(&store, &path);
        let html = format!(
            "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><style>*{{animation:none!important}}</style></head><body>{body}</body></html>"
        );
        std::fs::write(out.join(format!("{name}.html")), html).unwrap();
    }
}
```

- [ ] **Step 3: Replace `apps/dioxus/src/lib.rs` with exactly this**

```rust
//! The Dioxus desktop app for scoring Hand & Foot and Hand, Knee & Foot.
//! All scoring, validation and saving lives in `hkf-core`; this crate only
//! holds UI state and renders what the core returns.

pub mod app;
pub mod components;
pub mod model;
pub mod routes;
pub mod screens;
#[cfg(test)]
mod snapshots;
pub mod state;
#[cfg(test)]
pub(crate) mod testing;
pub mod theme;
```

- [ ] **Step 4: Create `README.md` with exactly this**

````markdown
# Hand, Knee & Foot

A desktop scorer for the card games **Hand & Foot** and **Hand, Knee & Foot**,
for macOS, Linux and Windows.

- `crates/hkf-core`: all rules, scoring, validation and saving (no UI).
- `apps/dioxus`: the Dioxus desktop app.
- `shared/theme`: the Midnight felt stylesheet and bundled fonts, shared by the apps.

## Run it

```sh
cargo run -p hkf-dioxus
```

On Linux, install the webview libraries first (Ubuntu / Pop!_OS):

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev
```

Options:

- `--reset-theme` goes back to Midnight felt if a custom theme made the app unreadable:
  `cargo run -p hkf-dioxus -- --reset-theme`
- `HKF_DATA_DIR=<folder>` keeps games in that folder instead of the normal data folder,
  for trying things out: `HKF_DATA_DIR=/tmp/hkf-try cargo run -p hkf-dioxus`

## Test it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

To check the real window (it renders, navigates, loads the fonts, and the
Content-Security-Policy blocks nothing it needs), run:

```sh
cargo run -p hkf-dioxus --example live_check
```

It prints `LIVE_CHECK ok …` and exits 0. If it hangs, the webview never answered: check the
CSP in `apps/dioxus/src/theme.rs` first.

To look at every screen without clicking through the app, write them as HTML files and
open them in a browser:

```sh
HKF_SNAPSHOT_DIR=/tmp/hkf-snapshots cargo test -p hkf-dioxus write_snapshots -- --ignored
```

Before a release, run through [the smoke test](docs/smoke-test.md) on each platform.

**Part 1 limits:** History, Players & Stats, the Rules editor, the Themes manager and Settings
come in part 2. Until then, Home only offers the most recent unfinished game; older and
finished games are saved but can't be opened from the app yet.

Fonts: Inter and Playfair Display, under the SIL Open Font License (`shared/theme/fonts`).
````

- [ ] **Step 5: Create `docs/smoke-test.md` with exactly this**

```markdown
# Manual smoke test

Run on macOS, Linux and Windows before a release, with a throwaway data folder:
`HKF_DATA_DIR=<empty folder> cargo run -p hkf-dioxus` (on Windows PowerShell:
`$env:HKF_DATA_DIR="C:\temp\hkf"; cargo run -p hkf-dioxus`).

## Dioxus app

0. `cargo run -p hkf-dioxus --example live_check` prints `LIVE_CHECK ok`. If it hangs or the
   app window is blank, open the webview's devtools (right-click → Inspect, in debug builds)
   and look for Content-Security-Policy errors in the console.
1. The window opens on Home in Midnight felt: green felt, gold accents, serif headings.
   No Resume card yet.
2. **New game:** choose Hand, Knee & Foot and "2 teams of 2". Type a new name in a seat and
   press Enter: the player is added and seated. Fill all four seats (reuse a name from the
   chips for one). Leave one team name blank: its placeholder shows the players' names.
   Start game is disabled until every seat is filled. Also try "＋ Add a team" and a team's
   Players stepper (uneven teams), then go back to "2 teams of 2". Typing part of an existing
   name and pressing Enter seats that player instead of creating a new one.
3. **Scoreboard:** both teams at 0, "Score round 1", meld minimum 50.
4. **Score round 1:** for team 1 add K, 8, Wild, 5 and 7 books; give the 8 two 2s; give the
   Wild book 5 twos and 2 jokers. Each book shows its type and value as you go. Tick
   "Went out" for team 1, then for team 2: only team 2 stays ticked. Untick it. Tick
   "Went out" for team 2 with no books: a message says what it is missing and Save is
   disabled. Untick it and tick it for team 1 again.
5. Open **Count** next to "Cards left in hand" for team 2: one column per pile (Hand, Knee,
   Foot). Add 2 aces and a joker: the panel shows "Counted 90" and the field is unchanged
   until you press "Use 90". A Wild book has one Jokers stepper; the rest are 2s.
   Change something and press Cancel: it asks before discarding.
6. Save: the round summary animates in, the leader glows gold, "Score round 2" is offered.
7. On the scoreboard, click round 1 in the grid, change something, save: totals update.
8. Play rounds 2 to 4 (empty rounds are fine). After round 4 the summary asks about the
   optional round 5: choose "Finish the game". The winner screen shows the trophy.
   From the winner screen, open the Scoreboard, click round 2 and change it: the totals
   update even though the game is finished.
9. Back on Home there is no Resume card (the game is finished).
9a. Start a game, score one round, then "Finish game" on the scoreboard: the winner screen
   appears with that round's scores.
10. Start a second game, score a round, quit the app, start it again: Home offers Resume for it.
11. **Conflict:** open the same game's Score Round in two app windows (run the app twice), save
    in one, then save in the other: a dialog offers "Reload theirs" or "Overwrite with mine".
    Try both. If you were editing a round, "Reload theirs" keeps what you typed.
12. Resize the window to its minimum width: score columns stack instead of overflowing.
13. Quit, then run with `--reset-theme`: the app still starts in Midnight felt.
```

- [ ] **Step 6: Create `apps/dioxus/examples/live_check.rs` with exactly this**

```rust
//! Opens the real app in a real window, under the app's real
//! Content-Security-Policy, clicks from Home to New Game, and checks what the
//! webview shows. Server-side rendering tests can't catch a blank window
//! (e.g. a CSP that blocks the Dioxus bridge); this can.
//!
//! `cargo run -p hkf-dioxus --example live_check`
//!
//! Prints `LIVE_CHECK ok {...}` and exits 0, or `LIVE_CHECK FAILED {...}` and
//! exits 1. If the webview never answers within 30 s (the bridge is blocked),
//! it prints `LIVE_CHECK FAILED timeout` and exits 2. Uses a fresh temp data
//! folder.
//!
//! The check script runs through `document::eval`, which needs `'unsafe-eval'`;
//! that is added here only. Everything else is the app's CSP unchanged.

use std::sync::Arc;

use dioxus::prelude::*;
use hkf_core::store::Store;
use hkf_dioxus::app::App;
use hkf_dioxus::theme::CSP;

const SCRIPT: &str = r#"
const out = { violations: [] };
document.addEventListener('securitypolicyviolation', e =>
    out.violations.push(e.violatedDirective + ' ' + e.blockedURI));
try {
    await new Promise(r => setTimeout(r, 1000));
    out.home = document.querySelector('h1')?.textContent;
    [...document.querySelectorAll('a')].find(a => a.textContent.trim() === 'New game')?.click();
    await new Promise(r => setTimeout(r, 1000));
    out.after_click = document.querySelector('h1')?.textContent;
    await document.fonts.ready;
    out.fonts = document.fonts.check('16px "Playfair Display"') && document.fonts.check('16px Inter');
} catch (e) {
    out.error = String(e);
}
dioxus.send(JSON.stringify(out));
"#;

#[component]
fn Check() -> Element {
    use_effect(|| {
        spawn(async {
            let result = match document::eval(SCRIPT).recv::<String>().await {
                Ok(json) => json,
                Err(e) => format!("{{\"error\": \"{e:?}\"}}"),
            };
            let ok = result.contains(r#""home":"Hand, Knee & Foot""#)
                && result.contains(r#""after_click":"New game""#)
                && result.contains(r#""fonts":true"#)
                && result.contains(r#""violations":[]"#);
            println!("LIVE_CHECK {} {result}", if ok { "ok" } else { "FAILED" });
            let _ = std::fs::remove_dir_all(data_dir());
            std::process::exit(if ok { 0 } else { 1 });
        });
    });
    rsx! { App {} }
}

fn data_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("hkf-live-check-{}", std::process::id()))
}

fn main() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(30));
        println!("LIVE_CHECK FAILED timeout: the webview never answered (check the CSP)");
        let _ = std::fs::remove_dir_all(data_dir());
        std::process::exit(2);
    });
    let store = Store::open(data_dir()).expect("open a temp data folder");
    let csp = CSP.replace(
        "script-src 'self' 'unsafe-inline'",
        "script-src 'self' 'unsafe-inline' 'unsafe-eval'",
    );
    let config = dioxus::desktop::Config::new()
        .with_menu(None)
        .with_custom_head(format!(
            r#"<meta http-equiv="Content-Security-Policy" content="{csp}">"#
        ));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .with_context(Arc::new(store))
        .launch(Check);
}
```

- [ ] **Step 7: Run the tests**

Run: `cargo test -p hkf-dioxus`
Expected: all pass, 46 in total across the test binaries it runs.

- [ ] **Step 8: Format and lint**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
Expected: no output, exit 0. (The files above are already rustfmt-clean; if `--check` complains, a file was mistyped.)

- [ ] **Step 9: Commit**

```bash
git add apps/dioxus/src/screens/round_summary.rs apps/dioxus/src/snapshots.rs apps/dioxus/src/lib.rs README.md docs/smoke-test.md apps/dioxus/examples/live_check.rs
git commit -m "feat(dioxus): round summary and winner; snapshots, README, smoke test"
```

### Task 13: Look at it

- [ ] **Step 1: Check the real window**

Run: `cargo run -p hkf-dioxus --example live_check`
Expected: `LIVE_CHECK ok {"violations":[],"home":"Hand, Knee & Foot","after_click":"New game","fonts":true}` and exit 0 within about 30 s.
If it prints `LIVE_CHECK FAILED timeout` (exit 2), or the app window is blank: run the app, right-click → Inspect (debug builds), and look in the console for Content-Security-Policy errors; compare `CSP` in `theme.rs` with Task 2.

- [ ] **Step 2: Run the app on a throwaway data folder**

Run: `HKF_DATA_DIR=$(mktemp -d) cargo run -p hkf-dioxus`
Expected: a "Hand, Knee & Foot" window in Midnight felt. Follow `docs/smoke-test.md` and note anything that looks or behaves wrong.

- [ ] **Step 3: Snapshot every screen**

Run: `HKF_SNAPSHOT_DIR=/tmp/hkf-snapshots cargo test -p hkf-dioxus write_snapshots -- --ignored`
Expected: `home.html`, `new-game.html`, `scoreboard.html`, `score-round.html`, `summary.html` in that folder, each looking like the app when opened in a browser.

No commit: this task only checks the result.

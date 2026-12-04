# Hand, Knee & Foot

A desktop scorer for the card games **Hand & Foot** and **Hand, Knee & Foot**,
for macOS, Linux and Windows.

- `crates/hkf-core`: all rules, scoring, validation and saving (no UI).
- `crates/hkf-app`: shared app logic: sessions, history and stats rows, theme loading.
- `apps/dioxus`: the Dioxus desktop app.
- `apps/tauri`: the Tauri app: Rust commands in `src-tauri`, Svelte frontend in `src`.
- `shared/theme`: the Midnight felt stylesheet, the theme preview page and the bundled
  fonts, shared by the apps.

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

## Run the Tauri app

You need Node.js 22.22.2 or newer (or 24.15+) with npm, and on Linux the same webview
libraries as above. Build the frontend, then run the app from the repository root:

```sh
cd apps/tauri && npm ci && npm run build && cd ../..
cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml
```

The same options work: `cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml -- --reset-theme`,
and `HKF_DATA_DIR=<folder>`. Both apps share the data folder, so a game started in one
shows in the other.

The app always runs the built frontend in `apps/tauri/dist`: run `npm run build` again
after changing anything under `apps/tauri/src`. A window that says "Frontend not built"
means that step was skipped.

The Tauri app is its own Cargo workspace (`apps/tauri/src-tauri`, with its own lockfile)
because Dioxus and Tauri link different versions of webkit2gtk, which can't share one
lockfile; the root workspace's commands don't see it, so its commands below name its
manifest.

The two apps have the same screens. Both share the data folder, so players, rules and
themes made in one show in the other.

## Test it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

To check the real window (it renders, navigates, loads the fonts, previews and switches
themes, and the Content-Security-Policy blocks nothing it needs), run:

```sh
cargo run -p hkf-dioxus --example live_check
```

It prints `LIVE_CHECK ok …` and exits 0 within about 30 seconds. If it prints
`LIVE_CHECK FAILED timeout`, the webview never answered: check the CSP in
`apps/dioxus/src/theme.rs` first.

To look at every screen without clicking through the app, write them as HTML files and
open them in a browser:

```sh
HKF_SNAPSHOT_DIR=/tmp/hkf-snapshots cargo test -p hkf-dioxus write_snapshots -- --ignored
```

The Tauri app:

```sh
cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml
cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets -- -D warnings
cd apps/tauri && npm run check && npm test
```

Its real-window check (it resumes a game, scores and saves a round, opens New Game, and
checks the fonts, the active theme and that the Content-Security-Policy blocks nothing;
then it also opens Themes, checks each preview's theme and fonts and switches theme):
run `npm run build` in `apps/tauri`, then from the root:

```sh
cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml --features live-check
```

It prints `LIVE_CHECK ok … persisted=true` and exits 0 within about 30 seconds.

The frontend's TypeScript types for everything that crosses IPC are generated from the
Rust types and committed (`apps/tauri/src/lib/bindings`); a test fails when they are
stale. After changing such a type, regenerate them:

```sh
HKF_WRITE_BINDINGS=1 cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --test bindings
```

Before a release, run through [the smoke test](docs/smoke-test.md) on each platform.

CI (`.github/workflows/ci.yml`) runs all of the above (both workspaces, the frontend
checks, and the bindings check) on Linux, macOS and Windows.

## Themes

A theme is one CSS file that overrides Midnight felt's design tokens (the variables at the
top of `shared/theme/base.css`); anything it leaves out keeps the Midnight felt value.
Upload one from **Themes** (the Tauri app opens the system's file dialog). An optional first comment names it:

```css
/* @name Ocean  @author You */
:root {
  --bg: #0d1b2a;
  --accent: #3fa7d6;
}
```

A light theme should also set `--color-scheme: light;` so the system draws dropdown lists
and scrollbars to match.

Themes can't load anything from the internet (no `@import`, only `data:` URLs and relative
paths), and the app's Content-Security-Policy blocks remote content anyway.

Fonts: Inter and Playfair Display, under the SIL Open Font License (`shared/theme/fonts`).

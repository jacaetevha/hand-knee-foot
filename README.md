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

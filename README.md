# Meldfelt

Meldfelt — Score every book. Keep the felt honest & easy.

A desktop scorer for the card games **Hand & Foot** and **Hand, Knee & Foot**,
for macOS, Linux and Windows.

- `crates/meldfelt-core`: all rules, scoring, validation and saving (no UI).
- `crates/meldfelt-app`: shared app logic: sessions, history and stats rows, theme loading.
- `apps/dioxus`: the Dioxus desktop app.
- `shared/theme`: the Midnight felt stylesheet, the theme preview page and the bundled
  fonts, used by the app.

The Tauri version of the app lives on the `tauri` branch, which is no longer updated.

## Run it

```sh
cargo run -p meldfelt
```

On Linux, install the webview libraries first (Ubuntu / Pop!_OS):

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev
```

Options:

- `--reset-theme` goes back to Midnight felt if a custom theme made the app unreadable:
  `cargo run -p meldfelt -- --reset-theme`
- `MELDFELT_DATA_DIR=<folder>` keeps games in that folder instead of the normal data folder,
  for trying things out: `MELDFELT_DATA_DIR=/tmp/meldfelt-try cargo run -p meldfelt`
- `meldfelt <file>.meldfelt` imports a game file when the app starts (the extension can be
  any case).

Games live in the OS data folder (`Meldfelt`, e.g. `~/Library/Application Support/Meldfelt`
on macOS). Before the app was called Meldfelt the folder was `HandKneeFoot`: on first launch
the app moves it to the new name (unless `MELDFELT_DATA_DIR` is set), and leaves it alone if
a `Meldfelt` folder already exists.

## Package for Mac

<img src="assets/icon/icon-512.png" alt="App icon: three cards on Midnight felt" width="128">

Builds `target/macos/Meldfelt-<version>.dmg`: open it and drag Meldfelt to Applications.
The app runs on Apple Silicon and Intel Macs.

You need the Xcode command line tools, `rsvg-convert` (`brew install librsvg`) and both Rust
targets (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`). Then:

```sh
scripts/package-macos.sh
```

The build isn't notarized, so the first time you open it, right-click the app and choose
Open. To sign and notarize for other people, set `SIGN_IDENTITY` (a "Developer ID
Application" certificate) and `NOTARY_PROFILE` (from `xcrun notarytool store-credentials`).

## Sending a game to someone

File › Export Game… (⌘E, or Ctrl+E on Windows and Linux) saves the game on screen as a
`.meldfelt` file to attach to an email. The other person opens it with File › Import Game… (⌘O,
or Ctrl+O on Windows and Linux), or by double-clicking it on a Mac where the app is
installed. (Files from before the rename end in `.hkf`: rename them to `.meldfelt`.)
Players are matched to their player list by name; anyone missing is added. If
they already have the game, they can replace their copy or keep both (Keep both is the
default, and loses nothing).

Import is unavailable while scoring a round or editing rules: finish or cancel first.

## Test it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

To check the real window (it renders, navigates, loads the fonts, previews and switches
themes, and the Content-Security-Policy blocks nothing it needs), run:

```sh
cargo run -p meldfelt --example live_check
```

It prints `LIVE_CHECK ok …` and exits 0 within about 30 seconds. If it prints
`LIVE_CHECK FAILED timeout`, the webview never answered: check the CSP in
`apps/dioxus/src/theme.rs` first.

To look at every screen without clicking through the app, write them as HTML files and
open them in a browser:

```sh
MELDFELT_SNAPSHOT_DIR=/tmp/meldfelt-snapshots cargo test -p meldfelt write_snapshots -- --ignored
```

Before a release, run through [the smoke test](docs/smoke-test.md) on each platform.

CI (`.github/workflows/ci.yml`) runs the format, lint and test commands on Linux, macOS
and Windows.

## Themes

Three themes are built in: Midnight felt (the default), Ocean and Daylight (a light theme).
Their files are in `shared/theme`.

A theme is one CSS file that overrides Midnight felt's design tokens (the variables at the
top of `shared/theme/base.css`); anything it leaves out keeps the Midnight felt value.
Upload one from **Themes**. To start from a complete file, use "Start a theme file…" under
"Make your own theme": it saves every token with the values of the theme in use. An
optional first comment names a theme:

```css
/* @name Harbor  @author You */
:root {
  --bg: #1b1d2a;
  --accent: #e07a5f;
}
```

A light theme should also set `--color-scheme: light;` so the system draws dropdown lists
and scrollbars to match.

Themes can't load anything from the internet (no `@import`, only `data:` URLs and relative
paths), and the app's Content-Security-Policy blocks remote content anyway.

Fonts: Inter and Playfair Display, under the SIL Open Font License (`shared/theme/fonts`).

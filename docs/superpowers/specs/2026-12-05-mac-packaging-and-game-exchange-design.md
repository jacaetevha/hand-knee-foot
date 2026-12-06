# Mac Packaging, Menus and Game Exchange — Design

Date: 2026-12-05. Builds on [the scorer design](2026-12-02-hand-knee-foot-scorer-design.md).

## 1. Goals

- An app icon.
- A one-command build of an installable Mac package: a universal (Apple Silicon + Intel) `.app`
  in a drag-to-Applications `.dmg`. Unsigned for now (personal use), with optional signing and
  notarization for sharing later.
- Native menus on macOS, Windows and Linux, following each platform's conventions.
- Export a game to a `.hkf` file that can be emailed, and import it in another copy of the app
  (menu, double-click on macOS, or a command-line path).

Out of scope: Windows and Linux packages and their file associations; a window icon on
Windows/Linux; CI or GitHub Release builds; a readable (non-app) scoresheet export.

No new crates. Everything used is in the tree already (`muda` and `tao` through
`dioxus-desktop`, `rfd`, `serde_json`) or ships with macOS (`lipo`, `codesign`, `hdiutil`,
`iconutil`, `plutil`, `notarytool`). `rsvg-convert` (Homebrew `librsvg`) and the Rust target
`x86_64-apple-darwin` are build-time requirements.

## 2. Icon

- Source: `assets/icon/icon.svg`, 1024×1024, hand-written, no text (renders the same everywhere).
- Design: macOS rounded-square silhouette with the standard ~100px margin; Midnight felt radial
  gradient (`#1d4033` → `#0b1612`) with a thin gold rim (`#d4af37`); three cream cards
  (`#f3efe2`) fanned at about −15°, 0°, +15°, showing a large ♠ / ♥ / ♣ drawn as paths
  (red `#e5605c`, near-black for black suits). Tuned by eye so it still reads as cards at
  16 and 32px.
- `assets/icon/icon-512.png` is committed as a preview (README). `AppIcon.icns` is generated at
  build time and not committed.

## 3. Mac build: `scripts/package-macos.sh`

Output in `target/macos/`. Steps:

1. Check tools (`rsvg-convert`, `iconutil`, `lipo`, `hdiutil`, `plutil`, both Rust targets
   installed); a missing one prints how to get it and exits non-zero.
2. `cargo build --release --locked -p hkf-dioxus --target aarch64-apple-darwin`, the same for
   `x86_64-apple-darwin`; `lipo -create` into one binary.
3. Icon: `rsvg-convert` renders the ten iconset sizes (16, 32, 128, 256, 512 at @1x and @2x),
   `iconutil -c icns` packs `AppIcon.icns`.
4. Assemble `Hand, Knee & Foot.app/Contents/{MacOS/hand-knee-foot, Resources/AppIcon.icns,
   Info.plist}`. `Info.plist` is generated from `apps/dioxus/macos/Info.plist.in` with the version
   from `apps/dioxus/Cargo.toml`; bundle id `org.wordsanddeeds.hand-knee-foot`;
   `LSMinimumSystemVersion` 11.0; `NSHighResolutionCapable`; the `.hkf` document type (§5.5).
   `plutil -lint` checks it.
5. Sign: `codesign --force --options runtime --timestamp -s "$SIGN_IDENTITY"` when
   `SIGN_IDENTITY` is set, else ad-hoc `codesign --force -s -` (required for arm64 to run).
6. `hdiutil create -format UDZO` → `Hand-Knee-Foot-<version>.dmg`, containing the app and an
   `Applications` symlink (staged in a temp folder).
7. When `NOTARY_PROFILE` is set (a `notarytool store-credentials` profile): `xcrun notarytool
   submit --wait`, then `xcrun stapler staple` the dmg. Otherwise print the first-launch note for
   unsigned apps (right-click → Open).

The README gets a "Package for Mac" section (prerequisites, the command, the env vars).

## 4. Menus: `apps/dioxus/src/menu.rs`

One table of actions with stable ids (`import`, `export`, `settings`), built into a `muda::Menu`
per platform (`cfg(target_os)`), passed to `Config::with_menu`. One `use_muda_event_handler` in
`App` maps ids to actions, so behaviour is shared and only the layout differs. Predefined items
are used wherever muda has them.

macOS (the system menu bar):

- **Hand, Knee & Foot:** About, Settings… ⌘,, Hide, Hide Others, Show All, Quit ⌘Q
- **File:** Import Game… ⌘O, Export Game… ⌘E, Close Window ⌘W
- **Edit:** Undo, Redo, Cut, Copy, Paste, Select All (without these, ⌘C/⌘V don't work in fields)
- **Window:** Minimize, Zoom, Fullscreen

Windows (in-window menu bar):

- **File:** Import Game… Ctrl+O, Export Game… Ctrl+E, Settings… Ctrl+,, Exit (Alt+F4)
- **Help:** About Hand, Knee & Foot

Linux (in-window menu bar):

- **File:** Import Game… Ctrl+O, Export Game… Ctrl+E, Settings… Ctrl+,, Quit Ctrl+Q
- **Help:** About Hand, Knee & Foot

No Edit menu on Windows or Linux: WebView2 and WebKitGTK already handle the clipboard and undo
shortcuts in the page, and muda's predefined Copy/Paste there target the window rather than the
webview's focused field, so adding them could break shortcuts that work today.

- **Export Game…** is enabled only while a game screen is shown (Scoreboard, ScoreRound,
  RoundSummary) and exports the game as saved; a round being entered is not included.
- **About:** the standard macOS panel; muda's About dialog on Windows/Linux, with name, version
  and a one-line description.
- **Settings…** navigates to Settings, except on editing screens (ScoreRound, RuleEditor),
  where it does nothing, like the hidden nav links. Import is refused there with a toast.

## 5. Game exchange

### 5.1 File format

A `.hkf` file is UTF-8 JSON in the existing envelope plus a `kind`:

```json
{ "schema_version": 1, "kind": "hkf-game",
  "data": { "game": { "…": "the saved Game, rules included" },
            "players": [ { "id": "…", "name": "Kim" } ] } }
```

`players` lists exactly the game's players (id and name), nothing else from the roster.
Suggested file name: `<Team 1> vs <Team 2> – <YYYY-MM-DD>.hkf`, the game's `created_at` as a
local date, with characters invalid in file names on any OS removed.

### 5.2 Core: `crates/hkf-core/src/exchange.rs` (no I/O)

- `export_game(&Game, &Roster) -> Result<String, ExchangeError>` (a team player missing from the
  roster is an error; it can't happen for saved games).
- `parse_export(&str) -> Result<GameExport, ExchangeError>`. Refuses: invalid JSON, no `kind`
  or a different one (`NotAGameFile`); the right `kind` with a damaged `data` (`Invalid`, with
  the detail); `schema_version` above
  `SCHEMA_VERSION` (`NewerVersion`), a team player missing from `players`, or an empty name
  (`Invalid`).
- `adopt_players(&GameExport, &Roster, now) -> Adopted { game, roster, added: Vec<String> }`.
  For each exported player, in order: an **active** roster player with the same name
  (case-insensitive, trimmed) → that player; else an **archived** one with that name → that
  player (stays archived); else add a new player with the exported name. The game's team player
  ids are rewritten to the local ids. A game sent back to its sender maps onto the original
  players. A local player is matched at most once: if two exported players would match the same
  local player (e.g. "Kim" and "kim"), the import is refused with `Invalid` naming the clash,
  since a game can't hold one player twice.

### 5.3 App logic: `crates/hkf-app/src/import.rs`

- `plan_import(&Store, &Roster, text) -> Result<ImportPlan, String>`: parse, adopt players
  against the given roster, and look up a local game with the same id. The plan holds the parsed
  export, the adopted game, names of players to add, and `existing: Option<Game>`;
  `ImportPlan::identical()` is the adopted game `==` the local game (whole `Game`, `updated_at`
  included). `summary(&Game)` gives what the prompt shows (rounds played, last updated, finished).
- `apply_import(&Store, &mut RosterSession, &ImportPlan, ImportChoice) -> Result<Imported, String>`
  (`Imported { id, added }`, for the toast) with `ImportChoice`
  `New`, `Replace` or `KeepBoth`. Saves the roster first through `RosterSession::change`, whose
  closure re-runs `adopt_players` against the roster it is given (so a roster changed elsewhere
  since the plan still gets consistent ids); the game saved is the one from that final
  adoption. Then the game: `New` and
  `KeepBoth` create it (`KeepBoth` with a fresh `GameId`), `Replace` overwrites. If the game
  save fails, the only leftover is unused players, never a game with unknown players.
- A `Replace` of a game open elsewhere is handled by the existing revision conflict flow on
  that screen. In this window, `Scoreboard` remounts (keyed on the game id and an import
  counter in app state), because a screen loads its game once when it mounts.

### 5.4 UI

- **Export** (⌘E / Ctrl+E): rfd save dialog filtered to `.hkf`, with the suggested name; on
  success a toast: "Exported … — ready to attach to an email".
- **Import** (⌘O / Ctrl+O, double-click, command-line path): read the file, `plan_import`:
  - no local copy → save, open its scoreboard, toast "Imported Kim & Jason vs Pat & Lee
    (2 new players)" (the count only when players were added);
  - identical local copy → open it, toast "Already up to date";
  - different local copy → an import prompt (modal in `Shell`, driven by app state) comparing
    the two (rounds played, last updated, finished) with **Replace yours**, **Keep both**,
    **Cancel**.
- Errors are toasts and nothing is saved: "Couldn't read …" (I/O), "This isn't a Hand, Knee &
  Foot game file", "Made by a newer version of the app — update to open it", or the store's
  message for a failed save. A game whose rounds fail newer validation still imports (it's
  saved data, like an old local game).

### 5.5 Opening files

- **macOS:** `Info.plist` declares `CFBundleDocumentTypes` (role Editor, `LSHandlerRank` Owner)
  and `UTExportedTypeDeclarations` for `org.wordsanddeeds.hand-knee-foot.game` (extension `hkf`,
  conforms to `public.json`). `main.rs` registers `Config::with_custom_event_handler`; tao's
  `Event::Opened { urls }` file paths go to a shared `Opener` created in `main.rs`: a queue
  plus, once the UI is running, the `UnboundedSender` of a coroutine in `App` (re-exported by
  Dioxus, so no dependency changes). Paths opened before `App` registers its sender wait in the
  queue and are drained when it does. Both sides run on the main thread.
- **All platforms:** `hand-knee-foot <path>.hkf` imports that file on start (the hook a
  Windows/Linux file association would use later, and handy for testing on macOS). It goes
  through the same `Opener` queue. `--reset-theme` keeps working alongside it.

## 6. Testing

- **Core** (`exchange.rs`): export → parse round-trips the game; name matching (case and
  spacing, archived match, new player, sent-back game maps to original ids); refusals (newer
  version, wrong kind, garbage, missing player, empty name, two players matching one local
  player).
- **App** (`import.rs`): plans for new, different duplicate and identical duplicate; `KeepBoth`
  gets a new id and leaves the original; `Replace` overwrites; the roster is saved before the
  game; a roster changed between plan and apply still yields a game whose players are all in
  the saved roster.
- **Menu:** per platform, the built table has the expected items and shortcuts, and every action
  id has a handler.
- **UI** (SSR): the import prompt renders both copies' details; Export is enabled only on game
  screens.
- **Package script:** run it, then `lipo -archs` shows `x86_64 arm64`, `plutil -lint` and
  `codesign --verify --deep --strict` pass, and the dmg mounts with the app and the Applications
  link.
- **Smoke test** (`docs/smoke-test.md`) additions: install from the dmg and first launch; the
  icon in Finder, Dock and ⌘-Tab; ⌘C/⌘V in a score field on macOS and Ctrl+C on Windows/Linux;
  Export disabled on Home; export on one machine and double-click the file on another Mac;
  import a game sent back and choose Replace.

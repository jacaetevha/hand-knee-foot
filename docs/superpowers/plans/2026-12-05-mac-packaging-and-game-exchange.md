# Mac Packaging, Menus and Game Exchange Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Export and import games as `.hkf` files, give the app native menus on macOS, Windows and Linux, and build a universal, installable Mac `.dmg` with an app icon.

**Architecture:** File format and player matching are pure functions in `hkf-core` (`exchange.rs`); planning and applying an import (with store and roster revisions) live in `hkf-app` (`import.rs`); the Dioxus app adds thin glue (`exchange.rs` for dialogs and toasts, `opener.rs` for files arriving from Finder or the command line, `menu.rs` for menus) plus an import prompt. Packaging is a shell script using only macOS tools plus `rsvg-convert`.

**Tech Stack:** Rust 2024 (MSRV 1.89), Dioxus 0.7.10 desktop (re-exports `muda` 0.17 and `tao`), `rfd` 0.17, serde_json, chrono; bash, `lipo`, `iconutil`, `codesign`, `hdiutil`, `rsvg-convert`.

**Spec:** `docs/superpowers/specs/2026-12-05-mac-packaging-and-game-exchange-design.md`.

---

## Before you start

- Branch: `git switch -c mac-packaging` from `master`.
- **No new crates and no new features on existing crates.** If something seems to need one, stop and ask.
- Stage files **by explicit path** as each Commit step shows. Never `git add -A` or `git add .`.
- After each task: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and the tests named in the task. Run `cargo fmt --all` if the check fails (rsx! blocks aren't formatted by rustfmt: indent them by hand like the surrounding code).
- Commit messages: Conventional Commits, no AI attribution lines.

## Things that will surprise you

- **Hooks run before any early return** in a component (Dioxus rule). Render tests go through a `VirtualDom` (`crate::testing::render` / `render_route`), never `dioxus_ssr::render_element`.
- **`muda` menus can't be created in unit tests on macOS** (they need the main thread). That's why `menu.rs` splits a plain-data `layout()` (tested) from `build()` (not tested; checked by running the app).
- **`dioxus::desktop::window()` panics outside a desktop window** (SSR tests). Components that use it (`MenuBridge`, `OpenFiles`) are only rendered when `try_use_context::<DesktopContext>()` is `Some`.
- **The channel from `Opener` to the UI** is `futures_channel`'s, re-exported by Dioxus through `use_coroutine` (`UnboundedReceiver`). Read it with `rx.recv().await` (returns `Result`), not `StreamExt::next` (that would need `futures-util`).
- **The router from a non-hook context:** `dioxus::router::router().current::<Route>()`.
- **`RosterSession::change` becomes generic over its error type** in Task 4, so `adopt_players` (which returns `ExchangeError`) can run inside it.

## File structure

| File | Responsibility |
|------|----------------|
| `crates/hkf-core/src/error.rs` (modify) | `ExchangeError` |
| `crates/hkf-core/src/exchange.rs` (new) | `.hkf` format: `export_game`, `parse_export`, `adopt_players`, `export_file_name` |
| `crates/hkf-app/src/players.rs` (modify) | `RosterSession::change` generic error |
| `crates/hkf-app/src/import.rs` (new) | `ImportPlan`, `plan_import`, `apply_import`, `summary`, `imported_message` |
| `apps/dioxus/src/routes.rs` (modify) | `Route::game_id`, `Route::is_editing` |
| `apps/dioxus/src/opener.rs` (new) | Queue of paths to import until the UI connects |
| `apps/dioxus/src/exchange.rs` (new) | Export/import dialogs, file I/O, toasts |
| `apps/dioxus/src/components/import_prompt.rs` (new) | Replace / Keep both / Cancel dialog |
| `apps/dioxus/src/menu.rs` (new) | Menu layout per platform, `build()`, `MenuBridge` |
| `apps/dioxus/src/state.rs`, `app.rs`, `main.rs`, `lib.rs` (modify) | Wiring |
| `shared/theme/base.css` (modify) | `.compare` table in the prompt |
| `assets/icon/icon.svg`, `assets/icon/icon-512.png` (new) | Icon source and preview |
| `apps/dioxus/macos/Info.plist.in` (new) | Bundle plist template |
| `scripts/package-macos.sh` (new) | Build the `.app` and `.dmg` |
| `README.md`, `docs/smoke-test.md` (modify) | Docs |

---

### Task 1: `.hkf` format in the core (export and parse)

**Files:**
- Modify: `crates/hkf-core/src/error.rs` (append)
- Create: `crates/hkf-core/src/exchange.rs`
- Modify: `crates/hkf-core/src/lib.rs` (add `pub mod exchange;` after `pub mod error;`)

- [ ] **Step 1: Add the error type.** Append to `crates/hkf-core/src/error.rs`:

```rust
/// A `.hkf` game file that can't be imported, or a game that can't be exported.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ExchangeError {
    #[error("This isn't a Hand, Knee & Foot game file.")]
    NotAGameFile,
    #[error("This game was made by a newer version of the app. Update the app to open it.")]
    NewerVersion { found: u32, supported: u32 },
    #[error("This game file can't be used: {0}")]
    Invalid(String),
}
```

- [ ] **Step 2: Write `exchange.rs` with failing tests first.** Create `crates/hkf-core/src/exchange.rs`:

```rust
//! Game files for sending a game to someone else (`.hkf`; spec 2026-12-05 §5).
//!
//! ```text
//! {"schema_version": 1, "kind": "hkf-game",
//!  "data": {"game": Game, "players": [{"id": .., "name": ..}]}}
//! ```
//! No I/O here: the app reads and writes the files.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::ExchangeError;
use crate::game::Game;
use crate::ids::PlayerId;
use crate::roster::Roster;
use crate::store::SCHEMA_VERSION;

/// File extension of a game file, without the dot.
pub const FILE_EXTENSION: &str = "hkf";
const KIND: &str = "hkf-game";

/// One of the game's players, so the receiver can match them by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedPlayer {
    pub id: PlayerId,
    pub name: String,
}

/// What a game file holds: the game (rules included) and its players.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameExport {
    pub game: Game,
    pub players: Vec<ExportedPlayer>,
}

#[derive(Serialize)]
struct FileOut<'a> {
    schema_version: u32,
    kind: &'a str,
    data: &'a GameExport,
}

#[derive(Deserialize)]
struct Probe {
    schema_version: u32,
    kind: String,
}

#[derive(Deserialize)]
struct FileIn {
    data: GameExport,
}

/// The game file's text. Only the game's own players are included.
pub fn export_game(game: &Game, roster: &Roster) -> Result<String, ExchangeError> {
    let mut players = Vec::new();
    for id in game.teams.iter().flat_map(|t| &t.players) {
        let player = roster.get(*id).ok_or_else(|| {
            ExchangeError::Invalid(format!("player {id} isn't in the player list"))
        })?;
        players.push(ExportedPlayer {
            id: *id,
            name: player.name.clone(),
        });
    }
    let data = GameExport {
        game: game.clone(),
        players,
    };
    serde_json::to_string_pretty(&FileOut {
        schema_version: SCHEMA_VERSION,
        kind: KIND,
        data: &data,
    })
    .map_err(|e| ExchangeError::Invalid(e.to_string()))
}

/// Read a game file. Refuses other files, newer versions, and games whose
/// players aren't all named.
pub fn parse_export(text: &str) -> Result<GameExport, ExchangeError> {
    let probe: Probe = serde_json::from_str(text).map_err(|_| ExchangeError::NotAGameFile)?;
    if probe.kind != KIND {
        return Err(ExchangeError::NotAGameFile);
    }
    if probe.schema_version > SCHEMA_VERSION {
        return Err(ExchangeError::NewerVersion {
            found: probe.schema_version,
            supported: SCHEMA_VERSION,
        });
    }
    let file: FileIn =
        serde_json::from_str(text).map_err(|e| ExchangeError::Invalid(e.to_string()))?;
    let export = file.data;
    if let Some(player) = export.players.iter().find(|p| p.name.trim().is_empty()) {
        return Err(ExchangeError::Invalid(format!(
            "player {} has no name",
            player.id
        )));
    }
    let named: HashSet<PlayerId> = export.players.iter().map(|p| p.id).collect();
    if let Some(id) = export
        .game
        .teams
        .iter()
        .flat_map(|t| &t.players)
        .find(|id| !named.contains(id))
    {
        return Err(ExchangeError::Invalid(format!(
            "player {id} has no name in the file"
        )));
    }
    Ok(export)
}

#[cfg(test)]
pub(crate) mod tests {
    use chrono::{DateTime, TimeZone, Utc};

    use super::*;
    use crate::game::Team;
    use crate::presets::hand_knee_and_foot;

    pub(crate) fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 5, 19, 0, 0).unwrap()
    }

    /// Kim & Jason vs Pat & Lee, with a roster holding just those four.
    pub(crate) fn game_and_roster() -> (Game, Roster) {
        let mut roster = Roster::default();
        let ids: Vec<PlayerId> = ["Kim", "Jason", "Pat", "Lee"]
            .iter()
            .map(|n| roster.add(n, now()).unwrap())
            .collect();
        let teams = vec![
            Team::new("Kim & Jason", vec![ids[0], ids[1]]),
            Team::new("Pat & Lee", vec![ids[2], ids[3]]),
        ];
        let game = Game::new(hand_knee_and_foot(), teams, now()).unwrap();
        (game, roster)
    }

    #[test]
    fn export_then_parse_gives_back_the_game_and_its_players() {
        let (game, roster) = game_and_roster();
        let text = export_game(&game, &roster).unwrap();
        assert!(text.contains(r#""kind": "hkf-game""#), "{text}");
        let export = parse_export(&text).unwrap();
        assert_eq!(export.game, game);
        let names: Vec<&str> = export.players.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Kim", "Jason", "Pat", "Lee"]);
    }

    #[test]
    fn export_refuses_a_player_missing_from_the_roster() {
        let (game, _) = game_and_roster();
        assert!(matches!(
            export_game(&game, &Roster::default()),
            Err(ExchangeError::Invalid(_))
        ));
    }

    #[test]
    fn parse_refuses_other_files() {
        assert_eq!(parse_export("not json"), Err(ExchangeError::NotAGameFile));
        // A roster file: right envelope, no kind.
        assert_eq!(
            parse_export(r#"{"schema_version": 1, "data": {"players": []}}"#),
            Err(ExchangeError::NotAGameFile)
        );
        assert_eq!(
            parse_export(r#"{"schema_version": 1, "kind": "hkf-theme", "data": {}}"#),
            Err(ExchangeError::NotAGameFile)
        );
    }

    #[test]
    fn parse_refuses_newer_versions() {
        let (game, roster) = game_and_roster();
        let text = export_game(&game, &roster)
            .unwrap()
            .replacen(r#""schema_version": 1"#, r#""schema_version": 99"#, 1);
        assert_eq!(
            parse_export(&text),
            Err(ExchangeError::NewerVersion {
                found: 99,
                supported: SCHEMA_VERSION
            })
        );
    }

    #[test]
    fn parse_refuses_unnamed_or_missing_players() {
        let (game, roster) = game_and_roster();
        let text = export_game(&game, &roster).unwrap();
        let unnamed = text.replacen(r#""name": "Kim""#, r#""name": "  ""#, 1);
        assert!(matches!(parse_export(&unnamed), Err(ExchangeError::Invalid(_))));

        let mut export = parse_export(&text).unwrap();
        export.players.pop();
        let missing = serde_json::to_string(&FileOut {
            schema_version: SCHEMA_VERSION,
            kind: KIND,
            data: &export,
        })
        .unwrap();
        assert!(matches!(parse_export(&missing), Err(ExchangeError::Invalid(_))));
    }
}
```

Add `pub mod exchange;` to `crates/hkf-core/src/lib.rs` after `pub mod error;`.

- [ ] **Step 3: Run the tests.**

Run: `cargo test -p hkf-core exchange`
Expected: 5 tests PASS. (They were written with the code; if any fails, fix the code, not the test.)

- [ ] **Step 4: Commit.**

```bash
git add crates/hkf-core/src/error.rs crates/hkf-core/src/exchange.rs crates/hkf-core/src/lib.rs
git commit -m "feat(core): .hkf game files: export and parse"
```

---

### Task 2: Match imported players to the roster

**Files:**
- Modify: `crates/hkf-core/src/exchange.rs`

- [ ] **Step 1: Write the failing tests.** Add to the `tests` module in `exchange.rs`:

```rust
    /// A receiver's roster: "kim" (different case), an archived Pat, and Max.
    fn receiver() -> Roster {
        let mut roster = Roster::default();
        roster.add("kim", now()).unwrap();
        let pat = roster.add("Pat", now()).unwrap();
        roster.set_archived(pat, true).unwrap();
        roster.add("Max", now()).unwrap();
        roster
    }

    fn sent() -> GameExport {
        let (game, roster) = game_and_roster();
        parse_export(&export_game(&game, &roster).unwrap()).unwrap()
    }

    #[test]
    fn adopt_matches_by_name_and_adds_the_rest() {
        let export = sent();
        let mine = receiver();
        let adopted = adopt_players(&export, &mine, now()).unwrap();
        assert_eq!(adopted.added, ["Jason", "Lee"]);
        let kim = mine.find_active_by_name("Kim").unwrap().id;
        let pat = mine.players.iter().find(|p| p.name == "Pat").unwrap().id;
        assert_eq!(adopted.game.teams[0].players[0], kim);
        assert_eq!(adopted.game.teams[1].players[0], pat, "archived Pat is reused");
        assert!(adopted.roster.get(pat).unwrap().archived, "and stays archived");
        for id in adopted.game.teams.iter().flat_map(|t| &t.players) {
            assert!(adopted.roster.get(*id).is_some(), "{id} is in the roster");
        }
        assert_eq!(adopted.roster.players.len(), mine.players.len() + 2);
    }

    #[test]
    fn a_game_sent_back_maps_onto_the_original_players() {
        let (game, roster) = game_and_roster();
        let export = parse_export(&export_game(&game, &roster).unwrap()).unwrap();
        let adopted = adopt_players(&export, &roster, now()).unwrap();
        assert!(adopted.added.is_empty());
        assert_eq!(adopted.game, game);
        assert_eq!(adopted.roster, roster);
    }

    #[test]
    fn adopt_refuses_two_players_matching_one() {
        let mut export = sent();
        export.players[1].name = " KIM ".into();
        assert!(matches!(
            adopt_players(&export, &receiver(), now()),
            Err(ExchangeError::Invalid(_))
        ));
    }
```

- [ ] **Step 2: Run them to see them fail.**

Run: `cargo test -p hkf-core exchange`
Expected: compile error, `adopt_players` not found.

- [ ] **Step 3: Implement.** In `exchange.rs`, change the imports to:

```rust
use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::ExchangeError;
use crate::game::Game;
use crate::ids::PlayerId;
use crate::roster::{Player, Roster};
use crate::store::SCHEMA_VERSION;
```

and add after `parse_export`:

```rust
/// The imported game with local player ids, and the roster to save with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adopted {
    pub game: Game,
    pub roster: Roster,
    /// Names of the players added to the roster.
    pub added: Vec<String>,
}

/// Map the file's players onto `roster` (spec §5.2): an active player with
/// the same name (any case), else an archived one (it stays archived), else
/// a new player. Each local player is used at most once.
pub fn adopt_players(
    export: &GameExport,
    roster: &Roster,
    now: DateTime<Utc>,
) -> Result<Adopted, ExchangeError> {
    let mut roster = roster.clone();
    let mut used = HashSet::new();
    let mut local_ids = HashMap::new();
    let mut added = Vec::new();
    for player in &export.players {
        let name = player.name.trim();
        let found = roster
            .find_active_by_name(name)
            .or_else(|| find_archived(&roster, name))
            .map(|p| p.id);
        let id = match found {
            Some(id) => id,
            None => {
                let id = roster
                    .add(name, now)
                    .map_err(|e| ExchangeError::Invalid(e.to_string()))?;
                added.push(name.to_string());
                id
            }
        };
        if !used.insert(id) {
            return Err(ExchangeError::Invalid(format!(
                "two players in this game match “{name}” here"
            )));
        }
        local_ids.insert(player.id, id);
    }
    let mut game = export.game.clone();
    for id in game.teams.iter_mut().flat_map(|t| &mut t.players) {
        *id = *local_ids.get(id).ok_or_else(|| {
            ExchangeError::Invalid(format!("player {id} has no name in the file"))
        })?;
    }
    Ok(Adopted {
        game,
        roster,
        added,
    })
}

fn find_archived<'a>(roster: &'a Roster, name: &str) -> Option<&'a Player> {
    let name = name.to_lowercase();
    roster
        .players
        .iter()
        .find(|p| p.archived && p.name.to_lowercase() == name)
}
```

- [ ] **Step 4: Run the tests.**

Run: `cargo test -p hkf-core exchange`
Expected: 8 tests PASS.

- [ ] **Step 5: Commit.**

```bash
git add crates/hkf-core/src/exchange.rs
git commit -m "feat(core): match an imported game's players to the roster by name"
```

---

### Task 3: Export file name

**Files:**
- Modify: `crates/hkf-core/src/exchange.rs`

- [ ] **Step 1: Failing test.** Add to the `tests` module:

```rust
    #[test]
    fn file_name_is_the_teams_and_date_without_unsafe_characters() {
        let (mut game, _) = game_and_roster();
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        assert_eq!(
            export_file_name(&game, date),
            "Kim & Jason vs Pat & Lee – 2026-12-05.hkf"
        );
        game.teams[0].name = "A/B: \"C\"".into();
        game.teams[1].name = "D|E?".into();
        assert_eq!(export_file_name(&game, date), "AB C vs DE – 2026-12-05.hkf");
    }
```

- [ ] **Step 2: Run it.** `cargo test -p hkf-core file_name` → compile error, `export_file_name` not found.

- [ ] **Step 3: Implement.** Change the chrono import to `use chrono::{DateTime, NaiveDate, Utc};` and add after `export_game`:

```rust
/// Suggested file name: "Kim & Jason vs Pat & Lee – 2026-12-05.hkf", without
/// characters some systems don't allow in file names. `date` is the local
/// date the game was created.
pub fn export_file_name(game: &Game, date: NaiveDate) -> String {
    let teams: Vec<&str> = game.teams.iter().map(|t| t.name.as_str()).collect();
    let title: String = teams
        .join(" vs ")
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .filter(|c| !c.is_control())
        .collect();
    let title = title.trim();
    let title = if title.is_empty() { "Game" } else { title };
    format!("{title} – {date}.{FILE_EXTENSION}")
}
```

- [ ] **Step 4: Run.** `cargo test -p hkf-core exchange` → 9 PASS.

- [ ] **Step 5: Commit.**

```bash
git add crates/hkf-core/src/exchange.rs
git commit -m "feat(core): suggested file name for an exported game"
```

---

### Task 4: `RosterSession::change` takes any error type

**Files:**
- Modify: `crates/hkf-app/src/players.rs:37-43`

- [ ] **Step 1: Change the signature.** Replace

```rust
    pub fn change<T>(
        &mut self,
        store: &Store,
        mut edit: impl FnMut(&mut Roster) -> Result<T, RosterError>,
    ) -> Result<T, String> {
```

with

```rust
    pub fn change<T, E: std::fmt::Display>(
        &mut self,
        store: &Store,
        mut edit: impl FnMut(&mut Roster) -> Result<T, E>,
    ) -> Result<T, String> {
```

Then change the import `use hkf_core::error::{RosterError, StoreError};` to `use hkf_core::error::StoreError;`: the signature was the only place naming `RosterError`, and an unused import fails clippy.

- [ ] **Step 2: Run everything that uses it.**

Run: `cargo test -p hkf-app && cargo test -p hkf-dioxus`
Expected: all PASS, no new warnings (`cargo clippy --workspace --all-targets -- -D warnings`).

- [ ] **Step 3: Commit.**

```bash
git add crates/hkf-app/src/players.rs
git commit -m "refactor(app): roster changes can fail with any error type"
```

---

### Task 5: Plan and apply an import

**Files:**
- Create: `crates/hkf-app/src/import.rs`
- Modify: `crates/hkf-app/src/lib.rs` (add `pub mod import;` after `pub mod history;`)
- Modify: `apps/dioxus/src/model/mod.rs` (re-export: `pub use hkf_app::{format, history, import, players, session, stats};`)

- [ ] **Step 1: Write the module with its tests.** Create `crates/hkf-app/src/import.rs`:

```rust
//! Importing a `.hkf` game file (spec 2026-12-05 §5.3): plan, show the plan
//! when the game is already here, then apply the user's choice.

use chrono::{Local, Utc};
use hkf_core::error::{ExchangeError, StoreError};
use hkf_core::exchange::{GameExport, adopt_players, parse_export};
use hkf_core::game::Game;
use hkf_core::ids::GameId;
use hkf_core::roster::Roster;
use hkf_core::store::Store;

use crate::players::RosterSession;
use crate::session::GameSession;

#[derive(Debug, Clone, PartialEq)]
pub struct ImportPlan {
    pub export: GameExport,
    /// The game with local player ids, as it would be saved now.
    pub game: Game,
    /// Players importing would add to the roster.
    pub added: Vec<String>,
    /// The local game with the same id, if there is one.
    pub existing: Option<Game>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportChoice {
    /// The game isn't here yet.
    New,
    /// Overwrite the local copy.
    Replace,
    /// Save the file's copy as another game.
    KeepBoth,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    pub id: GameId,
    pub added: Vec<String>,
}

/// One copy of a game, for the "already here" prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopySummary {
    pub rounds: usize,
    /// Last updated, local time ("Dec 5, 2026, 7:00 PM").
    pub updated: String,
    pub finished: bool,
}

pub fn summary(game: &Game) -> CopySummary {
    CopySummary {
        rounds: game.rounds.len(),
        updated: game
            .updated_at
            .with_timezone(&Local)
            .format("%b %-d, %Y, %-I:%M %p")
            .to_string(),
        finished: game.is_finished(),
    }
}

impl ImportPlan {
    /// The same game is here, exactly as in the file.
    pub fn identical(&self) -> bool {
        self.existing.as_ref() == Some(&self.game)
    }

    /// "Kim & Jason vs Pat & Lee".
    pub fn title(&self) -> String {
        let teams: Vec<&str> = self.game.teams.iter().map(|t| t.name.as_str()).collect();
        teams.join(" vs ")
    }
}

/// Read the file's text and work out what importing it would do. Saves nothing.
pub fn plan_import(store: &Store, roster: &Roster, text: &str) -> Result<ImportPlan, String> {
    let export = parse_export(text).map_err(|e| e.to_string())?;
    let adopted = adopt_players(&export, roster, Utc::now()).map_err(|e| e.to_string())?;
    let existing = match store.load_game(export.game.id) {
        Ok(loaded) => Some(loaded.value),
        Err(StoreError::NotFound(_)) => None,
        Err(e) => return Err(e.to_string()),
    };
    Ok(ImportPlan {
        export,
        game: adopted.game,
        added: adopted.added,
        existing,
    })
}

/// Save the import. The roster goes first, matched again against the roster
/// as it is now (it may have changed since the plan), so the game only ever
/// names players that are saved.
pub fn apply_import(
    store: &Store,
    roster: &mut RosterSession,
    plan: &ImportPlan,
    choice: ImportChoice,
) -> Result<Imported, String> {
    let (mut game, added) = roster.change(store, |r| {
        let adopted = adopt_players(&plan.export, r, Utc::now())?;
        *r = adopted.roster;
        Ok::<_, ExchangeError>((adopted.game, adopted.added))
    })?;
    match choice {
        ImportChoice::New => {
            GameSession::create(store, game.clone()).map_err(|e| e.to_string())?;
        }
        ImportChoice::KeepBoth => {
            game.id = GameId::new();
            GameSession::create(store, game.clone()).map_err(|e| e.to_string())?;
        }
        ImportChoice::Replace => {
            store.save_game_overwrite(&game).map_err(|e| e.to_string())?;
        }
    }
    Ok(Imported { id: game.id, added })
}

/// The toast after an import.
pub fn imported_message(title: &str, added: usize) -> String {
    match added {
        0 => format!("Imported {title}."),
        1 => format!("Imported {title} (1 new player)."),
        n => format!("Imported {title} ({n} new players)."),
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use hkf_core::exchange::export_game;
    use hkf_core::game::Team;
    use hkf_core::ids::PlayerId;
    use hkf_core::presets::hand_and_foot;

    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        (dir, store)
    }

    /// The sender's game file: Kim & Jason vs Pat & Lee, one empty round.
    fn sent() -> (Game, String) {
        let mut roster = Roster::default();
        let ids: Vec<PlayerId> = ["Kim", "Jason", "Pat", "Lee"]
            .iter()
            .map(|n| roster.add(n, Utc::now()).unwrap())
            .collect();
        let teams = vec![
            Team::new("Kim & Jason", vec![ids[0], ids[1]]),
            Team::new("Pat & Lee", vec![ids[2], ids[3]]),
        ];
        let mut game = Game::new(hand_and_foot(), teams, Utc::now()).unwrap();
        let entries = game
            .team_ids()
            .into_iter()
            .map(hkf_core::scoring::RoundEntry::empty)
            .collect();
        game.record_round(entries, Utc::now()).unwrap();
        let text = export_game(&game, &roster).unwrap();
        (game, text)
    }

    fn receiver(store: &Store) -> RosterSession {
        let (mut session, _) = RosterSession::load(store).unwrap();
        session.find_or_add(store, "kim").unwrap();
        session
    }

    #[test]
    fn a_new_game_is_planned_then_saved_with_its_players() {
        let (_dir, store) = store();
        let mut roster = receiver(&store);
        let (sent, text) = sent();
        let plan = plan_import(&store, &roster.roster, &text).unwrap();
        assert_eq!(plan.existing, None);
        assert_eq!(plan.added, ["Jason", "Pat", "Lee"]);
        assert_eq!(plan.title(), "Kim & Jason vs Pat & Lee");
        assert!(store.list_games().unwrap().items.is_empty(), "planning saves nothing");

        let imported = apply_import(&store, &mut roster, &plan, ImportChoice::New).unwrap();
        assert_eq!(imported.id, sent.id);
        assert_eq!(imported.added.len(), 3);
        let saved = store.load_game(sent.id).unwrap().value;
        let (on_disk, _) = RosterSession::load(&store).unwrap();
        assert_eq!(on_disk.roster, roster.roster);
        for id in saved.teams.iter().flat_map(|t| &t.players) {
            assert!(on_disk.roster.get(*id).is_some(), "{id} saved");
        }
        assert_eq!(saved.rounds, sent.rounds);
    }

    #[test]
    fn importing_the_same_file_again_is_identical() {
        let (_dir, store) = store();
        let mut roster = receiver(&store);
        let (_, text) = sent();
        let plan = plan_import(&store, &roster.roster, &text).unwrap();
        apply_import(&store, &mut roster, &plan, ImportChoice::New).unwrap();
        let again = plan_import(&store, &roster.roster, &text).unwrap();
        assert!(again.existing.is_some());
        assert!(again.identical());
        assert!(again.added.is_empty());
    }

    #[test]
    fn a_different_copy_can_replace_or_be_kept_alongside() {
        let (_dir, store) = store();
        let mut roster = receiver(&store);
        let (sent, text) = sent();
        let plan = plan_import(&store, &roster.roster, &text).unwrap();
        apply_import(&store, &mut roster, &plan, ImportChoice::New).unwrap();
        // Change the local copy: now the file differs from it.
        let mut local = store.load_game(sent.id).unwrap().value;
        local.rounds.clear();
        store.save_game_overwrite(&local).unwrap();

        let plan = plan_import(&store, &roster.roster, &text).unwrap();
        assert!(plan.existing.is_some() && !plan.identical());

        let kept = apply_import(&store, &mut roster, &plan, ImportChoice::KeepBoth).unwrap();
        assert_ne!(kept.id, sent.id);
        assert_eq!(store.load_game(sent.id).unwrap().value.rounds.len(), 0);
        assert_eq!(store.load_game(kept.id).unwrap().value.rounds.len(), 1);

        apply_import(&store, &mut roster, &plan, ImportChoice::Replace).unwrap();
        assert_eq!(store.load_game(sent.id).unwrap().value.rounds.len(), 1);
    }

    #[test]
    fn a_roster_changed_after_planning_still_gets_saved_players() {
        let (_dir, store) = store();
        let mut roster = receiver(&store);
        let (_, text) = sent();
        let plan = plan_import(&store, &roster.roster, &text).unwrap();
        // Someone adds Jason elsewhere before we apply.
        let (mut elsewhere, _) = RosterSession::load(&store).unwrap();
        let jason = elsewhere.find_or_add(&store, "Jason").unwrap();

        let imported = apply_import(&store, &mut roster, &plan, ImportChoice::New).unwrap();
        assert_eq!(imported.added, ["Pat", "Lee"]);
        let saved = store.load_game(imported.id).unwrap().value;
        assert_eq!(saved.teams[0].players[1], jason);
        let (on_disk, _) = RosterSession::load(&store).unwrap();
        for id in saved.teams.iter().flat_map(|t| &t.players) {
            assert!(on_disk.roster.get(*id).is_some(), "{id} saved");
        }
    }

    #[test]
    fn bad_files_are_refused_with_a_message() {
        let (_dir, store) = store();
        let error = plan_import(&store, &Roster::default(), "hello").unwrap_err();
        assert_eq!(error, "This isn't a Hand, Knee & Foot game file.");
    }

    #[test]
    fn messages() {
        assert_eq!(imported_message("A vs B", 0), "Imported A vs B.");
        assert_eq!(imported_message("A vs B", 1), "Imported A vs B (1 new player).");
        assert_eq!(imported_message("A vs B", 2), "Imported A vs B (2 new players).");
    }
}
```

Add `pub mod import;` to `crates/hkf-app/src/lib.rs` after `pub mod history;`, and add `import` to the re-export line in `apps/dioxus/src/model/mod.rs`.

- [ ] **Step 2: Run.** `cargo test -p hkf-app import` → 6 PASS.

- [ ] **Step 3: Commit.**

```bash
git add crates/hkf-app/src/import.rs crates/hkf-app/src/lib.rs apps/dioxus/src/model/mod.rs
git commit -m "feat(app): plan and apply a game import (new, replace, keep both)"
```

---

### Task 6: Routes know their game, and the file opener queue

**Files:**
- Modify: `apps/dioxus/src/routes.rs` (append an `impl Route` and tests)
- Create: `apps/dioxus/src/opener.rs`
- Modify: `apps/dioxus/src/lib.rs` (add `pub mod opener;` after `pub mod model;`)

- [ ] **Step 1: Write the failing tests.** Append to `apps/dioxus/src/routes.rs`:

```rust
impl Route {
    /// The game this screen shows, if any (Export Game works on these).
    pub fn game_id(&self) -> Option<GameId> {
        match self {
            Route::Scoreboard { id }
            | Route::ScoreRound { id, .. }
            | Route::RoundSummary { id, .. } => Some(*id),
            _ => None,
        }
    }

    /// Screens with unsaved edits and their own Cancel.
    pub fn is_editing(&self) -> bool {
        matches!(self, Route::ScoreRound { .. } | Route::RuleEditor { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_screens_know_their_game() {
        let id = GameId::new();
        assert_eq!(Route::Scoreboard { id }.game_id(), Some(id));
        assert_eq!(Route::ScoreRound { id, index: 2 }.game_id(), Some(id));
        assert_eq!(Route::RoundSummary { id, index: 0 }.game_id(), Some(id));
        assert_eq!(Route::Home {}.game_id(), None);
        assert_eq!(Route::History {}.game_id(), None);
    }
}
```

Then use it in `apps/dioxus/src/app.rs` `Shell`: replace

```rust
    let editing = matches!(
        use_route::<Route>(),
        Route::ScoreRound { .. } | Route::RuleEditor { .. }
    );
```

with

```rust
    let editing = use_route::<Route>().is_editing();
```

Create `apps/dioxus/src/opener.rs`:

```rust
//! Game files to import that arrive from outside the UI: double-clicked in
//! Finder (tao's `Event::Opened`) or named on the command line (spec
//! 2026-12-05 §5.5). They can arrive before the UI is up, so they wait here
//! until the UI connects a sink, which then gets them in order.

use std::path::PathBuf;
use std::sync::Mutex;

type Sink = Box<dyn FnMut(PathBuf) + Send>;

#[derive(Default)]
pub struct Opener {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    queue: Vec<PathBuf>,
    sink: Option<Sink>,
}

impl Opener {
    pub fn open(&self, path: PathBuf) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match inner.sink.as_mut() {
            Some(sink) => sink(path),
            None => inner.queue.push(path),
        }
    }

    /// Hand everything queued to `sink`, then send new paths straight to it.
    pub fn connect(&self, mut sink: Sink) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for path in inner.queue.drain(..) {
            sink(path);
        }
        inner.sink = Some(sink);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn paths_wait_until_connected_then_flow_in_order() {
        let opener = Opener::default();
        opener.open("a.hkf".into());
        opener.open("b.hkf".into());
        let got = Arc::new(Mutex::new(Vec::new()));
        let sink = got.clone();
        opener.connect(Box::new(move |p| sink.lock().unwrap().push(p)));
        opener.open("c.hkf".into());
        let got: Vec<PathBuf> = got.lock().unwrap().clone();
        assert_eq!(got, ["a.hkf", "b.hkf", "c.hkf"].map(PathBuf::from));
    }
}
```

Add `pub mod opener;` to `apps/dioxus/src/lib.rs` after `pub mod model;`.

- [ ] **Step 2: Run.** `cargo test -p hkf-dioxus game_screens_know_their_game` and `cargo test -p hkf-dioxus paths_wait` → 1 PASS each; `cargo test -p hkf-dioxus` all PASS.

- [ ] **Step 3: Commit.**

```bash
git add apps/dioxus/src/routes.rs apps/dioxus/src/app.rs apps/dioxus/src/opener.rs apps/dioxus/src/lib.rs
git commit -m "feat(dioxus): routes know their game; a queue for files opened from outside"
```

---

### Task 7: Import prompt and the export/import glue

**Files:**
- Modify: `apps/dioxus/src/state.rs` (new fields)
- Modify: `apps/dioxus/src/screens/scoreboard.rs` (remount after an import)
- Create: `apps/dioxus/src/exchange.rs`
- Create: `apps/dioxus/src/components/import_prompt.rs`
- Modify: `apps/dioxus/src/components/mod.rs` (add `pub mod import_prompt;`)
- Modify: `apps/dioxus/src/lib.rs` (add `pub mod exchange;` after `pub mod components;`)
- Modify: `apps/dioxus/src/app.rs` (render the prompt and the file bridge)
- Modify: `shared/theme/base.css` (`.compare`)

- [ ] **Step 1: State.** In `apps/dioxus/src/state.rs` add the import `use crate::model::import::ImportPlan;` and these fields (after `toasts`):

```rust
    /// An import waiting for "Replace yours / Keep both / Cancel".
    pub pending_import: Signal<Option<ImportPlan>>,
    /// Bumped by every import, so an open Scoreboard reloads (see Step 1b).
    pub imports: Signal<u64>,
```

and in `AppState::load`'s struct literal: `pending_import: Signal::new(None),` and `imports: Signal::new(0),`.

- [ ] **Step 1b: Scoreboard reloads after an import.** `use_game` loads a game once per mounted screen, and the router doesn't remount `Scoreboard` when only its `id` changes. So without this, importing game B while game A's scoreboard is open would show A under B's URL, and "Replace yours" on the open game would keep showing the old rounds. In `apps/dioxus/src/screens/scoreboard.rs`, rename the existing component `Scoreboard` to `ScoreboardScreen` (and make it private: `fn ScoreboardScreen`), then add above it:

```rust
/// Remounts the screen for another game or after an import: `use_game`
/// loads once per mounted screen. The key must be on a child in a list:
/// Dioxus compares keys only between list siblings, never on a component's
/// root node, so don't "simplify" the `for` away.
#[component]
pub fn Scoreboard(id: GameId) -> Element {
    let imports = use_app().imports;
    let key = format!("{id}-{imports}");
    rsx! {
        for key in std::iter::once(key) {
            ScoreboardScreen { key: "{key}", id }
        }
    }
}
```

`cargo test -p hkf-dioxus` must still pass unchanged (routes and every existing scoreboard test go through the wrapper). SSR tests render once, so the remount itself is checked by hand in Task 8 Step 3 and smoke test 21.

- [ ] **Step 2: Write the prompt with a failing render test.** Create `apps/dioxus/src/components/import_prompt.rs`:

```rust
//! "This game is already here": replace the local copy, keep both, or cancel
//! (spec 2026-12-05 §5.4).

use dioxus::prelude::*;

use crate::model::import::{CopySummary, ImportChoice, ImportPlan, summary};

/// Shown while `AppState::pending_import` holds a plan; `on_choice` gets
/// `None` for Cancel.
#[component]
pub fn ImportPrompt(plan: ImportPlan, on_choice: EventHandler<Option<ImportChoice>>) -> Element {
    let Some(existing) = plan.existing.as_ref() else {
        return rsx! {};
    };
    let yours = summary(existing);
    let theirs = summary(&plan.game);
    let title = plan.title();
    let status = |c: &CopySummary| if c.finished { "Finished" } else { "In progress" };
    rsx! {
        div { class: "backdrop",
            div { class: "card dialog", role: "alertdialog", "aria-modal": "true",
                h3 { "This game is already here" }
                p { class: "muted", "You have a copy of {title}, and the file has a different one." }
                table { class: "compare",
                    thead {
                        tr { th {} th { "Yours" } th { "In the file" } }
                    }
                    tbody {
                        tr { th { "Rounds played" } td { "{yours.rounds}" } td { "{theirs.rounds}" } }
                        tr { th { "Last updated" } td { "{yours.updated}" } td { "{theirs.updated}" } }
                        tr { th { "Status" } td { {status(&yours)} } td { {status(&theirs)} } }
                    }
                }
                div { class: "row",
                    button { class: "ghost", onclick: move |_| on_choice.call(None), "Cancel" }
                    button { onclick: move |_| on_choice.call(Some(ImportChoice::KeepBoth)), "Keep both" }
                    button {
                        class: "primary",
                        onmounted: move |e| async move {
                            let _ = e.set_focus(true).await;
                        },
                        onclick: move |_| on_choice.call(Some(ImportChoice::Replace)),
                        "Replace yours"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use dioxus::prelude::*;
    use hkf_core::exchange::GameExport;
    use hkf_core::game::{Game, Team};
    use hkf_core::ids::PlayerId;
    use hkf_core::presets::hand_and_foot;

    use super::*;

    fn root() -> Element {
        let teams = vec![
            Team::new("Kim & Jason", vec![PlayerId::new()]),
            Team::new("Pat & Lee", vec![PlayerId::new()]),
        ];
        let game = Game::new(hand_and_foot(), teams, Utc::now()).unwrap();
        let mut theirs = game.clone();
        theirs.finished_at = Some(Utc::now());
        let plan = ImportPlan {
            export: GameExport { game: theirs.clone(), players: Vec::new() },
            game: theirs,
            added: Vec::new(),
            existing: Some(game),
        };
        rsx! { ImportPrompt { plan, on_choice: |_| {} } }
    }

    #[test]
    fn the_prompt_compares_both_copies() {
        let html = crate::testing::render(root).replace("&#38;", "&");
        assert!(html.contains("This game is already here"), "{html}");
        assert!(html.contains("You have a copy of Kim & Jason vs Pat & Lee"), "{html}");
        assert!(html.contains("In progress"), "{html}");
        assert!(html.contains("Finished"), "{html}");
        for label in ["Cancel", "Keep both", "Replace yours"] {
            assert!(html.contains(label), "{label}: {html}");
        }
    }
}
```

Add `pub mod import_prompt;` to `apps/dioxus/src/components/mod.rs`.

Run: `cargo test -p hkf-dioxus the_prompt_compares` → PASS.

- [ ] **Step 3: The glue.** Create `apps/dioxus/src/exchange.rs`:

```rust
//! Export and import of `.hkf` game files: dialogs, file reads and writes,
//! and toasts around `hkf_app::import` (spec 2026-12-05 §5.4).

use std::path::Path;

use chrono::Local;
use dioxus::prelude::*;
use hkf_core::exchange::{FILE_EXTENSION, export_file_name, export_game};
use hkf_core::ids::GameId;

use crate::model::import::{ImportChoice, ImportPlan, apply_import, imported_message, plan_import};
use crate::routes::Route;
use crate::state::AppState;

const FILTER_NAME: &str = "Hand, Knee & Foot game";

/// File › Export Game…: save the game as it is on disk.
pub async fn export(mut app: AppState, id: GameId) {
    let store = app.store();
    let game = match store.load_game(id) {
        Ok(loaded) => loaded.value,
        Err(e) => return app.error(format!("Couldn't export the game: {e}")),
    };
    let text = match export_game(&game, &app.roster.peek().roster) {
        Ok(text) => text,
        Err(e) => return app.error(format!("Couldn't export the game: {e}")),
    };
    let name = export_file_name(&game, game.created_at.with_timezone(&Local).date_naive());
    let target = rfd::AsyncFileDialog::new()
        .set_title("Export game")
        .set_file_name(&name)
        .add_filter(FILTER_NAME, &[FILE_EXTENSION])
        .save_file()
        .await;
    let Some(target) = target else { return };
    let file = target.file_name();
    match std::fs::write(target.path(), text) {
        Ok(()) => app.info(format!("Exported {file}, ready to attach to an email.")),
        Err(e) => app.error(format!("Couldn't save {file}: {e}")),
    }
}

/// File › Import Game…
pub async fn pick_and_import(app: AppState, nav: Navigator) {
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Import game")
        .add_filter(FILTER_NAME, &[FILE_EXTENSION])
        .pick_file()
        .await;
    if let Some(file) = picked {
        import_file(app, nav, file.path());
    }
}

/// Import from a path (the dialog, a double-click, or the command line).
pub fn import_file(mut app: AppState, nav: Navigator, path: &Path) {
    let name = path
        .file_name()
        .map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    if dioxus::router::router().current::<Route>().is_editing() {
        return app.error(format!(
            "Finish or cancel what you're editing, then import {name} again."
        ));
    }
    if app.pending_import.peek().is_some() {
        return app.error("Answer the import that's open first.");
    }
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) => return app.error(format!("Couldn't read {name}: {e}")),
    };
    let plan = match plan_import(&app.store(), &app.roster.peek().roster, &text) {
        Ok(plan) => plan,
        Err(message) => return app.error(message),
    };
    if plan.identical() {
        app.imports += 1;
        nav.push(Route::Scoreboard { id: plan.game.id });
        app.info("Already up to date.");
    } else if plan.existing.is_some() {
        app.pending_import.set(Some(plan));
    } else {
        finish_import(app, nav, &plan, ImportChoice::New);
    }
}

/// Save the import and open the game.
pub fn finish_import(mut app: AppState, nav: Navigator, plan: &ImportPlan, choice: ImportChoice) {
    let store = app.store();
    let mut roster = app.roster.peek().clone();
    let result = apply_import(&store, &mut roster, plan, choice);
    // Even a failed import may have saved new players: keep what's on disk.
    app.roster.set(roster);
    match result {
        Ok(imported) => {
            app.imports += 1;
            nav.push(Route::Scoreboard { id: imported.id });
            app.info(imported_message(&plan.title(), imported.added.len()));
        }
        Err(message) => app.error(message),
    }
}
```

Add `pub mod exchange;` to `apps/dioxus/src/lib.rs` after `pub mod components;`.

- [ ] **Step 4: Render the prompt and connect the opener in `Shell`.** In `apps/dioxus/src/app.rs`:

Add imports:

```rust
use std::path::PathBuf;

use dioxus::desktop::DesktopContext;

use crate::components::import_prompt::ImportPrompt;
use crate::exchange;
use crate::opener::Opener;
```

In `Shell`, after `let editing = ...;` add:

```rust
    // Only in a real window: SSR tests have neither.
    let desktop = try_use_context::<DesktopContext>().is_some();
    let opener = try_use_context::<Arc<Opener>>();
    let pending = app.pending_import.read().clone();
    let nav = use_navigator();
```

Inside `div { class: "app", ... }`, after `Toasts {}`, add:

```rust
            if let Some(plan) = pending {
                ImportPrompt {
                    plan: plan.clone(),
                    on_choice: move |choice| {
                        let mut app = app;
                        app.pending_import.set(None);
                        if let Some(choice) = choice {
                            exchange::finish_import(app, nav, &plan, choice);
                        }
                    },
                }
            }
            if let Some(opener) = opener {
                OpenFiles { opener }
            }
            if desktop {
                crate::menu::MenuBridge {}
            }
```

(`crate::menu` arrives in Task 8. Until then leave the `if desktop { ... }` block out and add it in Task 8; drop the `desktop` line too if clippy flags it unused.)

Add the component at the end of `app.rs` (before `#[cfg(test)]`):

```rust
/// Feeds files opened from outside (Finder, command line) into Import.
#[component]
fn OpenFiles(opener: Arc<Opener>) -> Element {
    let app = use_app();
    let nav = use_navigator();
    let files = use_coroutine(move |mut rx: UnboundedReceiver<PathBuf>| async move {
        while let Ok(path) = rx.recv().await {
            exchange::import_file(app, nav, &path);
        }
    });
    use_hook(move || {
        let tx = files.tx();
        opener.connect(Box::new(move |path| {
            let _ = tx.unbounded_send(path);
        }));
    });
    rsx! {}
}
```

`Arc<Opener>` as a prop needs `PartialEq`: add to `opener.rs`

```rust
impl PartialEq for Opener {
    /// One opener per app: compare by address.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}
```

- [ ] **Step 5: CSS.** In `shared/theme/base.css` after the `.dialog` rule (line ~392) add:

```css
.compare { border-collapse: collapse; margin-block: var(--space-3); }
.compare th, .compare td { padding: var(--space-1) var(--space-4) var(--space-1) 0; text-align: left; }
.compare thead th { color: var(--text-muted); font-weight: 600; }
.compare tbody th { color: var(--text-muted); font-weight: 400; }
```

- [ ] **Step 6: Run everything.** `cargo test -p hkf-dioxus` → all PASS; clippy clean.

- [ ] **Step 7: Commit.**

```bash
git add apps/dioxus/src/state.rs apps/dioxus/src/screens/scoreboard.rs apps/dioxus/src/exchange.rs apps/dioxus/src/components/import_prompt.rs apps/dioxus/src/components/mod.rs apps/dioxus/src/lib.rs apps/dioxus/src/app.rs apps/dioxus/src/opener.rs shared/theme/base.css
git commit -m "feat(dioxus): import games from files, asking before replacing a copy"
```

---

### Task 8: Menus

**Files:**
- Create: `apps/dioxus/src/menu.rs`
- Modify: `apps/dioxus/src/lib.rs` (add `pub mod menu;` after `pub mod exchange;`)
- Modify: `apps/dioxus/src/app.rs` (the `if desktop { crate::menu::MenuBridge {} }` block from Task 7)
- Modify: `apps/dioxus/src/main.rs`

- [ ] **Step 1: Write `menu.rs` with the layout tests.**

```rust
//! The menu bar (spec 2026-12-05 §4): the layout per platform as plain data
//! (tested), built into a `muda` menu at launch, and `MenuBridge`, which
//! turns menu clicks into app actions.

use std::cell::RefCell;

use dioxus::desktop::muda::{self, AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use dioxus::desktop::use_muda_event_handler;
use dioxus::prelude::*;

use crate::exchange;
use crate::routes::Route;
use crate::state::use_app;

pub const APP_NAME: &str = "Hand, Knee & Foot";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Platform::Mac
        } else if cfg!(target_os = "windows") {
            Platform::Windows
        } else {
            Platform::Linux
        }
    }
}

/// The app's own menu actions; muda reports them by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Import,
    Export,
    Settings,
    /// Linux only: muda has no predefined Quit there.
    Quit,
}

impl Action {
    pub const ALL: [Action; 4] = [Action::Import, Action::Export, Action::Settings, Action::Quit];

    pub fn id(self) -> &'static str {
        match self {
            Action::Import => "hkf-import",
            Action::Export => "hkf-export",
            Action::Settings => "hkf-settings",
            Action::Quit => "hkf-quit",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }
}

/// System items muda provides (they work without our code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standard {
    About,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    CloseWindow,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    Zoom,
    Fullscreen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Action {
        action: Action,
        label: &'static str,
        /// muda accelerator syntax, e.g. "CmdOrCtrl+E".
        shortcut: Option<&'static str>,
    },
    /// `label` overrides muda's default text.
    Standard(Standard, Option<&'static str>),
    Separator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    pub entries: Vec<Entry>,
}

fn action(action: Action, label: &'static str, shortcut: &'static str) -> Entry {
    Entry::Action {
        action,
        label,
        shortcut: Some(shortcut),
    }
}

fn standard_entry(item: Standard) -> Entry {
    Entry::Standard(item, None)
}

pub fn layout(platform: Platform) -> Vec<Section> {
    use Standard::*;
    let import = action(Action::Import, "Import Game…", "CmdOrCtrl+O");
    let export = action(Action::Export, "Export Game…", "CmdOrCtrl+E");
    let settings = action(Action::Settings, "Settings…", "CmdOrCtrl+Comma");
    let help = Section {
        title: "Help",
        entries: vec![Entry::Standard(About, Some("About Hand, Knee & Foot"))],
    };
    match platform {
        Platform::Mac => vec![
            Section {
                title: APP_NAME,
                entries: vec![
                    standard_entry(About),
                    Entry::Separator,
                    settings,
                    Entry::Separator,
                    standard_entry(Hide),
                    standard_entry(HideOthers),
                    standard_entry(ShowAll),
                    Entry::Separator,
                    standard_entry(Quit),
                ],
            },
            Section {
                title: "File",
                entries: vec![import, export, Entry::Separator, standard_entry(CloseWindow)],
            },
            Section {
                title: "Edit",
                entries: vec![
                    standard_entry(Undo),
                    standard_entry(Redo),
                    Entry::Separator,
                    standard_entry(Cut),
                    standard_entry(Copy),
                    standard_entry(Paste),
                    standard_entry(SelectAll),
                ],
            },
            Section {
                title: "Window",
                entries: vec![standard_entry(Minimize), standard_entry(Zoom), standard_entry(Fullscreen)],
            },
        ],
        Platform::Windows => vec![
            Section {
                title: "File",
                entries: vec![
                    import,
                    export,
                    Entry::Separator,
                    settings,
                    Entry::Separator,
                    Entry::Standard(Quit, Some("Exit")),
                ],
            },
            help,
        ],
        Platform::Linux => vec![
            Section {
                title: "File",
                entries: vec![
                    import,
                    export,
                    Entry::Separator,
                    settings,
                    Entry::Separator,
                    action(Action::Quit, "Quit", "CmdOrCtrl+Q"),
                ],
            },
            help,
        ],
    }
}

thread_local! {
    /// The Export item, to grey it out away from game screens. Menus live on
    /// the main thread, where the UI runs too.
    static EXPORT_ITEM: RefCell<Option<MenuItem>> = const { RefCell::new(None) };
}

pub fn set_export_enabled(enabled: bool) {
    EXPORT_ITEM.with(|item| {
        if let Some(item) = item.borrow().as_ref() {
            item.set_enabled(enabled);
        }
    });
}

/// The muda menu for this platform. Call on the main thread, before launch.
pub fn build() -> Menu {
    let menu = Menu::new();
    for section in layout(Platform::current()) {
        let submenu = Submenu::new(section.title, true);
        for entry in &section.entries {
            let result = match entry {
                Entry::Action {
                    action,
                    label,
                    shortcut,
                } => {
                    let accelerator = shortcut.and_then(|s| s.parse().ok());
                    let enabled = *action != Action::Export;
                    let item = MenuItem::with_id(action.id(), label, enabled, accelerator);
                    if *action == Action::Export {
                        EXPORT_ITEM.with(|slot| *slot.borrow_mut() = Some(item.clone()));
                    }
                    submenu.append(&item)
                }
                Entry::Standard(item, label) => submenu.append(&standard(*item, *label)),
                Entry::Separator => submenu.append(&PredefinedMenuItem::separator()),
            };
            result.expect("menu item");
        }
        #[cfg(target_os = "macos")]
        if section.title == "Window" {
            submenu.set_as_windows_menu_for_nsapp();
        }
        menu.append(&submenu).expect("menu");
    }
    menu
}

fn standard(item: Standard, label: Option<&str>) -> PredefinedMenuItem {
    match item {
        Standard::About => PredefinedMenuItem::about(label, Some(about())),
        Standard::Hide => PredefinedMenuItem::hide(label),
        Standard::HideOthers => PredefinedMenuItem::hide_others(label),
        Standard::ShowAll => PredefinedMenuItem::show_all(label),
        Standard::Quit => PredefinedMenuItem::quit(label),
        Standard::CloseWindow => PredefinedMenuItem::close_window(label),
        Standard::Undo => PredefinedMenuItem::undo(label),
        Standard::Redo => PredefinedMenuItem::redo(label),
        Standard::Cut => PredefinedMenuItem::cut(label),
        Standard::Copy => PredefinedMenuItem::copy(label),
        Standard::Paste => PredefinedMenuItem::paste(label),
        Standard::SelectAll => PredefinedMenuItem::select_all(label),
        Standard::Minimize => PredefinedMenuItem::minimize(label),
        Standard::Zoom => PredefinedMenuItem::maximize(label),
        Standard::Fullscreen => PredefinedMenuItem::fullscreen(label),
    }
}

fn about() -> AboutMetadata {
    AboutMetadata {
        name: Some(APP_NAME.into()),
        version: Some(env!("CARGO_PKG_VERSION").into()),
        comments: Some("A scorer for Hand & Foot and Hand, Knee & Foot.".into()),
        ..Default::default()
    }
}

/// Menu clicks → app actions, and Export enabled only on game screens.
/// Rendered only in a real window.
#[component]
pub fn MenuBridge() -> Element {
    let app = use_app();
    let nav = use_navigator();
    set_export_enabled(use_route::<Route>().game_id().is_some());
    use_muda_event_handler(move |event: &muda::MenuEvent| {
        match Action::from_id(event.id().0.as_str()) {
            Some(Action::Import) => {
                spawn(exchange::pick_and_import(app, nav));
            }
            Some(Action::Export) => {
                if let Some(id) = dioxus::router::router().current::<Route>().game_id() {
                    spawn(exchange::export(app, id));
                }
            }
            // Like the hidden nav: leaving an editing screen would drop its edits.
            Some(Action::Settings) => {
                if !dioxus::router::router().current::<Route>().is_editing() {
                    nav.push(Route::Settings {});
                }
            }
            Some(Action::Quit) => dioxus::desktop::window().close(),
            None => {}
        }
    });
    rsx! {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcuts(platform: Platform) -> Vec<(Action, &'static str)> {
        layout(platform)
            .into_iter()
            .flat_map(|s| s.entries)
            .filter_map(|e| match e {
                Entry::Action {
                    action,
                    shortcut: Some(s),
                    ..
                } => Some((action, s)),
                _ => None,
            })
            .collect()
    }

    fn titles(platform: Platform) -> Vec<&'static str> {
        layout(platform).into_iter().map(|s| s.title).collect()
    }

    #[test]
    fn mac_has_the_app_file_edit_and_window_menus() {
        assert_eq!(titles(Platform::Mac), [APP_NAME, "File", "Edit", "Window"]);
        assert_eq!(
            shortcuts(Platform::Mac),
            [
                (Action::Settings, "CmdOrCtrl+Comma"),
                (Action::Import, "CmdOrCtrl+O"),
                (Action::Export, "CmdOrCtrl+E"),
            ]
        );
        let edit = &layout(Platform::Mac)[2];
        assert!(edit.entries.contains(&Entry::Standard(Standard::Paste, None)));
    }

    #[test]
    fn windows_and_linux_have_file_and_help_and_no_edit_menu() {
        for platform in [Platform::Windows, Platform::Linux] {
            assert_eq!(titles(platform), ["File", "Help"], "{platform:?}");
        }
        assert!(
            layout(Platform::Windows)[0]
                .entries
                .contains(&Entry::Standard(Standard::Quit, Some("Exit")))
        );
        assert!(shortcuts(Platform::Linux).contains(&(Action::Quit, "CmdOrCtrl+Q")));
    }

    #[test]
    fn every_shortcut_parses_and_every_action_round_trips() {
        for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
            for (_, shortcut) in shortcuts(platform) {
                assert!(
                    shortcut.parse::<muda::accelerator::Accelerator>().is_ok(),
                    "{shortcut}"
                );
            }
        }
        for action in Action::ALL {
            assert_eq!(Action::from_id(action.id()), Some(action));
        }
    }
}
```

Add `pub mod menu;` to `apps/dioxus/src/lib.rs` after `pub mod exchange;`, and add the `if desktop { crate::menu::MenuBridge {} }` block to `Shell` (Task 7, Step 4).

Run: `cargo test -p hkf-dioxus menu` → 3 PASS. (Parsing an `Accelerator` is plain string work and is safe in tests; creating `MenuItem`s is not.)

- [ ] **Step 2: Wire it in `main.rs`.** Replace `apps/dioxus/src/main.rs` with:

```rust
//! `hand-knee-foot [--reset-theme] [<game>.hkf ...]`
//!
//! `HKF_DATA_DIR=<folder>` uses that folder instead of the OS data folder
//! (for trying things out without touching real games). `.hkf` paths are
//! imported once the window is up.

use std::path::PathBuf;
use std::sync::Arc;

use dioxus::desktop::tao::event::Event;
use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use hkf_core::store::Store;
use hkf_dioxus::app::App;
use hkf_dioxus::menu;
use hkf_dioxus::opener::Opener;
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
    let opener = Arc::new(Opener::default());
    for arg in std::env::args().skip(1).filter(|a| a.ends_with(".hkf")) {
        opener.open(PathBuf::from(arg));
    }

    let window = WindowBuilder::new()
        .with_title("Hand, Knee & Foot")
        .with_inner_size(LogicalSize::new(1180.0, 820.0))
        .with_min_inner_size(LogicalSize::new(768.0, 560.0));
    let from_finder = opener.clone();
    let config = Config::new()
        .with_window(window)
        .with_menu(menu::build())
        .with_background_color((15, 31, 26, 255))
        .with_custom_head(format!(
            r#"<meta http-equiv="Content-Security-Policy" content="{CSP}">"#
        ))
        // macOS: files double-clicked in Finder, before or after launch.
        .with_custom_event_handler(move |event, _| {
            if let Event::Opened { urls } = event {
                for path in urls.iter().filter_map(|u| u.to_file_path().ok()) {
                    from_finder.open(path);
                }
            }
        });

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .with_context(Arc::new(store))
        .with_context(opener)
        .launch(App);
}

/// `--reset-theme`: back to Midnight felt, for a theme that made the app unusable.
fn reset_theme(store: &Store) {
    if let Err(e) = hkf_app::theme::reset_theme(store) {
        eprintln!("hand-knee-foot: couldn't reset the theme: {e}");
    }
}
```

`Opener` must be `Send + Sync` for `with_context`; it is (a `Mutex` around a `Send` sink). If the compiler says `Event::Opened` doesn't exist on Linux or Windows, it does in tao 0.34 on every platform (it just never fires there); check the error text before changing anything.

- [ ] **Step 3: Check it builds and runs.**

Run: `cargo build -p hkf-dioxus && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: success.

Run: `cargo run -p hkf-dioxus --example live_check`
Expected: `LIVE_CHECK ok …` (the example builds its own window without the menu; it proves the shell still renders).

Manual (macOS): `HKF_DATA_DIR=/tmp/hkf-menu cargo run -p hkf-dioxus`. The menu bar shows Hand, Knee & Foot / File / Edit / Window. File › Export Game… is grey on Home and enabled on a game's scoreboard. ⌘, opens Settings (and does nothing while scoring a round). ⌘C/⌘V work in a score field. Export a game, then `cargo run -p hkf-dioxus -- "/path/to/that file.hkf"` with a fresh `HKF_DATA_DIR`: the game opens with a toast saying it was imported.

- [ ] **Step 4: Commit.**

```bash
git add apps/dioxus/src/menu.rs apps/dioxus/src/lib.rs apps/dioxus/src/app.rs apps/dioxus/src/main.rs
git commit -m "feat(dioxus): native menus with Import (⌘O) and Export (⌘E); open .hkf files"
```

---

### Task 9: App icon

**Files:**
- Create: `assets/icon/icon.svg`
- Create: `assets/icon/icon-512.png` (generated, committed as a preview)

- [ ] **Step 1: Write the SVG.**

```svg
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1024" height="1024" viewBox="0 0 1024 1024">
  <!-- Hand, Knee & Foot app icon: three cards fanned on Midnight felt.
       Rendered to AppIcon.icns by scripts/package-macos.sh. No text, so it
       renders the same everywhere. -->
  <defs>
    <radialGradient id="felt" cx="50%" cy="0%" r="110%">
      <stop offset="0" stop-color="#1d4033"/>
      <stop offset="0.45" stop-color="#12281f"/>
      <stop offset="1" stop-color="#0b1612"/>
    </radialGradient>
    <filter id="shadow" x="-20%" y="-20%" width="140%" height="140%">
      <feDropShadow dx="0" dy="14" stdDeviation="16" flood-color="#000" flood-opacity="0.45"/>
    </filter>
    <!-- Suits in a 100×100 box. -->
    <symbol id="heart" viewBox="0 0 100 100">
      <path d="M50 92 C22 68 4 50 4 30 C4 15 15 5 29 5 C39 5 46 11 50 20 C54 11 61 5 71 5 C85 5 96 15 96 30 C96 50 78 68 50 92 Z"/>
    </symbol>
    <symbol id="spade" viewBox="0 0 100 100">
      <path d="M50 4 C78 28 96 46 96 62 C96 76 86 84 73 84 C64 84 57 80 53 73 C54 83 58 91 66 96 L34 96 C42 91 46 83 47 73 C43 80 36 84 27 84 C14 84 4 76 4 62 C4 46 22 28 50 4 Z"/>
    </symbol>
    <symbol id="club" viewBox="0 0 100 100">
      <circle cx="50" cy="27" r="21"/>
      <circle cx="26" cy="58" r="21"/>
      <circle cx="74" cy="58" r="21"/>
      <path d="M45 50 C45 74 40 88 31 96 L69 96 C60 88 55 74 55 50 Z"/>
    </symbol>
    <g id="card">
      <rect x="362" y="300" width="300" height="430" rx="30" fill="#f3efe2" stroke="#d9d2bd" stroke-width="4"/>
    </g>
  </defs>

  <rect x="100" y="100" width="824" height="824" rx="185" fill="url(#felt)"/>
  <rect x="112" y="112" width="800" height="800" rx="173" fill="none" stroke="#d4af37" stroke-opacity="0.75" stroke-width="10"/>

  <g filter="url(#shadow)">
    <g transform="rotate(-16 512 860)">
      <use xlink:href="#card"/>
      <use xlink:href="#spade" x="437" y="440" width="150" height="150" fill="#1b2420"/>
    </g>
    <g transform="rotate(16 512 860)">
      <use xlink:href="#card"/>
      <use xlink:href="#club" x="437" y="440" width="150" height="150" fill="#1b2420"/>
    </g>
    <g>
      <use xlink:href="#card"/>
      <use xlink:href="#heart" x="427" y="430" width="170" height="170" fill="#e5605c"/>
    </g>
  </g>
</svg>
```

- [ ] **Step 2: Render and look at it.** `rsvg-convert` is installed on the user's Mac (Homebrew). If it's missing on the machine you're on, ask before `brew install librsvg`.

```bash
rsvg-convert -w 512 -h 512 assets/icon/icon.svg -o assets/icon/icon-512.png
rsvg-convert -w 32 -h 32 assets/icon/icon.svg -o /tmp/hkf-icon-32.png
rsvg-convert -w 16 -h 16 assets/icon/icon.svg -o /tmp/hkf-icon-16.png
```

Open the three PNGs (Read tool or Quick Look). Check: three cream cards clearly fanned, the red heart readable at 32px, still recognisably "cards on green" at 16px, the gold rim visible but not dominant. Adjust sizes or rotation in the SVG if not, and re-render `icon-512.png`. Show the 512px render to the user before committing.

- [ ] **Step 3: Commit.**

```bash
git add assets/icon/icon.svg assets/icon/icon-512.png
git commit -m "feat: app icon: three cards fanned on Midnight felt"
```

---

### Task 10: Mac bundle and disk image

**Files:**
- Create: `apps/dioxus/macos/Info.plist.in`
- Create: `scripts/package-macos.sh` (executable)

- [ ] **Step 1: The plist template.** Create `apps/dioxus/macos/Info.plist.in` (`&` must be `&amp;` in XML):

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Hand, Knee &amp; Foot</string>
  <key>CFBundleDisplayName</key><string>Hand, Knee &amp; Foot</string>
  <key>CFBundleExecutable</key><string>hand-knee-foot</string>
  <key>CFBundleIdentifier</key><string>@BUNDLE_ID@</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>@VERSION@</string>
  <key>CFBundleVersion</key><string>@VERSION@</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.card-games</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>Hand, Knee &amp; Foot Game</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSHandlerRank</key><string>Owner</string>
      <key>LSItemContentTypes</key><array><string>@BUNDLE_ID@.game</string></array>
    </dict>
  </array>
  <key>UTExportedTypeDeclarations</key>
  <array>
    <dict>
      <key>UTTypeIdentifier</key><string>@BUNDLE_ID@.game</string>
      <key>UTTypeDescription</key><string>Hand, Knee &amp; Foot Game</string>
      <key>UTTypeConformsTo</key><array><string>public.json</string></array>
      <key>UTTypeTagSpecification</key>
      <dict>
        <key>public.filename-extension</key><array><string>hkf</string></array>
      </dict>
    </dict>
  </array>
</dict>
</plist>
```

- [ ] **Step 2: The script.** Create `scripts/package-macos.sh`:

```bash
#!/usr/bin/env bash
# Build "Hand, Knee & Foot.app" (Apple Silicon + Intel) and a drag-to-Applications
# disk image in target/macos/.
#
#   scripts/package-macos.sh
#
# Optional:
#   SIGN_IDENTITY="Developer ID Application: …"  sign with that identity (else ad-hoc)
#   NOTARY_PROFILE=<profile>                      notarize and staple the dmg; the profile
#                                                 comes from `xcrun notarytool store-credentials`
set -euo pipefail
cd "$(dirname "$0")/.."

APP_NAME="Hand, Knee & Foot"
BIN=hand-knee-foot
BUNDLE_ID=org.wordsanddeeds.hand-knee-foot
TARGETS=(aarch64-apple-darwin x86_64-apple-darwin)
OUT=target/macos

die() { echo "package-macos: $*" >&2; exit 1; }

[[ "$(uname)" == Darwin ]] || die "this builds a Mac app; run it on macOS"
for tool in rsvg-convert iconutil lipo hdiutil plutil codesign ditto; do
  command -v "$tool" >/dev/null || {
    [[ $tool == rsvg-convert ]] && die "rsvg-convert not found (brew install librsvg)"
    die "$tool not found (install the Xcode command line tools: xcode-select --install)"
  }
done
installed=$(rustup target list --installed)
for target in "${TARGETS[@]}"; do
  grep -qx "$target" <<<"$installed" || die "Rust target $target missing (rustup target add $target)"
done
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' apps/dioxus/Cargo.toml | head -n 1)
[[ -n $VERSION ]] || die "couldn't read the version from apps/dioxus/Cargo.toml"

echo "==> Building $VERSION for ${TARGETS[*]}"
for target in "${TARGETS[@]}"; do
  cargo build --release --locked -p hkf-dioxus --target "$target"
done

rm -rf "$OUT"
APP="$OUT/$APP_NAME.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create -output "$APP/Contents/MacOS/$BIN" \
  "target/aarch64-apple-darwin/release/$BIN" "target/x86_64-apple-darwin/release/$BIN"

echo "==> Icon"
ICONSET="$OUT/AppIcon.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  rsvg-convert -w "$size" -h "$size" assets/icon/icon.svg -o "$ICONSET/icon_${size}x${size}.png"
  rsvg-convert -w $((size * 2)) -h $((size * 2)) assets/icon/icon.svg -o "$ICONSET/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
rm -rf "$ICONSET"

sed -e "s/@VERSION@/$VERSION/g" -e "s/@BUNDLE_ID@/$BUNDLE_ID/g" \
  apps/dioxus/macos/Info.plist.in >"$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" >/dev/null

echo "==> Signing"
if [[ -n ${SIGN_IDENTITY:-} ]]; then
  codesign --force --options runtime --timestamp -s "$SIGN_IDENTITY" "$APP"
else
  # Apple Silicon won't run unsigned code; ad-hoc is enough for this Mac.
  codesign --force -s - "$APP"
fi
codesign --verify --deep --strict "$APP"

echo "==> Disk image"
DMG="$OUT/Hand-Knee-Foot-$VERSION.dmg"
STAGE="$OUT/dmg"
mkdir -p "$STAGE"
ditto "$APP" "$STAGE/$APP_NAME.app"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "$APP_NAME" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
rm -rf "$STAGE"

if [[ -n ${NOTARY_PROFILE:-} ]]; then
  [[ -n ${SIGN_IDENTITY:-} ]] || die "NOTARY_PROFILE needs SIGN_IDENTITY too"
  echo "==> Notarizing (this can take a few minutes)"
  codesign --force --timestamp -s "$SIGN_IDENTITY" "$DMG"
  xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$DMG"
else
  cat <<'NOTE'
Note: this build isn't notarized. The first time you open it on a Mac, right-click
the app in Applications and choose Open (or run:
  xattr -dr com.apple.quarantine "/Applications/Hand, Knee & Foot.app").
NOTE
fi
echo "Built $DMG"
```

Then `chmod +x scripts/package-macos.sh`.

- [ ] **Step 3: Install the Intel target if missing.** Ask the user before running `rustup target add x86_64-apple-darwin` (a toolchain component, but still an install). Don't run it without a yes.

- [ ] **Step 4: Run and verify.**

```bash
scripts/package-macos.sh
lipo -archs "target/macos/Hand, Knee & Foot.app/Contents/MacOS/hand-knee-foot"   # x86_64 arm64
codesign --verify --deep --strict "target/macos/Hand, Knee & Foot.app" && echo signed-ok
hdiutil attach -nobrowse -readonly target/macos/Hand-Knee-Foot-0.1.0.dmg
ls "/Volumes/Hand, Knee & Foot"   # Applications  Hand, Knee & Foot.app
hdiutil detach "/Volumes/Hand, Knee & Foot"
```

Expected: as in the comments. Also `open "target/macos/Hand, Knee & Foot.app"`: the app starts with the icon in the Dock and the menu bar from Task 8. Then double-click an exported `.hkf` in Finder: the app opens it. (Finder may need `/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "target/macos/Hand, Knee & Foot.app"` before it knows the file type, or install it to /Applications first.)

- [ ] **Step 5: Commit.**

```bash
git add apps/dioxus/macos/Info.plist.in scripts/package-macos.sh
git commit -m "build: package the Mac app as a universal .app in a .dmg"
```

---

### Task 11: Docs

**Files:**
- Modify: `README.md`
- Modify: `docs/smoke-test.md`

- [ ] **Step 1: README.** After the "Run it" section's options list, add:

````markdown
- `hand-knee-foot <file>.hkf` imports a game file when the app starts.

## Package for Mac

<img src="assets/icon/icon-512.png" alt="App icon: three cards on green felt" width="128">

Builds `target/macos/Hand-Knee-Foot-<version>.dmg`: open it and drag the app to Applications.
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
`.hkf` file to attach to an email. The other person opens it with File › Import Game… (⌘O),
or by double-clicking it on a Mac where the app is installed. Players are matched to their
player list by name; anyone missing is added. If they already have the game, they can
replace their copy or keep both.
````

- [ ] **Step 2: Smoke test.** Append to `docs/smoke-test.md`:

```markdown
20. **Menus:** macOS shows Hand, Knee & Foot / File / Edit / Window; Windows and Linux show
    File / Help inside the window. File › Export Game… is greyed out on Home and enabled on a
    game's scoreboard. ⌘, (Ctrl+, elsewhere) opens Settings. Copy and paste work in a score
    field (⌘C/⌘V on macOS, Ctrl+C/Ctrl+V elsewhere). About shows the name and version.
    Linux: Ctrl+Q quits. Windows: File › Exit quits.
21. **Export and import:** on a game's scoreboard, ⌘E saves "Team vs Team – date.hkf". On
    another machine (or with another `HKF_DATA_DIR`), File › Import Game… opens it: the
    scoreboard appears, with a toast naming any players added. Import it again: "Already up
    to date". Score a round there, export, and import back on the first machine: the prompt
    compares both copies; "Replace yours" takes theirs, "Keep both" adds a second game in
    History, "Cancel" changes nothing. Importing while scoring a round is refused with a
    message. A random `.json` file is refused as "isn't a Hand, Knee & Foot game file".
22. **Mac package:** `scripts/package-macos.sh` builds the dmg. Open it, drag the app to
    Applications, right-click → Open the first time. The icon shows in Finder, the Dock and
    ⌘-Tab. Double-clicking a `.hkf` file opens it in the app, whether or not it was already
    running.
```

- [ ] **Step 3: Commit.**

```bash
git add README.md docs/smoke-test.md
git commit -m "docs: Mac packaging, game export/import, and smoke test steps"
```

---

## Done when

- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all --check` pass.
- `scripts/package-macos.sh` produces a universal, ad-hoc-signed `.app` and a `.dmg` that installs and runs.
- Smoke test items 20–22 pass on macOS (Windows/Linux items when those machines are available).

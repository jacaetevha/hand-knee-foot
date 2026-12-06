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
        let text = export_game(&game, &roster).unwrap().replacen(
            r#""schema_version": 1"#,
            r#""schema_version": 99"#,
            1,
        );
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
        assert!(matches!(
            parse_export(&unnamed),
            Err(ExchangeError::Invalid(_))
        ));

        let mut export = parse_export(&text).unwrap();
        export.players.pop();
        let missing = serde_json::to_string(&FileOut {
            schema_version: SCHEMA_VERSION,
            kind: KIND,
            data: &export,
        })
        .unwrap();
        assert!(matches!(
            parse_export(&missing),
            Err(ExchangeError::Invalid(_))
        ));
    }
}

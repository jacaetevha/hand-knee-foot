//! Game files for sending a game to someone else (`.meldfelt`; spec 2026-12-05 §5).
//!
//! ```text
//! {"schema_version": 1, "kind": "meldfelt-game",
//!  "data": {"game": Game, "players": [{"id": .., "name": ..}]}}
//! ```
//! No I/O here: the app reads and writes the files.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::error::ExchangeError;
use crate::game::Game;
use crate::ids::PlayerId;
use crate::roster::{Player, Roster};
use crate::store::SCHEMA_VERSION;

/// File extension of a game file, without the dot.
pub const FILE_EXTENSION: &str = "meldfelt";
const KIND: &str = "meldfelt-game";
/// What files written before the app was renamed to Meldfelt say.
const LEGACY_KIND: &str = "hkf-game";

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
            ExchangeError::Invalid("a player in this game isn't in the player list".to_string())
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

/// Suggested file name: "Kim & Jason vs Pat & Lee – 2026-12-05.meldfelt", without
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

/// Read a game file. Refuses other files, newer versions, and games whose
/// players aren't all named.
pub fn parse_export(text: &str) -> Result<GameExport, ExchangeError> {
    let probe: Probe = serde_json::from_str(text).map_err(|_| ExchangeError::NotAGameFile)?;
    // Old files say "hkf-game"; one renamed to .meldfelt by hand still imports.
    if probe.kind != KIND && probe.kind != LEGACY_KIND {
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
    export
        .game
        .validate_structure()
        .map_err(|e| ExchangeError::Invalid(e.to_string()))?;
    if export.players.iter().any(|p| p.name.trim().is_empty()) {
        return Err(ExchangeError::Invalid("a player has no name".to_string()));
    }
    let mut named = HashSet::new();
    if !export.players.iter().all(|p| named.insert(p.id)) {
        return Err(ExchangeError::Invalid("a player is listed twice".into()));
    }
    let on_teams: HashSet<PlayerId> = export
        .game
        .teams
        .iter()
        .flat_map(|t| t.players.iter().copied())
        .collect();
    if named.iter().any(|id| !on_teams.contains(id)) {
        return Err(ExchangeError::Invalid(
            "the file lists a player who isn't in the game".into(),
        ));
    }
    if on_teams.iter().any(|id| !named.contains(id)) {
        return Err(ExchangeError::Invalid(
            "a player has no name in the file".to_string(),
        ));
    }
    Ok(export)
}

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
            ExchangeError::Invalid("a player has no name in the file".to_string())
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
        assert!(text.contains(r#""kind": "meldfelt-game""#), "{text}");
        let export = parse_export(&text).unwrap();
        assert_eq!(export.game, game);
        let names: Vec<&str> = export.players.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Kim", "Jason", "Pat", "Lee"]);
    }

    #[test]
    fn parse_accepts_the_legacy_kind() {
        let (game, roster) = game_and_roster();
        let text = export_game(&game, &roster).unwrap().replacen(
            r#""kind": "meldfelt-game""#,
            r#""kind": "hkf-game""#,
            1,
        );
        assert_eq!(parse_export(&text).unwrap().game, game);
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
            parse_export(r#"{"schema_version": 1, "kind": "meldfelt-theme", "data": {}}"#),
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
        assert_eq!(
            adopted.game.teams[1].players[0], pat,
            "archived Pat is reused"
        );
        assert!(
            adopted.roster.get(pat).unwrap().archived,
            "and stays archived"
        );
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

    #[test]
    fn file_name_is_the_teams_and_date_without_unsafe_characters() {
        let (mut game, _) = game_and_roster();
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        assert_eq!(
            export_file_name(&game, date),
            "Kim & Jason vs Pat & Lee – 2026-12-05.meldfelt"
        );
        game.teams[0].name = "A/B: \"C\"".into();
        game.teams[1].name = "D|E?".into();
        assert_eq!(
            export_file_name(&game, date),
            "AB C vs DE – 2026-12-05.meldfelt"
        );
    }

    fn with_data(export: &GameExport) -> String {
        serde_json::to_string(&FileOut {
            schema_version: SCHEMA_VERSION,
            kind: KIND,
            data: export,
        })
        .unwrap()
    }

    #[test]
    fn parse_refuses_stray_and_repeated_players() {
        let mut export = sent();
        export.players.push(ExportedPlayer {
            id: PlayerId::new(),
            name: "Stray".into(),
        });
        let err = parse_export(&with_data(&export)).unwrap_err();
        assert!(matches!(err, ExchangeError::Invalid(_)), "{err:?}");

        let mut export = sent();
        export.players.push(export.players[0].clone());
        let err = parse_export(&with_data(&export)).unwrap_err();
        assert!(matches!(err, ExchangeError::Invalid(_)), "{err:?}");
    }

    #[test]
    fn parse_refuses_a_broken_game_structure() {
        let mut export = sent();
        export.game.teams.pop();
        assert!(matches!(
            parse_export(&with_data(&export)),
            Err(ExchangeError::Invalid(_))
        ));

        let mut export = sent();
        let shared = export.game.teams[0].players[0];
        export.game.teams[1].players[0] = shared;
        assert!(matches!(
            parse_export(&with_data(&export)),
            Err(ExchangeError::Invalid(_))
        ));
    }

    #[test]
    fn error_messages_do_not_show_ids() {
        let (game, _) = game_and_roster();
        let err = export_game(&game, &Roster::default()).unwrap_err();
        let id = game.teams[0].players[0].to_string();
        assert!(!err.to_string().contains(&id), "{err}");
    }
}

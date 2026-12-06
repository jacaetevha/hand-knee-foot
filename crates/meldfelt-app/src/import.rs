//! Importing a `.hkf` game file (spec 2026-12-05 §5.3): plan, show the plan
//! when the game is already here, then apply the user's choice.

use chrono::{Local, Utc};
use meldfelt_core::error::{ExchangeError, StoreError};
use meldfelt_core::exchange::{GameExport, adopt_players, parse_export};
use meldfelt_core::game::Game;
use meldfelt_core::ids::GameId;
use meldfelt_core::roster::Roster;
use meldfelt_core::store::Store;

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
            store
                .save_game_overwrite(&game)
                .map_err(|e| e.to_string())?;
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
    use meldfelt_core::exchange::export_game;
    use meldfelt_core::game::Team;
    use meldfelt_core::ids::PlayerId;
    use meldfelt_core::presets::hand_and_foot;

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
            .map(meldfelt_core::scoring::RoundEntry::empty)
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
        assert!(
            store.list_games().unwrap().items.is_empty(),
            "planning saves nothing"
        );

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
        assert_eq!(
            imported_message("A vs B", 1),
            "Imported A vs B (1 new player)."
        );
        assert_eq!(
            imported_message("A vs B", 2),
            "Imported A vs B (2 new players)."
        );
    }
}

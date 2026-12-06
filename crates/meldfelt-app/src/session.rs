//! A game being played or viewed, with the revision it was loaded at
//! (spec §9: caller-held revisions). All changes go through `update`, which
//! saves before it accepts the change, so the screen never shows unsaved state.

use chrono::Utc;
use meldfelt_core::error::{GameError, StoreError};
use meldfelt_core::game::Game;
use meldfelt_core::ids::GameId;
use meldfelt_core::roster::Roster;
use meldfelt_core::store::{Revision, Store};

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
    entries: Vec<meldfelt_core::scoring::RoundEntry>,
) -> Result<(), GameError> {
    game.record_round(entries, Utc::now())
}

/// "Jason & Kim" style list of a team's players, by roster name.
pub fn player_names(roster: &Roster, players: &[meldfelt_core::ids::PlayerId]) -> String {
    let names: Vec<&str> = players
        .iter()
        .filter_map(|id| roster.get(*id).map(|p| p.name.as_str()))
        .collect();
    names.join(" & ")
}

/// What to call a team everywhere: its name, or (for a blank name, e.g.
/// from a game saved by another app) its players, or "Team".
pub fn team_label(team: &meldfelt_core::game::Team, roster: &Roster) -> String {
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
    use meldfelt_core::game::GamePhase;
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
    use meldfelt_core::game::Team;
    use meldfelt_core::ids::PlayerId;
    use meldfelt_core::presets::hand_and_foot;
    use meldfelt_core::scoring::RoundEntry;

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
        let hkf = Game::new(
            meldfelt_core::presets::hand_knee_and_foot(),
            teams,
            Utc::now(),
        )
        .unwrap();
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

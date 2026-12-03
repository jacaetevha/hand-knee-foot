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

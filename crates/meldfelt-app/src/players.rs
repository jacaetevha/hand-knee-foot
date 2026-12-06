//! The roster with its revision. Players can be added from anywhere (spec §6).

use chrono::Utc;
use meldfelt_core::error::StoreError;
use meldfelt_core::ids::PlayerId;
use meldfelt_core::roster::Roster;
use meldfelt_core::store::{Revision, Store};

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
    /// player saved at once.
    pub fn find_or_add(&mut self, store: &Store, name: &str) -> Result<PlayerId, String> {
        self.change(store, |roster| match roster.find_active_by_name(name) {
            Some(player) => Ok(player.id),
            None => roster.add(name, Utc::now()),
        })
    }

    /// Apply `edit` and save. Roster edits (add, rename, archive) merge
    /// cleanly, so if the roster changed elsewhere we reload and apply the
    /// edit again instead of asking. Nothing is written if nothing changed.
    pub fn change<T, E: std::fmt::Display>(
        &mut self,
        store: &Store,
        mut edit: impl FnMut(&mut Roster) -> Result<T, E>,
    ) -> Result<T, String> {
        for _ in 0..3 {
            let mut next = self.roster.clone();
            let value = edit(&mut next).map_err(|e| e.to_string())?;
            if next == self.roster {
                return Ok(value);
            }
            match store.save_roster(&next, &self.revision) {
                Ok(revision) => {
                    *self = Self {
                        roster: next,
                        revision,
                    };
                    return Ok(value);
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
    fn renames_and_archives_merge_with_changes_made_elsewhere() {
        let (_dir, store) = store();
        let (mut mine, _) = RosterSession::load(&store).unwrap();
        let ann = mine.find_or_add(&store, "Ann").unwrap();
        let (mut theirs, _) = RosterSession::load(&store).unwrap();
        let bo = theirs.find_or_add(&store, "Bo").unwrap();

        mine.change(&store, |r| r.rename(ann, "Annie")).unwrap();
        mine.change(&store, |r| r.set_archived(bo, true)).unwrap();
        let (on_disk, _) = RosterSession::load(&store).unwrap();
        assert_eq!(on_disk, mine);
        assert_eq!(on_disk.roster.get(ann).unwrap().name, "Annie");
        assert!(on_disk.roster.get(bo).unwrap().archived);
    }

    #[test]
    fn a_refused_change_saves_nothing() {
        let (_dir, store) = store();
        let (mut session, _) = RosterSession::load(&store).unwrap();
        session.find_or_add(&store, "Ann").unwrap();
        let bo = session.find_or_add(&store, "Bo").unwrap();
        let before = session.clone();
        let err = session.change(&store, |r| r.rename(bo, "ann")).unwrap_err();
        assert!(err.contains("already a player named"), "{err}");
        assert_eq!(session, before);
    }

    #[test]
    fn blank_names_are_refused() {
        let (_dir, store) = store();
        let (mut session, _) = RosterSession::load(&store).unwrap();
        assert!(session.find_or_add(&store, "   ").is_err());
    }
}

//! Persistent player identities.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::RosterError;
use crate::ids::PlayerId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    /// Hidden from pickers but kept for history. Players are never hard-deleted.
    pub archived: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Roster {
    pub players: Vec<Player>,
}

fn clean_name(name: &str) -> Result<&str, RosterError> {
    let name = name.trim();
    if name.is_empty() {
        Err(RosterError::EmptyName)
    } else {
        Ok(name)
    }
}

impl Roster {
    /// Create a player. Names are unique (case-insensitive) among active players.
    pub fn add(&mut self, name: &str, now: DateTime<Utc>) -> Result<PlayerId, RosterError> {
        let name = clean_name(name)?;
        if self.find_active_by_name(name).is_some() {
            return Err(RosterError::DuplicateName(name.to_string()));
        }
        let id = PlayerId::new();
        self.players.push(Player {
            id,
            name: name.to_string(),
            archived: false,
            created_at: now,
        });
        Ok(id)
    }

    pub fn rename(&mut self, id: PlayerId, name: &str) -> Result<(), RosterError> {
        let name = clean_name(name)?;
        self.get(id).ok_or(RosterError::NotFound)?;
        if self.find_active_by_name(name).is_some_and(|p| p.id != id) {
            return Err(RosterError::DuplicateName(name.to_string()));
        }
        let player = self
            .players
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(RosterError::NotFound)?;
        player.name = name.to_string();
        Ok(())
    }

    pub fn set_archived(&mut self, id: PlayerId, archived: bool) -> Result<(), RosterError> {
        let name = self.get(id).ok_or(RosterError::NotFound)?.name.clone();
        if !archived && self.find_active_by_name(&name).is_some_and(|p| p.id != id) {
            return Err(RosterError::DuplicateName(name));
        }
        let player = self
            .players
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(RosterError::NotFound)?;
        player.archived = archived;
        Ok(())
    }

    pub fn get(&self, id: PlayerId) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }

    pub fn active(&self) -> impl Iterator<Item = &Player> {
        self.players.iter().filter(|p| !p.archived)
    }

    pub fn find_active_by_name(&self, name: &str) -> Option<&Player> {
        let name = name.trim().to_lowercase();
        self.active().find(|p| p.name.to_lowercase() == name)
    }

    /// Type-ahead: active players whose name contains `query` (case-insensitive).
    pub fn search(&self, query: &str) -> Vec<&Player> {
        let query = query.trim().to_lowercase();
        self.active()
            .filter(|p| p.name.to_lowercase().contains(&query))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 2, 19, 0, 0).unwrap()
    }

    #[test]
    fn add_trims_and_rejects_empty_or_duplicate_names() {
        let mut roster = Roster::default();
        let id = roster.add("  Jason ", now()).unwrap();
        assert_eq!(roster.get(id).unwrap().name, "Jason");
        assert_eq!(roster.add("   ", now()), Err(RosterError::EmptyName));
        assert_eq!(
            roster.add("jASON", now()),
            Err(RosterError::DuplicateName("jASON".into()))
        );
    }

    #[test]
    fn archived_players_free_their_name_and_are_hidden() {
        let mut roster = Roster::default();
        let old = roster.add("Kim", now()).unwrap();
        roster.set_archived(old, true).unwrap();
        assert_eq!(roster.active().count(), 0);
        let new = roster.add("Kim", now()).unwrap();
        assert_eq!(
            roster.set_archived(old, false),
            Err(RosterError::DuplicateName("Kim".into()))
        );
        assert_eq!(roster.find_active_by_name("kim").unwrap().id, new);
    }

    #[test]
    fn rename() {
        let mut roster = Roster::default();
        let a = roster.add("Pat", now()).unwrap();
        roster.add("Lee", now()).unwrap();
        assert_eq!(
            roster.rename(a, "lee"),
            Err(RosterError::DuplicateName("lee".into()))
        );
        roster.rename(a, "PAT").unwrap(); // changing your own case is fine
        assert_eq!(roster.get(a).unwrap().name, "PAT");
        assert_eq!(
            roster.rename(PlayerId::new(), "X"),
            Err(RosterError::NotFound)
        );
        assert_eq!(
            roster.rename(PlayerId::new(), "lee"),
            Err(RosterError::NotFound)
        );
    }

    #[test]
    fn search_is_case_insensitive_and_skips_archived() {
        let mut roster = Roster::default();
        roster.add("Jason", now()).unwrap();
        roster.add("Jasmine", now()).unwrap();
        let gone = roster.add("Jasper", now()).unwrap();
        roster.set_archived(gone, true).unwrap();
        let names: Vec<&str> = roster
            .search("JAS")
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(names, ["Jason", "Jasmine"]);
    }
}

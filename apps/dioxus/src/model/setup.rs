//! The New Game form: rule set, team layout and seats (spec §5, §8.2).

use std::collections::HashSet;

use meldfelt_core::game::{Team, default_team_name};
use meldfelt_core::ids::{PlayerId, PresetId};
use meldfelt_core::roster::Roster;

/// Quick layouts offered as buttons: (label, teams, players per team).
/// Anything else (5–6 players, uneven teams) is built with add/remove team
/// and the per-team seat stepper.
pub const LAYOUTS: [(&str, usize, usize); 6] = [
    ("2 teams of 2", 2, 2),
    ("3 teams of 2", 3, 2),
    ("2 teams of 3", 2, 3),
    ("2 players", 2, 1),
    ("3 players", 3, 1),
    ("4 players", 4, 1),
];

pub const MAX_TEAMS: usize = 6;
pub const MAX_PER_TEAM: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamDraft {
    /// Stable for the life of the draft, unlike the team's position: the UI
    /// keys each team's inputs by it, so removing a team never moves what
    /// was typed into another team's boxes.
    pub key: u64,
    /// Optional; blank means "use the players' names".
    pub name: String,
    pub seats: Vec<Option<PlayerId>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGameDraft {
    pub preset: Option<PresetId>,
    pub teams: Vec<TeamDraft>,
    next_key: u64,
}

impl NewGameDraft {
    pub fn new(teams: usize, per_team: usize) -> Self {
        let mut draft = Self {
            preset: None,
            teams: Vec::new(),
            next_key: 0,
        };
        draft.set_layout(teams, per_team);
        draft
    }

    /// `(teams, players per team)` when every team has the same number of
    /// seats; `None` for uneven teams.
    pub fn layout(&self) -> Option<(usize, usize)> {
        let per_team = self.teams.first()?.seats.len();
        self.teams
            .iter()
            .all(|t| t.seats.len() == per_team)
            .then_some((self.teams.len(), per_team))
    }

    /// True when every team has exactly one seat (a game of individuals).
    pub fn individuals(&self) -> bool {
        self.teams.iter().all(|t| t.seats.len() == 1)
    }

    /// A team with `seats` empty seats and a key never used before.
    fn new_team(&mut self, seats: usize) -> TeamDraft {
        self.next_key += 1;
        TeamDraft {
            key: self.next_key,
            name: String::new(),
            seats: vec![None; seats],
        }
    }

    /// Add a team with as many seats as the last one. Up to `MAX_TEAMS`.
    pub fn add_team(&mut self) {
        if self.teams.len() < MAX_TEAMS {
            let seats = self.teams.last().map_or(1, |t| t.seats.len());
            let team = self.new_team(seats);
            self.teams.push(team);
        }
    }

    /// Remove a team (its players are unseated). At least 2 teams stay.
    pub fn remove_team(&mut self, team: usize) {
        if self.teams.len() > 2 && team < self.teams.len() {
            self.teams.remove(team);
        }
    }

    /// Give one team `seats` seats (1..=`MAX_PER_TEAM`), keeping who fits.
    pub fn set_seats(&mut self, team: usize, seats: usize) {
        if let Some(t) = self.teams.get_mut(team) {
            t.seats.resize(seats.clamp(1, MAX_PER_TEAM), None);
        }
    }

    /// Change the layout, keeping names and seated players that still fit.
    pub fn set_layout(&mut self, teams: usize, per_team: usize) {
        let teams = teams.clamp(2, MAX_TEAMS);
        let per_team = per_team.clamp(1, MAX_PER_TEAM);
        self.teams.truncate(teams);
        while self.teams.len() < teams {
            let team = self.new_team(per_team);
            self.teams.push(team);
        }
        for team in &mut self.teams {
            team.seats.resize(per_team, None);
        }
    }

    /// Seat a player. A player can only sit in one seat, so seating someone
    /// who is already seated elsewhere moves them.
    pub fn seat(&mut self, team: usize, seat: usize, player: Option<PlayerId>) {
        if let Some(p) = player {
            for t in &mut self.teams {
                for s in &mut t.seats {
                    if *s == Some(p) {
                        *s = None;
                    }
                }
            }
        }
        if let Some(slot) = self.teams.get_mut(team).and_then(|t| t.seats.get_mut(seat)) {
            *slot = player;
        }
    }

    pub fn seated(&self) -> HashSet<PlayerId> {
        self.teams
            .iter()
            .flat_map(|t| t.seats.iter().flatten().copied())
            .collect()
    }

    /// What still stops the game from starting. Empty = ready.
    pub fn problems(&self) -> Vec<&'static str> {
        let mut problems = Vec::new();
        if self.preset.is_none() {
            problems.push("Pick a rule set.");
        }
        if self
            .teams
            .iter()
            .any(|t| t.seats.iter().any(Option::is_none))
        {
            problems.push("Fill every seat.");
        }
        problems
    }

    /// The team's name: what was typed, or the players' names joined.
    pub fn team_name(&self, team: usize, roster: &Roster) -> String {
        let Some(draft) = self.teams.get(team) else {
            return String::new();
        };
        let typed = draft.name.trim();
        if !typed.is_empty() {
            return typed.to_string();
        }
        let names: Vec<&str> = draft
            .seats
            .iter()
            .flatten()
            .filter_map(|id| roster.get(*id).map(|p| p.name.as_str()))
            .collect();
        if names.is_empty() {
            format!("Team {}", team + 1)
        } else {
            default_team_name(&names)
        }
    }

    pub fn build_teams(&self, roster: &Roster) -> Result<Vec<Team>, &'static str> {
        if let Some(problem) = self.problems().first() {
            return Err(problem);
        }
        Ok(self
            .teams
            .iter()
            .enumerate()
            .map(|(i, t)| {
                Team::new(
                    self.team_name(i, roster),
                    t.seats.iter().flatten().copied().collect(),
                )
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn roster(names: &[&str]) -> (Roster, Vec<PlayerId>) {
        let mut roster = Roster::default();
        let ids = names
            .iter()
            .map(|n| roster.add(n, Utc::now()).unwrap())
            .collect();
        (roster, ids)
    }

    #[test]
    fn layout_resizes_and_keeps_what_fits() {
        let (_, p) = roster(&["Jason", "Kim"]);
        let mut draft = NewGameDraft::new(2, 2);
        draft.seat(0, 0, Some(p[0]));
        draft.teams[0].name = "Aces".into();
        draft.set_layout(3, 1);
        assert_eq!(draft.layout(), Some((3, 1)));
        assert_eq!(draft.teams[0].seats, vec![Some(p[0])]);
        assert_eq!(draft.teams[0].name, "Aces");
        draft.set_layout(1, 9); // clamped
        assert_eq!(draft.layout(), Some((2, MAX_PER_TEAM)));
    }

    #[test]
    fn custom_layouts_allow_uneven_teams_and_more_players() {
        let (roster, p) = roster(&["A", "B", "C"]);
        let mut draft = NewGameDraft::new(2, 2);
        draft.set_seats(1, 1);
        assert_eq!(draft.layout(), None);
        assert!(!draft.individuals());
        draft.seat(0, 0, Some(p[0]));
        draft.seat(0, 1, Some(p[1]));
        draft.seat(1, 0, Some(p[2]));
        draft.preset = Some(PresetId::new("builtin-hf"));
        let teams = draft.build_teams(&roster).unwrap();
        assert_eq!((teams[0].players.len(), teams[1].players.len()), (2, 1));

        let mut six = NewGameDraft::new(4, 1);
        six.add_team();
        six.add_team();
        six.add_team(); // capped
        assert_eq!(six.layout(), Some((MAX_TEAMS, 1)));
        assert!(six.individuals());
        six.remove_team(0);
        assert_eq!(six.teams.len(), 5);
        let mut two = NewGameDraft::new(2, 1);
        two.remove_team(0); // at least two teams stay
        assert_eq!(two.teams.len(), 2);
    }

    #[test]
    fn team_keys_are_unique_and_survive_removing_a_team() {
        let mut draft = NewGameDraft::new(3, 1);
        let keys: Vec<u64> = draft.teams.iter().map(|t| t.key).collect();
        draft.remove_team(0);
        assert_eq!(
            draft.teams.iter().map(|t| t.key).collect::<Vec<_>>(),
            keys[1..]
        );
        draft.add_team();
        draft.set_layout(4, 2);
        let mut all: Vec<u64> = draft.teams.iter().map(|t| t.key).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 4, "keys never repeat: {all:?}");
        assert!(!keys[1..].iter().any(|k| *k == draft.teams[2].key));
    }

    #[test]
    fn seating_a_player_again_moves_them() {
        let (_, p) = roster(&["Jason"]);
        let mut draft = NewGameDraft::new(2, 2);
        draft.seat(0, 0, Some(p[0]));
        draft.seat(1, 1, Some(p[0]));
        assert_eq!(draft.teams[0].seats[0], None);
        assert_eq!(draft.teams[1].seats[1], Some(p[0]));
        assert_eq!(draft.seated().len(), 1);
    }

    #[test]
    fn problems_until_ready() {
        let (_, p) = roster(&["A", "B"]);
        let mut draft = NewGameDraft::new(2, 1);
        assert_eq!(draft.problems(), ["Pick a rule set.", "Fill every seat."]);
        draft.preset = Some(PresetId::new("builtin-hf"));
        draft.seat(0, 0, Some(p[0]));
        draft.seat(1, 0, Some(p[1]));
        assert!(draft.problems().is_empty());
    }

    #[test]
    fn team_names_default_to_players() {
        let (roster, p) = roster(&["Jason", "Kim", "Pat"]);
        let mut draft = NewGameDraft::new(2, 2);
        draft.preset = Some(PresetId::new("builtin-hf"));
        draft.seat(0, 0, Some(p[0]));
        draft.seat(0, 1, Some(p[1]));
        assert_eq!(draft.team_name(0, &roster), "Jason & Kim");
        assert_eq!(draft.team_name(1, &roster), "Team 2");
        draft.teams[1].name = "  The Deuces ".into();
        assert_eq!(draft.team_name(1, &roster), "The Deuces");
        assert_eq!(draft.build_teams(&roster), Err("Fill every seat."));
    }

    #[test]
    fn builds_teams() {
        let (roster, p) = roster(&["A", "B", "C", "D"]);
        let mut draft = NewGameDraft::new(2, 2);
        draft.preset = Some(PresetId::new("builtin-hf"));
        for (i, id) in p.iter().enumerate() {
            draft.seat(i / 2, i % 2, Some(*id));
        }
        let teams = draft.build_teams(&roster).unwrap();
        assert_eq!(teams.len(), 2);
        assert_eq!(teams[1].name, "C & D");
        assert_eq!(teams[1].players, vec![p[2], p[3]]);
    }
}

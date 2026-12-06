//! A game: a rules snapshot, teams and recorded rounds. Totals are always derived.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::Points;
use crate::error::{GameError, ValidationError};
use crate::ids::{GameId, PlayerId, TeamId};
use crate::rules::{RoundRule, RuleSet};
use crate::scoring::{RoundEntry, RoundScore, score_entry};
use crate::validate::validate_round;

/// A scoring unit. "Individuals" are teams of one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Team {
    pub id: TeamId,
    pub name: String,
    pub players: Vec<PlayerId>,
}

impl Team {
    pub fn new(name: impl Into<String>, players: Vec<PlayerId>) -> Self {
        Self {
            id: TeamId::new(),
            name: name.into(),
            players,
        }
    }
}

/// The default team name: player names joined with " & ".
pub fn default_team_name(player_names: &[&str]) -> String {
    player_names.join(" & ")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundRecord {
    pub entries: Vec<RoundEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GamePhase {
    /// A required round is next.
    NeedsRound {
        index: usize,
    },
    /// All required rounds are done; the UI asks "play round N or finish?".
    /// Not persisted: resuming the game asks again.
    OptionalRound {
        index: usize,
    },
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub team: TeamId,
    pub total: Points,
    /// Competition ranking: ties share a rank (1, 1, 3).
    pub rank: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub id: GameId,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    /// Snapshot of the rules at game start.
    pub rules: RuleSet,
    pub teams: Vec<Team>,
    pub rounds: Vec<RoundRecord>,
}

impl Game {
    pub fn new(rules: RuleSet, teams: Vec<Team>, now: DateTime<Utc>) -> Result<Self, GameError> {
        let game = Self {
            id: GameId::new(),
            created_at: now,
            updated_at: now,
            finished_at: None,
            rules,
            teams,
            rounds: Vec::new(),
        };
        game.validate_structure()?;
        Ok(game)
    }

    /// The rules and teams make a playable game. Rounds are not checked.
    pub fn validate_structure(&self) -> Result<(), GameError> {
        self.rules.validate()?;
        if self.teams.len() < 2 {
            return Err(GameError::NeedTwoTeams);
        }
        let mut team_ids = HashSet::new();
        if !self.teams.iter().all(|t| team_ids.insert(t.id)) {
            return Err(GameError::DuplicateTeamId);
        }
        let mut players = HashSet::new();
        for (i, team) in self.teams.iter().enumerate() {
            if team.players.is_empty() {
                return Err(GameError::EmptyTeam(i + 1));
            }
            for player in &team.players {
                if !players.insert(*player) {
                    return Err(GameError::PlayerOnTwoTeams);
                }
            }
        }
        Ok(())
    }

    pub fn team_ids(&self) -> Vec<TeamId> {
        self.teams.iter().map(|t| t.id).collect()
    }

    /// Decks in play: one more than the number of players.
    pub fn decks(&self) -> u32 {
        crate::cards::decks_for_players(self.teams.iter().map(|t| t.players.len()).sum())
    }

    pub fn is_finished(&self) -> bool {
        self.finished_at.is_some()
    }

    pub fn phase(&self) -> GamePhase {
        let played = self.rounds.len();
        if self.is_finished() || played >= self.rules.rounds.len() {
            GamePhase::Finished
        } else if played < self.rules.required_round_count() {
            GamePhase::NeedsRound { index: played }
        } else {
            GamePhase::OptionalRound { index: played }
        }
    }

    /// The rule for the next round to play, if any.
    pub fn current_round_rule(&self) -> Option<&RoundRule> {
        if self.is_finished() {
            None
        } else {
            self.rules.rounds.get(self.rounds.len())
        }
    }

    fn check(&self, entries: &[RoundEntry]) -> Result<(), ValidationError> {
        let issues = validate_round(&self.rules, &self.team_ids(), entries, self.decks());
        if issues.is_empty() {
            Ok(())
        } else {
            Err(ValidationError(issues))
        }
    }

    /// Record the next round. The game finishes automatically after the last round.
    pub fn record_round(
        &mut self,
        entries: Vec<RoundEntry>,
        now: DateTime<Utc>,
    ) -> Result<(), GameError> {
        if self.is_finished() {
            return Err(GameError::AlreadyFinished);
        }
        if self.rounds.len() >= self.rules.rounds.len() {
            return Err(GameError::NoMoreRounds);
        }
        self.check(&entries)?;
        self.rounds.push(RoundRecord { entries });
        self.updated_at = now;
        if self.rounds.len() == self.rules.rounds.len() {
            self.finished_at = Some(now);
        }
        Ok(())
    }

    /// Replace a recorded round (allowed in finished games too).
    pub fn edit_round(
        &mut self,
        index: usize,
        entries: Vec<RoundEntry>,
        now: DateTime<Utc>,
    ) -> Result<(), GameError> {
        if index >= self.rounds.len() {
            return Err(GameError::RoundNotFound(index));
        }
        self.check(&entries)?;
        self.rounds[index] = RoundRecord { entries };
        self.updated_at = now;
        Ok(())
    }

    /// Finish now (e.g. skipping an optional round, or ending early).
    pub fn finish(&mut self, now: DateTime<Utc>) -> Result<(), GameError> {
        if self.is_finished() {
            return Err(GameError::AlreadyFinished);
        }
        if self.rounds.is_empty() {
            return Err(GameError::NoRoundsToFinish);
        }
        self.finished_at = Some(now);
        self.updated_at = now;
        Ok(())
    }

    pub fn round_score(&self, index: usize, team: TeamId) -> Option<RoundScore> {
        let entry = self
            .rounds
            .get(index)?
            .entries
            .iter()
            .find(|e| e.team == team)?;
        Some(score_entry(&self.rules, entry))
    }

    /// Total per team, in team order.
    pub fn totals(&self) -> Vec<(TeamId, Points)> {
        self.teams
            .iter()
            .map(|team| {
                let total = (0..self.rounds.len())
                    .filter_map(|i| self.round_score(i, team.id))
                    .fold(0, |acc: Points, s| acc.saturating_add(s.total));
                (team.id, total)
            })
            .collect()
    }

    /// Teams ranked by total, highest first; ties keep team order and share a rank.
    pub fn standings(&self) -> Vec<Standing> {
        let totals = self.totals();
        let mut standings: Vec<Standing> = totals
            .iter()
            .map(|&(team, total)| Standing {
                team,
                total,
                rank: 1 + totals.iter().filter(|(_, other)| *other > total).count(),
            })
            .collect();
        standings.sort_by_key(|s| std::cmp::Reverse(s.total)); // stable: ties keep team order
        standings
    }

    /// Teams currently at rank 1 (the winners, once the game is finished).
    pub fn winners(&self) -> Vec<TeamId> {
        self.standings()
            .into_iter()
            .filter(|s| s.rank == 1)
            .map(|s| s.team)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::RulesError;
    use crate::presets::{hand_and_foot, hand_knee_and_foot};
    use chrono::TimeZone;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 2, 19, 0, 0).unwrap()
    }

    fn two_teams() -> Vec<Team> {
        vec![
            Team::new("A", vec![PlayerId::new()]),
            Team::new("B", vec![PlayerId::new()]),
        ]
    }

    fn simple(team: TeamId, other: u32) -> RoundEntry {
        RoundEntry {
            other_table_points: other,
            ..RoundEntry::empty(team)
        }
    }

    fn round(game: &Game, a: u32, b: u32) -> Vec<RoundEntry> {
        vec![simple(game.teams[0].id, a), simple(game.teams[1].id, b)]
    }

    fn play(game: &mut Game, rounds: usize) {
        for _ in 0..rounds {
            let r = round(game, 100, 50);
            game.record_round(r, now()).unwrap();
        }
    }

    #[test]
    fn new_game_checks_teams_and_rules() {
        let one = vec![Team::new("A", vec![PlayerId::new()])];
        assert_eq!(
            Game::new(hand_and_foot(), one, now()).unwrap_err(),
            GameError::NeedTwoTeams
        );

        let empty = vec![
            Team::new("A", vec![PlayerId::new()]),
            Team::new("B", vec![]),
        ];
        assert_eq!(
            Game::new(hand_and_foot(), empty, now()).unwrap_err(),
            GameError::EmptyTeam(2)
        );

        let p = PlayerId::new();
        let shared = vec![Team::new("A", vec![p]), Team::new("B", vec![p])];
        assert_eq!(
            Game::new(hand_and_foot(), shared, now()).unwrap_err(),
            GameError::PlayerOnTwoTeams
        );

        let mut rules = hand_and_foot();
        rules.rounds.clear();
        assert_eq!(
            Game::new(rules, two_teams(), now()).unwrap_err(),
            GameError::Rules(RulesError::NoRounds)
        );
    }

    #[test]
    fn new_game_rejects_duplicate_team_ids() {
        let mut teams = two_teams();
        teams[1].id = teams[0].id;
        assert_eq!(
            Game::new(hand_and_foot(), teams, now()).unwrap_err(),
            GameError::DuplicateTeamId
        );
    }

    #[test]
    fn hand_and_foot_finishes_after_four_rounds() {
        let mut game = Game::new(hand_and_foot(), two_teams(), now()).unwrap();
        assert_eq!(game.phase(), GamePhase::NeedsRound { index: 0 });
        assert_eq!(game.current_round_rule().unwrap().meld_minimum, 50);
        play(&mut game, 4);
        assert!(game.is_finished());
        assert_eq!(game.phase(), GamePhase::Finished);
        assert_eq!(game.finished_at, Some(now()));
        let r = round(&game, 1, 1);
        assert_eq!(
            game.record_round(r, now()).unwrap_err(),
            GameError::AlreadyFinished
        );
    }

    #[test]
    fn hand_knee_and_foot_offers_an_optional_fifth_round() {
        let mut game = Game::new(hand_knee_and_foot(), two_teams(), now()).unwrap();
        play(&mut game, 4);
        assert!(!game.is_finished());
        assert_eq!(game.phase(), GamePhase::OptionalRound { index: 4 });
        assert_eq!(game.current_round_rule().unwrap().meld_minimum, 180);
        play(&mut game, 1);
        assert!(game.is_finished());
    }

    #[test]
    fn finishing_early() {
        let mut game = Game::new(hand_knee_and_foot(), two_teams(), now()).unwrap();
        assert_eq!(game.finish(now()).unwrap_err(), GameError::NoRoundsToFinish);
        play(&mut game, 4);
        game.finish(now()).unwrap();
        assert!(game.is_finished());
        assert_eq!(game.rounds.len(), 4);
        assert_eq!(game.finish(now()).unwrap_err(), GameError::AlreadyFinished);
    }

    #[test]
    fn invalid_round_is_rejected_and_not_recorded() {
        // No making book, so the only problem is that both teams went out.
        let mut rules = hand_and_foot();
        rules.required_books.clear();
        let mut game = Game::new(rules, two_teams(), now()).unwrap();
        let entries = vec![
            RoundEntry {
                went_out: true,
                ..RoundEntry::empty(game.teams[0].id)
            },
            RoundEntry {
                went_out: true,
                ..RoundEntry::empty(game.teams[1].id)
            },
        ];
        let err = game.record_round(entries, now()).unwrap_err();
        assert!(
            matches!(err, GameError::Validation(ValidationError(ref issues)) if issues.len() == 2)
        );
        assert!(game.rounds.is_empty());
    }

    #[test]
    fn editing_a_round_recomputes_totals_even_when_finished() {
        let mut game = Game::new(hand_and_foot(), two_teams(), now()).unwrap();
        play(&mut game, 4);
        let (a, b) = (game.teams[0].id, game.teams[1].id);
        assert_eq!(game.totals(), vec![(a, 400), (b, 200)]);
        let edited = round(&game, 0, 450);
        game.edit_round(0, edited, now()).unwrap();
        assert_eq!(game.totals(), vec![(a, 300), (b, 600)]);
        assert_eq!(game.round_score(0, b).unwrap().total, 450);
        let r = round(&game, 0, 0);
        assert_eq!(
            game.edit_round(9, r, now()).unwrap_err(),
            GameError::RoundNotFound(9)
        );
    }

    #[test]
    fn standings_share_ranks_on_ties() {
        let teams = vec![
            Team::new("A", vec![PlayerId::new()]),
            Team::new("B", vec![PlayerId::new()]),
            Team::new("C", vec![PlayerId::new()]),
        ];
        let mut game = Game::new(hand_and_foot(), teams, now()).unwrap();
        let ids: Vec<TeamId> = game.teams.iter().map(|t| t.id).collect();
        let entries = vec![simple(ids[0], 50), simple(ids[1], 100), simple(ids[2], 100)];
        game.record_round(entries, now()).unwrap();
        let standings = game.standings();
        let ranks: Vec<(TeamId, usize)> = standings.iter().map(|s| (s.team, s.rank)).collect();
        assert_eq!(ranks, vec![(ids[1], 1), (ids[2], 1), (ids[0], 3)]);
        assert_eq!(game.winners(), vec![ids[1], ids[2]]);
    }

    #[test]
    fn default_team_names() {
        assert_eq!(default_team_name(&["Jason", "Kim"]), "Jason & Kim");
        assert_eq!(default_team_name(&["Pat"]), "Pat");
    }

    #[test]
    fn a_game_saved_before_black_threes_loads_with_them_off() {
        let text = include_str!("../tests/fixtures/v1/game.json");
        let file: serde_json::Value = serde_json::from_str(text).unwrap();
        let game: Game = serde_json::from_value(file["data"].clone()).unwrap();
        assert!(game.rules.black_three_meld.is_off());
        assert!(!game.rounds.is_empty());
        assert!(
            game.rounds
                .iter()
                .flat_map(|r| &r.entries)
                .all(|e| e.black_threes_melded == 0)
        );
    }
}

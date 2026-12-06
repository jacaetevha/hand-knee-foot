//! Per-player stats, derived from finished games (never stored).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Points;
use crate::game::Game;
use crate::ids::PlayerId;
use crate::scoring::score_entry;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerStats {
    pub player: PlayerId,
    pub games_played: u32,
    /// Rank 1 at the end of the game; ties count.
    pub wins: u32,
    /// Fraction of games won, 0.0–1.0.
    pub win_rate: f64,
    pub rounds_played: u32,
    pub total_round_points: Points,
    pub avg_round_score: f64,
    pub books: u32,
    pub books_per_game: f64,
    pub went_out: u32,
    pub went_down_first: u32,
}

impl PlayerStats {
    fn empty(player: PlayerId) -> Self {
        Self {
            player,
            games_played: 0,
            wins: 0,
            win_rate: 0.0,
            rounds_played: 0,
            total_round_points: 0,
            avg_round_score: 0.0,
            books: 0,
            books_per_game: 0.0,
            went_out: 0,
            went_down_first: 0,
        }
    }
}

/// Team results are credited to every player on the team.
/// `preset_name` limits the stats to games played with that rule set name.
pub fn compute_stats(games: &[Game], preset_name: Option<&str>) -> Vec<PlayerStats> {
    let mut by_player: BTreeMap<PlayerId, PlayerStats> = BTreeMap::new();
    let selected = games
        .iter()
        .filter(|g| g.is_finished())
        .filter(|g| preset_name.is_none_or(|name| g.rules.name == name));

    for game in selected {
        let winners = game.winners();
        for team in &game.teams {
            let mut points: Points = 0;
            let mut books = 0u32;
            let mut went_out = 0u32;
            let mut went_down_first = 0u32;
            for round in &game.rounds {
                if let Some(entry) = round.entries.iter().find(|e| e.team == team.id) {
                    let score = score_entry(&game.rules, entry);
                    points = points.saturating_add(score.total);
                    books += score
                        .books
                        .iter()
                        .filter(|line| line.value().is_some())
                        .count() as u32;
                    went_out += u32::from(entry.went_out);
                    went_down_first += u32::from(entry.went_down_first);
                }
            }
            for player in &team.players {
                let stats = by_player
                    .entry(*player)
                    .or_insert_with(|| PlayerStats::empty(*player));
                stats.games_played += 1;
                stats.wins += u32::from(winners.contains(&team.id));
                stats.rounds_played += game.rounds.len() as u32;
                stats.total_round_points = stats.total_round_points.saturating_add(points);
                stats.books += books;
                stats.went_out += went_out;
                stats.went_down_first += went_down_first;
            }
        }
    }

    by_player
        .into_values()
        .map(|mut s| {
            let games = f64::from(s.games_played.max(1));
            s.win_rate = f64::from(s.wins) / games;
            s.books_per_game = f64::from(s.books) / games;
            s.avg_round_score = if s.rounds_played == 0 {
                0.0
            } else {
                s.total_round_points as f64 / f64::from(s.rounds_played)
            };
            s
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::BookEntry;
    use crate::cards::Rank;
    use crate::game::Team;
    use crate::presets::hand_and_foot;
    use crate::scoring::RoundEntry;
    use chrono::{TimeZone, Utc};

    fn now() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 2, 19, 0, 0).unwrap()
    }

    fn simple(team: crate::ids::TeamId, other: u32) -> RoundEntry {
        RoundEntry {
            other_table_points: other,
            ..RoundEntry::empty(team)
        }
    }

    /// Hand & Foot without making book, so a team can go out with no books.
    fn open_hand_and_foot() -> crate::rules::RuleSet {
        let mut rules = hand_and_foot();
        rules.required_books.clear();
        rules
    }

    /// p1..p4; game 1: [p1,p2] beat [p3,p4]; game 2: [p1,p3] tie [p2,p4]
    /// (finished early); game 3 is still in progress and must be ignored.
    fn games() -> (Vec<PlayerId>, Vec<Game>) {
        let p: Vec<PlayerId> = (0..4).map(|_| PlayerId::new()).collect();

        let mut g1 = Game::new(
            open_hand_and_foot(),
            vec![
                Team::new("A", vec![p[0], p[1]]),
                Team::new("B", vec![p[2], p[3]]),
            ],
            now(),
        )
        .unwrap();
        let (a, b) = (g1.teams[0].id, g1.teams[1].id);
        let first = vec![
            RoundEntry {
                books: vec![BookEntry::clean(Rank::Eight)],
                other_table_points: 100,
                ..RoundEntry::empty(a)
            },
            RoundEntry {
                other_table_points: 50,
                went_out: true,
                ..RoundEntry::empty(b)
            },
        ];
        g1.record_round(first, now()).unwrap(); // A 670, B 150
        for _ in 0..3 {
            g1.record_round(vec![simple(a, 100), simple(b, 50)], now())
                .unwrap();
        } // A 970, B 300; finished

        let mut g2 = Game::new(
            hand_and_foot(),
            vec![
                Team::new("C", vec![p[0], p[2]]),
                Team::new("D", vec![p[1], p[3]]),
            ],
            now(),
        )
        .unwrap();
        let (c, d) = (g2.teams[0].id, g2.teams[1].id);
        g2.record_round(vec![simple(c, 100), simple(d, 100)], now())
            .unwrap();
        g2.finish(now()).unwrap();

        let mut g3 = Game::new(
            hand_and_foot(),
            vec![Team::new("E", vec![p[0]]), Team::new("F", vec![p[1]])],
            now(),
        )
        .unwrap();
        let (e, f) = (g3.teams[0].id, g3.teams[1].id);
        g3.record_round(vec![simple(e, 999), simple(f, 0)], now())
            .unwrap();

        (p, vec![g1, g2, g3])
    }

    fn of(stats: &[PlayerStats], player: PlayerId) -> &PlayerStats {
        stats.iter().find(|s| s.player == player).unwrap()
    }

    #[test]
    fn stats_from_finished_games_only() {
        let (p, games) = games();
        let stats = compute_stats(&games, None);
        assert_eq!(stats.len(), 4);

        let p1 = of(&stats, p[0]);
        assert_eq!((p1.games_played, p1.wins), (2, 2));
        assert_eq!(p1.win_rate, 1.0);
        assert_eq!(p1.rounds_played, 5);
        assert_eq!(p1.total_round_points, 1070);
        assert_eq!(p1.avg_round_score, 214.0);
        assert_eq!(p1.books, 1);
        assert_eq!(p1.books_per_game, 0.5);

        let p4 = of(&stats, p[3]);
        assert_eq!((p4.games_played, p4.wins), (2, 1)); // the tie counts as a win
        assert_eq!(p4.total_round_points, 400);
        assert_eq!(p4.avg_round_score, 80.0);
        assert_eq!(p4.went_out, 1);
        assert_eq!(p4.went_down_first, 0);
    }

    #[test]
    fn filter_by_preset_name() {
        let (_, games) = games();
        assert!(compute_stats(&games, Some("Hand, Knee & Foot")).is_empty());
        assert_eq!(compute_stats(&games, Some("Hand & Foot")).len(), 4);
    }
}

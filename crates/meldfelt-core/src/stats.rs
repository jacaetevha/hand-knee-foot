//! Player and team stats, derived from finished games (never stored).
//! "Game type" is the rule set's name (spec 2026-12-06 §6).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Points;
use crate::game::{Game, Team};
use crate::ids::{BookTypeId, PlayerId};
use crate::scoring::{BookLine, score_entry};

/// One player's record: each team result is credited to every player on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerStats {
    pub player: PlayerId,
    pub games_played: u32,
    /// Rank 1 at the end of the game; ties count.
    pub wins: u32,
    /// Fraction of games won, 0.0–1.0.
    pub win_rate: f64,
    pub rounds_played: u32,
    /// Sum of the final totals of the player's teams.
    pub total_points: Points,
    pub avg_game_points: f64,
    pub avg_round_points: f64,
    /// Valid books of every type.
    pub books: u32,
    /// Valid books by their scored type (a 5s book counts as 5s).
    pub books_by_type: BTreeMap<BookTypeId, u32>,
    /// Rounds in which the player's team went out.
    pub went_out: u32,
    /// Rounds in which the player's team went down first.
    pub went_down_first: u32,
}

/// A team's record. A team is its set of players, whatever it was called.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamStats {
    /// Sorted.
    pub players: Vec<PlayerId>,
    pub games_played: u32,
    pub wins: u32,
    pub win_rate: f64,
    pub rounds_played: u32,
    pub total_points: Points,
    pub avg_game_points: f64,
    pub avg_round_points: f64,
    pub books: u32,
    pub books_by_type: BTreeMap<BookTypeId, u32>,
    pub went_out: u32,
    pub went_down_first: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    /// By player id.
    pub players: Vec<PlayerStats>,
    /// By sorted player ids.
    pub teams: Vec<TeamStats>,
}

/// Running totals for one player or team; also one team's result in one game.
#[derive(Default)]
struct Tally {
    games: u32,
    wins: u32,
    rounds: u32,
    points: Points,
    books_by_type: BTreeMap<BookTypeId, u32>,
    went_out: u32,
    went_down_first: u32,
}

fn average(total: f64, count: u32) -> f64 {
    if count == 0 {
        0.0
    } else {
        total / f64::from(count)
    }
}

impl Tally {
    /// `team`'s result in a finished `game`.
    fn of_game(game: &Game, team: &Team, won: bool) -> Self {
        let mut result = Tally {
            games: 1,
            wins: u32::from(won),
            rounds: u32::try_from(game.rounds.len()).unwrap_or(u32::MAX),
            ..Tally::default()
        };
        let entries = game
            .rounds
            .iter()
            .filter_map(|round| round.entries.iter().find(|e| e.team == team.id));
        for entry in entries {
            let score = score_entry(&game.rules, entry);
            result.points = result.points.saturating_add(score.total);
            for book in score.books.iter().filter_map(BookLine::value) {
                *result
                    .books_by_type
                    .entry(book.book_type.clone())
                    .or_default() += 1;
            }
            result.went_out += u32::from(entry.went_out);
            result.went_down_first += u32::from(entry.went_down_first);
        }
        result
    }

    fn add(&mut self, other: &Tally) {
        self.games += other.games;
        self.wins += other.wins;
        self.rounds += other.rounds;
        self.points = self.points.saturating_add(other.points);
        for (book_type, n) in &other.books_by_type {
            *self.books_by_type.entry(book_type.clone()).or_default() += n;
        }
        self.went_out += other.went_out;
        self.went_down_first += other.went_down_first;
    }

    fn books(&self) -> u32 {
        self.books_by_type.values().sum()
    }

    fn player(self, player: PlayerId) -> PlayerStats {
        let books = self.books();
        PlayerStats {
            player,
            games_played: self.games,
            wins: self.wins,
            win_rate: average(f64::from(self.wins), self.games),
            rounds_played: self.rounds,
            total_points: self.points,
            avg_game_points: average(self.points as f64, self.games),
            avg_round_points: average(self.points as f64, self.rounds),
            books,
            books_by_type: self.books_by_type,
            went_out: self.went_out,
            went_down_first: self.went_down_first,
        }
    }

    fn team(self, players: Vec<PlayerId>) -> TeamStats {
        let books = self.books();
        TeamStats {
            players,
            games_played: self.games,
            wins: self.wins,
            win_rate: average(f64::from(self.wins), self.games),
            rounds_played: self.rounds,
            total_points: self.points,
            avg_game_points: average(self.points as f64, self.games),
            avg_round_points: average(self.points as f64, self.rounds),
            books,
            books_by_type: self.books_by_type,
            went_out: self.went_out,
            went_down_first: self.went_down_first,
        }
    }
}

/// Stats for every player and team in the finished games. `preset_name`
/// limits them to games played with that rule-set name.
pub fn compute_stats(games: &[Game], preset_name: Option<&str>) -> Stats {
    let mut players: BTreeMap<PlayerId, Tally> = BTreeMap::new();
    let mut teams: BTreeMap<Vec<PlayerId>, Tally> = BTreeMap::new();
    let selected = games
        .iter()
        .filter(|g| g.is_finished())
        .filter(|g| preset_name.is_none_or(|name| g.rules.name == name));

    for game in selected {
        let winners = game.winners();
        for team in &game.teams {
            let result = Tally::of_game(game, team, winners.contains(&team.id));
            for player in &team.players {
                players.entry(*player).or_default().add(&result);
            }
            let mut members = team.players.clone();
            members.sort();
            teams.entry(members).or_default().add(&result);
        }
    }

    Stats {
        players: players
            .into_iter()
            .map(|(player, tally)| tally.player(player))
            .collect(),
        teams: teams
            .into_iter()
            .map(|(members, tally)| tally.team(members))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::BookEntry;
    use crate::cards::Rank;
    use crate::ids::TeamId;
    use crate::presets::{hand_and_foot, hand_knee_and_foot};
    use crate::scoring::RoundEntry;
    use chrono::{TimeZone, Utc};

    fn now() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 2, 19, 0, 0).unwrap()
    }

    fn simple(team: TeamId, other: u32) -> RoundEntry {
        RoundEntry {
            other_table_points: other,
            ..RoundEntry::empty(team)
        }
    }

    fn sorted(mut players: Vec<PlayerId>) -> Vec<PlayerId> {
        players.sort();
        players
    }

    /// p0..p3. Game 1: A [p0, p1] beat B [p2, p3]. Game 2: the same pairs,
    /// named "Kim & Jason" [p1, p0] and "Pat & Lee" [p3, p2], tie (finished
    /// early). Game 3, [p0] vs [p1], is still in progress and is ignored.
    fn games() -> (Vec<PlayerId>, Vec<Game>) {
        let p: Vec<PlayerId> = (0..4).map(|_| PlayerId::new()).collect();

        let mut g1 = Game::new(
            hand_and_foot(),
            vec![
                Team::new("A", vec![p[0], p[1]]),
                Team::new("B", vec![p[2], p[3]]),
            ],
            now(),
        )
        .unwrap();
        let (a, b) = (g1.teams[0].id, g1.teams[1].id);
        // A: 570 (clean 8) + 390 (dirty K, two 2s) + 100 (out) + 100 (first) = 1160; B: 50.
        let first = vec![
            RoundEntry {
                books: vec![
                    BookEntry::clean(Rank::Eight),
                    BookEntry::dirty(Rank::King, 2, 0),
                ],
                went_out: true,
                went_down_first: true,
                ..RoundEntry::empty(a)
            },
            simple(b, 50),
        ];
        g1.record_round(first, now()).unwrap();
        for _ in 0..3 {
            g1.record_round(vec![simple(a, 100), simple(b, 50)], now())
                .unwrap();
        } // A 1460, B 200; finished after round 4

        let mut g2 = Game::new(
            hand_and_foot(),
            vec![
                Team::new("Kim & Jason", vec![p[1], p[0]]),
                Team::new("Pat & Lee", vec![p[3], p[2]]),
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

    fn of(stats: &Stats, player: PlayerId) -> &PlayerStats {
        stats.players.iter().find(|s| s.player == player).unwrap()
    }

    #[test]
    fn player_stats_from_finished_games_only() {
        let (p, games) = games();
        let stats = compute_stats(&games, None);
        assert_eq!(stats.players.len(), 4);

        let p0 = of(&stats, p[0]);
        assert_eq!((p0.games_played, p0.wins), (2, 2));
        assert_eq!(p0.win_rate, 1.0);
        assert_eq!(p0.rounds_played, 5);
        assert_eq!(p0.total_points, 1560); // 1460 + 100
        assert_eq!(p0.avg_game_points, 780.0);
        assert_eq!(p0.avg_round_points, 312.0);
        assert_eq!(p0.books, 2);
        assert_eq!(
            p0.books_by_type,
            BTreeMap::from([(BookTypeId::new("clean"), 1), (BookTypeId::new("dirty"), 1)])
        );
        assert_eq!((p0.went_out, p0.went_down_first), (1, 1));

        let p3 = of(&stats, p[3]);
        assert_eq!((p3.games_played, p3.wins), (2, 1)); // the tie counts as a win
        assert_eq!(p3.total_points, 300); // 200 + 100
        assert_eq!(p3.avg_game_points, 150.0);
        assert_eq!(p3.avg_round_points, 60.0);
        assert_eq!(p3.books, 0);
        assert!(p3.books_by_type.is_empty());
        assert_eq!((p3.went_out, p3.went_down_first), (0, 0));
    }

    #[test]
    fn the_same_players_are_one_team_whatever_the_team_was_called() {
        let (p, games) = games();
        let stats = compute_stats(&games, None);
        assert_eq!(stats.teams.len(), 2); // game 3's teams of one aren't finished
        let first = stats
            .teams
            .iter()
            .find(|t| t.players == sorted(vec![p[0], p[1]]))
            .unwrap();
        assert_eq!((first.games_played, first.wins), (2, 2));
        assert_eq!(first.total_points, 1560);
        assert_eq!(first.avg_round_points, 312.0);
        assert_eq!(first.went_down_first, 1);
        let second = stats
            .teams
            .iter()
            .find(|t| t.players == sorted(vec![p[2], p[3]]))
            .unwrap();
        assert_eq!((second.games_played, second.wins), (2, 1));
        assert_eq!(second.win_rate, 0.5);
    }

    #[test]
    fn books_count_by_their_scored_type() {
        let (x, y) = (PlayerId::new(), PlayerId::new());
        let mut game = Game::new(
            hand_knee_and_foot(),
            vec![Team::new("X", vec![x]), Team::new("Y", vec![y])],
            now(),
        )
        .unwrap();
        let (tx, ty) = (game.teams[0].id, game.teams[1].id);
        let made = RoundEntry {
            books: vec![
                BookEntry::clean(Rank::Eight),
                BookEntry::clean(Rank::Nine),
                BookEntry::dirty(Rank::King, 2, 0),
                BookEntry::wild(4, 3),
                BookEntry::clean(Rank::Five),
                BookEntry::clean(Rank::Seven),
            ],
            went_out: true,
            ..RoundEntry::empty(tx)
        };
        game.record_round(vec![made, RoundEntry::empty(ty)], now())
            .unwrap();
        game.finish(now()).unwrap();

        let stats = compute_stats(&[game], None);
        let px = of(&stats, x);
        let count = |id: &str| px.books_by_type.get(&BookTypeId::new(id)).copied();
        assert_eq!(count("clean"), Some(2));
        assert_eq!(count("dirty"), Some(1));
        assert_eq!(count("wild"), Some(1));
        assert_eq!(count("fives"), Some(1)); // a 5s book is 5s, not clean
        assert_eq!(count("sevens"), Some(1));
        assert_eq!(px.books, 6);
    }

    #[test]
    fn filter_by_preset_name() {
        let (_, games) = games();
        let hkf = compute_stats(&games, Some("Hand, Knee & Foot"));
        assert!(hkf.players.is_empty() && hkf.teams.is_empty());
        let hf = compute_stats(&games, Some("Hand & Foot"));
        assert_eq!((hf.players.len(), hf.teams.len()), (4, 2));
    }
}

//! The stats tables (spec 2026-12-06 §6): finished games only. Player rows
//! credit a team's results to each of its players; team rows group games by
//! the set of players, whatever the team was called.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use meldfelt_core::game::Game;
use meldfelt_core::ids::{BookTypeId, PlayerId};
use meldfelt_core::roster::Roster;
use meldfelt_core::stats::compute_stats;
use serde::Serialize;

use crate::format;

/// The numbers in a stats row, formatted for display.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatsCells {
    pub games: u32,
    pub wins: u32,
    /// e.g. "67%".
    pub win_rate: String,
    /// Sum of final totals, e.g. "12,480".
    pub total: String,
    /// Points per game, one decimal, e.g. "3,120.5".
    pub avg_game: String,
    /// Points per round, one decimal.
    pub avg_round: String,
    pub went_out: u32,
    pub went_down_first: u32,
    /// Books of every type together.
    pub books: u32,
    pub books_by_type: BTreeMap<BookTypeId, u32>,
}

impl StatsCells {
    /// Books of one type (0 if none were made).
    pub fn books_of(&self, book_type: &BookTypeId) -> u32 {
        self.books_by_type.get(book_type).copied().unwrap_or(0)
    }
}

/// `PlayerStats` and `TeamStats` have the same counters.
macro_rules! cells {
    ($s:expr) => {
        StatsCells {
            games: $s.games_played,
            wins: $s.wins,
            win_rate: format!("{:.0}%", $s.win_rate * 100.0),
            total: format::points($s.total_points),
            avg_game: format::one_decimal($s.avg_game_points),
            avg_round: format::one_decimal($s.avg_round_points),
            went_out: $s.went_out,
            went_down_first: $s.went_down_first,
            books: $s.books,
            books_by_type: $s.books_by_type.clone(),
        }
    };
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatsRow {
    pub player: PlayerId,
    pub name: String,
    pub archived: bool,
    pub cells: StatsCells,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TeamRow {
    /// Sorted; identifies the team.
    pub players: Vec<PlayerId>,
    /// The players' current names, sorted, joined with " & ".
    pub label: String,
    pub cells: StatsCells,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatsTables {
    pub players: Vec<StatsRow>,
    pub teams: Vec<TeamRow>,
}

fn name_of(roster: &Roster, player: PlayerId) -> String {
    roster
        .get(player)
        .map_or_else(|| "Unknown player".to_string(), |p| p.name.clone())
}

/// Most wins, then best win rate, then name (ignoring case).
fn best_first(a: (u32, f64, &str), b: (u32, f64, &str)) -> Ordering {
    b.0.cmp(&a.0)
        .then(b.1.total_cmp(&a.1))
        .then_with(|| a.2.to_lowercase().cmp(&b.2.to_lowercase()))
}

/// Both tables, best first. `rules` limits them to games played with that
/// rule-set name.
pub fn stats_tables(games: &[Game], roster: &Roster, rules: Option<&str>) -> StatsTables {
    let stats = compute_stats(games, rules);

    let mut players: Vec<(f64, StatsRow)> = stats
        .players
        .iter()
        .map(|s| {
            let row = StatsRow {
                player: s.player,
                name: name_of(roster, s.player),
                archived: roster.get(s.player).is_some_and(|p| p.archived),
                cells: cells!(s),
            };
            (s.win_rate, row)
        })
        .collect();
    players.sort_by(|(rate_a, a), (rate_b, b)| {
        best_first(
            (a.cells.wins, *rate_a, a.name.as_str()),
            (b.cells.wins, *rate_b, b.name.as_str()),
        )
    });

    let mut teams: Vec<(f64, TeamRow)> = stats
        .teams
        .iter()
        .map(|s| {
            let mut names: Vec<String> = s.players.iter().map(|p| name_of(roster, *p)).collect();
            names.sort_by_key(|n| n.to_lowercase());
            let row = TeamRow {
                players: s.players.clone(),
                label: names.join(" & "),
                cells: cells!(s),
            };
            (s.win_rate, row)
        })
        .collect();
    teams.sort_by(|(rate_a, a), (rate_b, b)| {
        best_first(
            (a.cells.wins, *rate_a, a.label.as_str()),
            (b.cells.wins, *rate_b, b.label.as_str()),
        )
    });

    StatsTables {
        players: players.into_iter().map(|(_, row)| row).collect(),
        teams: teams.into_iter().map(|(_, row)| row).collect(),
    }
}

/// One column per book type for the finished games played with `rules`:
/// the most recently finished game's types in its order, then any others in
/// the order first seen going back in time, each labelled from the newest
/// game that has it. Empty for all games together (one "Books" column then).
pub fn book_columns(games: &[Game], rules: Option<&str>) -> Vec<(BookTypeId, String)> {
    let Some(name) = rules else {
        return Vec::new();
    };
    let mut finished: Vec<&Game> = games
        .iter()
        .filter(|g| g.is_finished() && g.rules.name == name)
        .collect();
    finished.sort_by_key(|g| std::cmp::Reverse(g.finished_at));
    let mut columns: Vec<(BookTypeId, String)> = Vec::new();
    for game in finished {
        for book_type in &game.rules.book_types {
            if !columns.iter().any(|(id, _)| *id == book_type.id) {
                columns.push((book_type.id.clone(), book_type.label.clone()));
            }
        }
    }
    columns
}

/// The rule-set names of finished games, for the game-type choice.
pub fn rules_played(games: &[Game]) -> Vec<String> {
    games
        .iter()
        .filter(|g| g.is_finished())
        .map(|g| g.rules.name.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The rule-set name with the most finished games (a tie goes to the first
/// name alphabetically), or `None` before any game is finished.
pub fn most_played(games: &[Game]) -> Option<String> {
    let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
    for game in games.iter().filter(|g| g.is_finished()) {
        *counts.entry(game.rules.name.as_str()).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))
        .map(|(name, _)| name.to_string())
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, Utc};
    use meldfelt_core::book::BookEntry;
    use meldfelt_core::cards::Rank;
    use meldfelt_core::game::Team;
    use meldfelt_core::presets::{hand_and_foot, hand_knee_and_foot};
    use meldfelt_core::rules::{BookKind, BookType, RuleSet, SpecialRank};
    use meldfelt_core::scoring::RoundEntry;

    use super::*;

    /// A one-round finished game in which the first team makes a clean and
    /// a dirty book and goes out: 570 + 380 + 100 = 1,050 to 0.
    fn finished_teams(rules: RuleSet, teams: Vec<Team>) -> Game {
        let mut game = Game::new(rules, teams, Utc::now()).unwrap();
        let ids = game.team_ids();
        let mut entries: Vec<RoundEntry> = ids.iter().map(|t| RoundEntry::empty(*t)).collect();
        entries[0].books = vec![
            BookEntry::clean(Rank::King),
            BookEntry::dirty(Rank::Queen, 1, 0),
        ];
        entries[0].went_out = true;
        game.record_round(entries, Utc::now()).unwrap();
        game.finish(Utc::now()).unwrap();
        game
    }

    /// The same, one player per team.
    fn finished(rules: RuleSet, players: [PlayerId; 2]) -> Game {
        finished_teams(
            rules,
            players.iter().map(|p| Team::new("", vec![*p])).collect(),
        )
    }

    /// A one-round finished game in which nobody scores.
    fn finished_empty(rules: RuleSet, players: [PlayerId; 2]) -> Game {
        let teams = players.iter().map(|p| Team::new("", vec![*p])).collect();
        let mut game = Game::new(rules, teams, Utc::now()).unwrap();
        let entries = game.team_ids().into_iter().map(RoundEntry::empty).collect();
        game.record_round(entries, Utc::now()).unwrap();
        game.finish(Utc::now()).unwrap();
        game
    }

    #[test]
    fn player_rows_rank_winners_first_with_totals_averages_and_books() {
        let mut roster = Roster::default();
        let ann = roster.add("Ann", Utc::now()).unwrap();
        let bo = roster.add("Bo", Utc::now()).unwrap();
        roster.set_archived(bo, true).unwrap();
        let games = vec![
            finished(hand_and_foot(), [ann, bo]),
            finished(hand_and_foot(), [bo, ann]),
            finished(hand_and_foot(), [ann, bo]),
        ];

        let rows = stats_tables(&games, &roster, None).players;
        assert_eq!(rows[0].name, "Ann");
        let cells = &rows[0].cells;
        assert_eq!((cells.games, cells.wins), (3, 2));
        assert_eq!(cells.win_rate, "67%");
        assert_eq!(cells.total, "2,100");
        assert_eq!(cells.avg_game, "700.0");
        assert_eq!(cells.avg_round, "700.0");
        assert_eq!(cells.went_out, 2);
        assert_eq!(cells.books, 4);
        assert_eq!(cells.books_of(&BookTypeId::new("clean")), 2);
        assert_eq!(cells.books_of(&BookTypeId::new("wild")), 0);
        assert_eq!(rows[1].name, "Bo");
        assert!(rows[1].archived);

        let hkf = stats_tables(&games, &roster, Some("Hand, Knee & Foot"));
        assert!(hkf.players.is_empty() && hkf.teams.is_empty());
    }

    #[test]
    fn team_rows_group_the_same_players_under_any_team_name() {
        let mut roster = Roster::default();
        let [bo, ann, cy, di] =
            ["Bo", "Ann", "Cy", "Di"].map(|n| roster.add(n, Utc::now()).unwrap());
        let games = vec![
            finished_teams(
                hand_and_foot(),
                vec![
                    Team::new("Sharks", vec![bo, ann]),
                    Team::new("Jets", vec![cy, di]),
                ],
            ),
            finished_teams(
                hand_and_foot(),
                vec![
                    Team::new("Jets", vec![di, cy]),
                    Team::new("Ann & Bo", vec![ann, bo]),
                ],
            ),
        ];
        let teams = stats_tables(&games, &roster, None).teams;
        let labels: Vec<&str> = teams.iter().map(|t| t.label.as_str()).collect();
        // One win each, so the same rate: ordered by label.
        assert_eq!(labels, ["Ann & Bo", "Cy & Di"]);
        assert_eq!((teams[0].cells.games, teams[0].cells.wins), (2, 1));
        let mut pair = vec![ann, bo];
        pair.sort();
        assert_eq!(teams[0].players, pair);
    }

    #[test]
    fn book_columns_follow_the_newest_rules_then_older_types() {
        let (a, b) = (PlayerId::new(), PlayerId::new());
        let mut older_rules = hand_knee_and_foot();
        older_rules.book_types[3].label = "Fives".to_string();
        older_rules.book_types.push(BookType {
            id: BookTypeId::new("aces"),
            label: "Aces".to_string(),
            color: "red".to_string(),
            points: 1000,
            kind: BookKind::Special,
            allow_wilds: false,
        });
        older_rules.special_ranks.push(SpecialRank {
            rank: Rank::Ace,
            book_type: BookTypeId::new("aces"),
        });
        let mut older = finished_empty(older_rules, [a, b]);
        older.finished_at = Some(Utc::now() - Duration::days(1));
        let newer = finished_empty(hand_knee_and_foot(), [a, b]);
        let games = vec![older, newer, finished_empty(hand_and_foot(), [a, b])];

        let columns = book_columns(&games, Some("Hand, Knee & Foot"));
        let labels: Vec<&str> = columns.iter().map(|(_, label)| label.as_str()).collect();
        assert_eq!(labels, ["Clean", "Dirty", "Wild", "5s", "7s", "Aces"]);
        assert_eq!(columns[3].0, BookTypeId::new("fives"));
        let hf = book_columns(&games, Some("Hand & Foot"));
        assert_eq!(hf.len(), 2);
        assert!(book_columns(&games, None).is_empty());
    }

    #[test]
    fn most_played_counts_finished_games() {
        let (a, b) = (PlayerId::new(), PlayerId::new());
        assert_eq!(most_played(&[]), None);
        let unfinished = Game::new(
            hand_knee_and_foot(),
            vec![Team::new("", vec![a]), Team::new("", vec![b])],
            Utc::now(),
        )
        .unwrap();
        let games = vec![
            finished_empty(hand_knee_and_foot(), [a, b]),
            finished_empty(hand_and_foot(), [a, b]),
            finished_empty(hand_and_foot(), [a, b]),
            unfinished.clone(),
            unfinished,
        ];
        assert_eq!(most_played(&games).as_deref(), Some("Hand & Foot"));
        // One each: the first name alphabetically.
        assert_eq!(most_played(&games[..2]).as_deref(), Some("Hand & Foot"));
    }

    #[test]
    fn rules_played_lists_finished_games_only_once() {
        let mut roster = Roster::default();
        let ann = roster.add("Ann", Utc::now()).unwrap();
        let bo = roster.add("Bo", Utc::now()).unwrap();
        let unfinished = Game::new(
            hand_knee_and_foot(),
            vec![Team::new("", vec![ann]), Team::new("", vec![bo])],
            Utc::now(),
        )
        .unwrap();
        let games = vec![
            finished(hand_and_foot(), [ann, bo]),
            finished(hand_and_foot(), [ann, bo]),
            unfinished,
        ];
        assert_eq!(rules_played(&games), ["Hand & Foot"]);
    }
}

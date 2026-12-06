//! The stats table (spec §6): finished games only, credited to every player
//! on a team.

use std::collections::BTreeSet;

use hkf_core::game::Game;
use hkf_core::ids::PlayerId;
use hkf_core::roster::Roster;
use hkf_core::stats::compute_stats;
use serde::Serialize;

use crate::format;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatsRow {
    pub player: PlayerId,
    pub name: String,
    pub archived: bool,
    pub games: u32,
    pub wins: u32,
    /// e.g. "67%".
    pub win_rate: String,
    /// Points per round, rounded, e.g. "1,240".
    pub avg_round: String,
    /// One decimal, e.g. "3.5".
    pub books_per_game: String,
    pub went_out: u32,
    pub went_down_first: u32,
}

/// Best first: most wins, then best win rate, then name.
pub fn stats_rows(games: &[Game], roster: &Roster, rules: Option<&str>) -> Vec<StatsRow> {
    let mut rows: Vec<(f64, StatsRow)> = compute_stats(games, rules)
        .players
        .into_iter()
        .map(|s| {
            let player = roster.get(s.player);
            let row = StatsRow {
                player: s.player,
                name: player.map_or_else(|| "Unknown player".to_string(), |p| p.name.clone()),
                archived: player.is_some_and(|p| p.archived),
                games: s.games_played,
                wins: s.wins,
                win_rate: format!("{:.0}%", s.win_rate * 100.0),
                avg_round: format::points(s.avg_round_points.round() as i64),
                books_per_game: format!(
                    "{:.1}",
                    f64::from(s.books) / f64::from(s.games_played.max(1))
                ),
                went_out: s.went_out,
                went_down_first: s.went_down_first,
            };
            (s.win_rate, row)
        })
        .collect();
    rows.sort_by(|(rate_a, a), (rate_b, b)| {
        b.wins
            .cmp(&a.wins)
            .then(rate_b.total_cmp(rate_a))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    rows.into_iter().map(|(_, row)| row).collect()
}

/// The rule-set names of finished games, for the stats filter.
pub fn rules_played(games: &[Game]) -> Vec<String> {
    games
        .iter()
        .filter(|g| g.is_finished())
        .map(|g| g.rules.name.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use hkf_core::book::BookEntry;
    use hkf_core::cards::Rank;
    use hkf_core::game::Team;
    use hkf_core::presets::{hand_and_foot, hand_knee_and_foot};
    use hkf_core::rules::RuleSet;
    use hkf_core::scoring::RoundEntry;

    use super::*;

    /// A one-round finished game in which the first team makes a clean and a dirty book and goes out.
    fn finished(rules: RuleSet, teams: [PlayerId; 2]) -> Game {
        let teams = teams.iter().map(|p| Team::new("", vec![*p])).collect();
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

    #[test]
    fn rows_rank_winners_first_and_filter_by_rules() {
        let mut roster = Roster::default();
        let ann = roster.add("Ann", Utc::now()).unwrap();
        let bo = roster.add("Bo", Utc::now()).unwrap();
        roster.set_archived(bo, true).unwrap();
        let games = vec![
            finished(hand_and_foot(), [ann, bo]),
            finished(hand_and_foot(), [bo, ann]),
            finished(hand_and_foot(), [ann, bo]),
        ];

        let rows = stats_rows(&games, &roster, None);
        assert_eq!(rows[0].name, "Ann");
        assert_eq!((rows[0].games, rows[0].wins), (3, 2));
        assert_eq!(rows[0].win_rate, "67%");
        assert_eq!(rows[0].books_per_game, "1.3");
        assert_eq!(rows[0].went_out, 2);
        assert!(rows[1].archived);

        assert!(stats_rows(&games, &roster, Some("Hand, Knee & Foot")).is_empty());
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

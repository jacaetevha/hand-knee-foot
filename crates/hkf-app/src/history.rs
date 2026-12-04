//! History rows (spec §8.6): one line per saved game, most recently played first.

use chrono::Local;
use hkf_core::game::Game;
use hkf_core::ids::GameId;
use hkf_core::roster::Roster;
use serde::Serialize;

use crate::format;
use crate::session::{round_progress, team_label};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HistoryRow {
    pub id: GameId,
    /// The day the game started, in local time, e.g. "Dec 3, 2026".
    pub date: String,
    pub rules: String,
    pub finished: bool,
    /// "Finished" or the round in progress, e.g. "Round 2 of 4".
    pub status: String,
    /// Ranked, best first.
    pub teams: Vec<HistoryTeam>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct HistoryTeam {
    pub name: String,
    pub total: String,
    /// Only finished games have winners.
    pub winner: bool,
}

pub fn history_rows(games: &[Game], roster: &Roster) -> Vec<HistoryRow> {
    let mut games: Vec<&Game> = games.iter().collect();
    games.sort_by_key(|g| std::cmp::Reverse(g.updated_at));
    games
        .into_iter()
        .map(|game| {
            let finished = game.is_finished();
            let winners = if finished { game.winners() } else { Vec::new() };
            let teams = game
                .standings()
                .iter()
                .filter_map(|s| {
                    let team = game.teams.iter().find(|t| t.id == s.team)?;
                    Some(HistoryTeam {
                        name: team_label(team, roster),
                        total: format::points(s.total),
                        winner: winners.contains(&s.team),
                    })
                })
                .collect();
            HistoryRow {
                id: game.id,
                date: game
                    .created_at
                    .with_timezone(&Local)
                    .format("%b %-d, %Y")
                    .to_string(),
                rules: game.rules.name.clone(),
                finished,
                status: if finished {
                    "Finished".to_string()
                } else {
                    round_progress(game)
                },
                teams,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, Utc};
    use hkf_core::book::BookEntry;
    use hkf_core::cards::Rank;
    use hkf_core::game::Team;
    use hkf_core::presets::hand_and_foot;
    use hkf_core::scoring::RoundEntry;

    use super::*;

    fn game(roster: &mut Roster, names: [&str; 2]) -> Game {
        let teams = names
            .iter()
            .map(|n| Team::new("", vec![roster.add(n, Utc::now()).unwrap()]))
            .collect();
        Game::new(hand_and_foot(), teams, Utc::now()).unwrap()
    }

    #[test]
    fn newest_first_with_status_ranking_and_winners() {
        let mut roster = Roster::default();
        let mut old = game(&mut roster, ["Ann", "Bo"]);
        let mut new = game(&mut roster, ["Cy", "Di"]);
        old.updated_at = Utc::now() - Duration::days(2);

        let teams = new.team_ids();
        let mut entries: Vec<RoundEntry> = teams.iter().map(|t| RoundEntry::empty(*t)).collect();
        entries[1].books.push(BookEntry::clean(Rank::King));
        new.record_round(entries, Utc::now()).unwrap();
        new.finish(Utc::now()).unwrap();

        let rows = history_rows(&[old.clone(), new.clone()], &roster);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, new.id);
        assert!(rows[0].finished);
        assert_eq!(rows[0].status, "Finished");
        // Di's team made a book, so it is ranked first and won.
        assert_eq!(rows[0].teams[0].name, "Di");
        assert!(rows[0].teams[0].winner);
        assert!(!rows[0].teams[1].winner);

        assert_eq!(rows[1].status, "Round 1 of 4");
        assert!(rows[1].teams.iter().all(|t| !t.winner));
        assert_eq!(rows[1].rules, "Hand & Foot");
        let year = old
            .created_at
            .with_timezone(&Local)
            .format("%Y")
            .to_string();
        assert!(rows[1].date.ends_with(&year), "{}", rows[1].date);
    }
}

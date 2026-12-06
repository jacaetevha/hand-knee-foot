//! Round summary: animated round scores and new standings → Continue, the
//! optional-round prompt, or the winner (spec §8.5).

use chrono::Utc;
use dioxus::prelude::*;
use meldfelt_core::game::{Game, GamePhase};
use meldfelt_core::ids::{GameId, TeamId};

use crate::app::Route;
use crate::model::format;
use crate::model::session::team_label;
use crate::screens::scoreboard::Standings;
use crate::screens::{ConflictResolver, LoadFailed, use_game};
use crate::state::use_app;

const TROPHY: &str = r#"   ___________
  '._==_==_=_.'
  .-\:      /-.
 | (|:.     |) |
  '-|:.     |-'
    \::.    /
     '::. .'
       ) (
     _.' '._
    `"""""""`"#;

#[component]
pub fn RoundSummary(id: GameId, index: usize) -> Element {
    let app = use_app();
    let handle = use_game(id);

    let game = match &*handle.session.read() {
        Ok(session) => session.game.clone(),
        Err(message) => return rsx! { LoadFailed { message: message.clone() } },
    };
    if index >= game.rounds.len() {
        return rsx! { LoadFailed { message: format!("Round {} hasn't been played yet.", index + 1) } };
    }
    let finish = move |_| {
        handle.apply(app, |g| g.finish(Utc::now()));
    };

    rsx! {
        main { class: "page",
            if game.is_finished() {
                Winner { game: game.clone() }
            }
            div { class: "page-header",
                h2 { "Round {index + 1}" }
            }
            RoundScores { game: game.clone(), index }
            h3 { "Standings" }
            Standings { game: game.clone(), animate: true }
            div { class: "row",
                match game.phase() {
                    GamePhase::NeedsRound { index: next } => rsx! {
                        Link { class: "button primary big", to: Route::ScoreRound { id, index: next }, "Score round {next + 1}" }
                        Link { class: "button", to: Route::Scoreboard { id }, "Scoreboard" }
                    },
                    GamePhase::OptionalRound { index: next } => rsx! {
                        p { class: "muted", "The required rounds are done. Play the optional round {next + 1}?" }
                        Link { class: "button primary big", to: Route::ScoreRound { id, index: next }, "Play round {next + 1}" }
                        button { class: "big", onclick: finish, "Finish the game" }
                    },
                    GamePhase::Finished => rsx! {
                        Link { class: "button primary big", to: Route::NewGame {}, "New game" }
                        Link { class: "button", to: Route::Scoreboard { id }, "Scoreboard" }
                        Link { class: "button", to: Route::Home {}, "Home" }
                    },
                }
            }
            ConflictResolver { handle, on_resolved: |_| {} }
        }
    }
}

#[component]
fn RoundScores(game: Game, index: usize) -> Element {
    let app = use_app();
    let roster = app.roster.read().roster.clone();
    // (team, name, round total, black-3 meld points)
    let mut rows: Vec<(TeamId, String, i64, i64)> = game
        .teams
        .iter()
        .map(|t| {
            let score = game.round_score(index, t.id);
            let total = score.as_ref().map_or(0, |s| s.total);
            let black_threes = score.map_or(0, |s| s.black_three_meld);
            (t.id, team_label(t, &roster), total, black_threes)
        })
        .collect();
    rows.sort_by_key(|(_, _, total, _)| std::cmp::Reverse(*total));
    rsx! {
        div { class: "grid",
            for (team, name, total, black_threes) in rows {
                div { key: "{team}", class: "card reveal",
                    span { class: "muted", "{name}" }
                    span {
                        class: if total < 0 { "round-total num neg" } else { "round-total num" },
                        "{format::signed(total)}"
                    }
                    if black_threes != 0 {
                        span { class: "faint", "Black 3s {format::signed(black_threes)}" }
                    }
                }
            }
        }
    }
}

#[component]
fn Winner(game: Game) -> Element {
    let app = use_app();
    let roster = app.roster.read().roster.clone();
    let winners: Vec<String> = game
        .winners()
        .iter()
        .filter_map(|id| {
            game.teams
                .iter()
                .find(|t| t.id == *id)
                .map(|t| team_label(t, &roster))
        })
        .collect();
    let headline = match winners.as_slice() {
        [one] => format!("Winner: {one}"),
        many => format!("It's a tie: {}", many.join(" and ")),
    };
    rsx! {
        section { class: "card hero winner reveal",
            pre { class: "ascii", "aria-hidden": "true", "{TROPHY}" }
            h1 { "{headline}" }
            p { class: "muted", "{game.rules.name} · {game.rounds.len()} rounds" }
        }
    }
}

#[cfg(test)]
mod tests {
    use meldfelt_core::book::BookEntry;
    use meldfelt_core::cards::Rank;
    use meldfelt_core::presets::{hand_and_foot, hand_knee_and_foot};
    use meldfelt_core::scoring::RoundEntry;

    use crate::testing::{play_round, render_route, saved_game, temp_store};

    #[test]
    fn summary_after_the_last_round_crowns_the_winner() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        for _ in 0..4 {
            play_round(&store, game.id, |i| RoundEntry {
                books: if i == 0 {
                    vec![BookEntry::clean(Rank::Ace)]
                } else {
                    vec![]
                },
                ..RoundEntry::empty(teams[i])
            });
        }
        let html = render_route(&store, &format!("/game/{}/summary/3", game.id));
        assert!(html.contains("Winner: Ann & Bo"), "{html}");
        assert!(
            html.contains("Round 4"),
            "the last round's scores are shown too: {html}"
        );
        assert!(html.contains("New game"), "{html}");
    }

    #[test]
    fn summary_offers_the_optional_round() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_knee_and_foot());
        let teams = game.team_ids();
        for _ in 0..4 {
            play_round(&store, game.id, |i| RoundEntry::empty(teams[i]));
        }
        let html = render_route(&store, &format!("/game/{}/summary/3", game.id));
        assert!(html.contains("Play round 5"), "{html}");
        assert!(html.contains("Finish the game"), "{html}");
    }

    #[test]
    fn the_summary_shows_black_threes_melded() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        play_round(&store, game.id, |i| RoundEntry {
            books: if i == 0 {
                vec![
                    BookEntry::clean(Rank::Ace),
                    BookEntry::dirty(Rank::King, 1, 0),
                ]
            } else {
                vec![]
            },
            went_out: i == 0,
            black_threes_melded: if i == 0 { 4 } else { 0 },
            ..RoundEntry::empty(teams[i])
        });
        let html = render_route(&store, &format!("/game/{}/summary/0", game.id));
        assert!(html.contains("Black 3s +220"), "{html}");
    }
}

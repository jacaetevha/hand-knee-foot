//! Scoreboard: standings, round grid, next round, finish (spec §8.3).

use chrono::Utc;
use dioxus::prelude::*;
use meldfelt_core::game::{Game, GamePhase};
use meldfelt_core::ids::GameId;

use crate::app::Route;
use crate::model::format;
use crate::model::session::{player_names, round_progress, team_label};
use crate::screens::{ConflictResolver, LoadFailed, use_game};
use crate::state::use_app;

/// Remounts the screen for another game or after an import: `use_game`
/// loads once per mounted screen. The key must be on a child in a list:
/// Dioxus compares keys only between list siblings, never on a component's
/// root node, so don't "simplify" the `for` away.
#[component]
pub fn Scoreboard(id: GameId) -> Element {
    let imports = use_app().imports;
    let key = format!("{id}-{imports}");
    rsx! {
        for key in std::iter::once(key) {
            ScoreboardScreen { key: "{key}", id }
        }
    }
}

#[component]
fn ScoreboardScreen(id: GameId) -> Element {
    let app = use_app();
    let handle = use_game(id);
    let mut confirm_finish = use_signal(|| false);
    let nav = use_navigator();

    let game = match &*handle.session.read() {
        Ok(session) => session.game.clone(),
        Err(message) => return rsx! { LoadFailed { message: message.clone() } },
    };
    let phase = game.phase();
    let finish = move |_| {
        confirm_finish.set(false);
        if handle.apply(app, |g| g.finish(Utc::now())) {
            // Finishing early still ends on the winner screen (spec §8.5).
            let last = handle
                .session
                .peek()
                .as_ref()
                .map_or(0, |s| s.game.rounds.len().saturating_sub(1));
            nav.push(Route::RoundSummary { id, index: last });
        }
    };

    rsx! {
        main { class: "page",
            div { class: "page-header",
                div { class: "stack",
                    h1 { "{game.rules.name}" }
                    MetaStrip { game: game.clone() }
                }
                div { class: "row",
                    match phase {
                        GamePhase::NeedsRound { index } => rsx! {
                            Link { class: "button primary big", to: Route::ScoreRound { id, index }, "Score round {index + 1}" }
                        },
                        GamePhase::OptionalRound { index } => rsx! {
                            Link { class: "button primary big", to: Route::ScoreRound { id, index }, "Play round {index + 1} (optional)" }
                        },
                        GamePhase::Finished => rsx! { span { class: "tag success", "Finished" } },
                    }
                    if phase != GamePhase::Finished && !game.rounds.is_empty() {
                        if confirm_finish() {
                            span { class: "muted", "Finish now?" }
                            button { class: "danger", onclick: finish, "Yes, finish" }
                            button { onclick: move |_| confirm_finish.set(false), "Keep playing" }
                        } else {
                            button { onclick: move |_| confirm_finish.set(true), "Finish game" }
                        }
                    }
                }
            }
            Standings { game: game.clone() }
            if !game.rounds.is_empty() {
                RoundGrid { game: game.clone() }
            }
            ConflictResolver {
                handle,
                on_resolved: move |mine: bool| {
                    // "Overwrite with mine" after a Finish conflict still ends
                    // on the winner screen.
                    let finished = handle.session.peek().as_ref().is_ok_and(|s| s.game.is_finished());
                    if mine && finished {
                        let last = handle.session.peek().as_ref().map_or(0, |s| s.game.rounds.len().saturating_sub(1));
                        nav.push(Route::RoundSummary { id, index: last });
                    }
                },
            }
        }
    }
}

#[component]
fn MetaStrip(game: Game) -> Element {
    let progress = round_progress(&game);
    rsx! {
        div { class: "meta-strip",
            strong { "{progress}" }
            span { strong { "{game.decks()}" } " decks" }
            if let Some(rule) = game.current_round_rule() {
                span { "Meld minimum " strong { "{format::points(rule.meld_minimum.into())}" } }
            }
        }
    }
}

/// Ranked teams, leader glowing. Shared with the round summary, which
/// animates them in (`animate`).
#[component]
pub fn Standings(game: Game, #[props(default)] animate: bool) -> Element {
    let app = use_app();
    let roster = app.roster.read().roster.clone();
    let finished = game.is_finished();
    let has_scores = !game.rounds.is_empty();
    rsx! {
        div { class: "standings",
            for standing in game.standings() {
                if let Some(team) = game.teams.iter().find(|t| t.id == standing.team) {
                    div {
                        key: "{team.id}",
                        class: format!(
                            "standing{}{}",
                            if has_scores && standing.rank == 1 { " leader" } else { "" },
                            if animate { " reveal" } else { "" },
                        ),
                        span { class: "rank", if finished && standing.rank == 1 { "🏆" } else { "{standing.rank}" } }
                        div {
                            div { class: "team-name", "{team_label(team, &roster)}" }
                            if player_names(&roster, &team.players) != team_label(team, &roster) {
                                div { class: "players", "{player_names(&roster, &team.players)}" }
                            }
                        }
                        span { class: "total num", "{format::points(standing.total)}" }
                    }
                }
            }
        }
    }
}

#[component]
fn RoundGrid(game: Game) -> Element {
    let nav = use_navigator();
    let app = use_app();
    let roster = app.roster.read().roster.clone();
    let id = game.id;
    rsx! {
        section { class: "card",
            div { class: "card-title",
                h3 { "Rounds" }
                span { class: "faint", "Click a round to fix it." }
            }
            table { class: "rounds",
                thead {
                    tr {
                        th { "Round" }
                        for team in game.teams.iter() {
                            th { key: "{team.id}", "{team_label(team, &roster)}" }
                        }
                    }
                }
                tbody {
                    for index in 0..game.rounds.len() {
                        tr {
                            key: "{index}",
                            title: "Edit round {index + 1}",
                            onclick: move |_| { nav.push(Route::ScoreRound { id, index }); },
                            // A real link too, so the keyboard can reach it; it
                            // stops the click so the row doesn't navigate twice.
                            td {
                                Link {
                                    to: Route::ScoreRound { id, index },
                                    onclick: move |e: MouseEvent| e.stop_propagation(),
                                    "Round {index + 1}"
                                }
                            }
                            for team in game.teams.iter() {
                                {
                                    let score = game.round_score(index, team.id);
                                    let total = score.as_ref().map_or(0, |s| s.total);
                                    let black_threes = score.map_or(0, |s| s.black_three_meld);
                                    rsx! {
                                        td {
                                            key: "{team.id}",
                                            class: if total < 0 { "neg" } else { "" },
                                            title: if black_threes != 0 { "Includes black 3s {format::signed(black_threes)}" },
                                            "{format::signed(total)}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                tfoot {
                    tr {
                        td { "Total" }
                        for (team, total) in game.totals() {
                            td { key: "{team}", "{format::points(total)}" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use meldfelt_core::book::BookEntry;
    use meldfelt_core::cards::Rank;
    use meldfelt_core::ids::GameId;
    use meldfelt_core::presets::hand_and_foot;
    use meldfelt_core::scoring::RoundEntry;

    use crate::testing::{play_round, render_route, saved_game, temp_store};

    #[test]
    fn scoreboard_shows_standings_and_the_next_round() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        play_round(&store, game.id, |i| RoundEntry {
            books: vec![BookEntry::clean(Rank::King)],
            held_points: if i == 0 { 0 } else { 40 },
            ..RoundEntry::empty(teams[i])
        });
        let html = render_route(&store, &format!("/game/{}", game.id));
        assert!(html.contains("Score round 2"), "{html}");
        assert!(html.contains("Meld minimum"), "{html}");
        assert!(html.contains("decks"), "{html}");
        assert!(html.contains("standing leader"), "{html}");
        assert!(html.contains("570") && html.contains("530"), "{html}"); // 500 + 70, minus 40 held
        assert!(html.contains("Finish game"), "{html}");
    }

    #[test]
    fn a_missing_game_fails_gently() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, &format!("/game/{}", GameId::new()));
        assert!(html.contains("Couldn't open this game"), "{html}");
    }

    #[test]
    fn a_round_with_black_threes_says_so_on_its_cell() {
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
            black_threes_melded: if i == 0 { 3 } else { 0 },
            ..RoundEntry::empty(teams[i])
        });
        let html = render_route(&store, &format!("/game/{}", game.id));
        assert!(html.contains(r#"title="Includes black 3s +115""#), "{html}");
        // Cells without black 3s get no empty title.
        assert!(!html.contains(r#"title="""#), "{html}");
    }
}

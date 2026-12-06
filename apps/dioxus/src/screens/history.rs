//! History: every saved game, newest first; open or delete (spec §8.6).

use dioxus::prelude::*;
use meldfelt_core::error::StoreError;
use meldfelt_core::ids::GameId;

use crate::app::Route;
use crate::model::history::{HistoryRow, history_rows};
use crate::screens::list_games;
use crate::state::use_app;

#[component]
pub fn History() -> Element {
    let mut app = use_app();
    let mut games = use_signal(move || list_games(&mut app));
    // The game whose Delete was clicked, waiting for "Delete" / "Keep".
    let mut confirming = use_signal(|| None::<GameId>);

    let mut delete = move |id: GameId| {
        match app.store().delete_game(id) {
            // Already gone (another window deleted it): the same outcome.
            Ok(()) | Err(StoreError::NotFound(_)) => {
                games.write().retain(|g| g.id != id);
                app.info("Game deleted.");
            }
            Err(e) => app.error(format!("Couldn't delete the game: {e}")),
        }
        confirming.set(None);
    };

    let roster = app.roster.read().roster.clone();
    let rows = history_rows(&games.read(), &roster);

    rsx! {
        main { class: "page",
            div { class: "page-header",
                h1 { "History" }
                Link { class: "button primary", to: Route::NewGame {}, "New game" }
            }
            if rows.is_empty() {
                div { class: "card",
                    h2 { "No games yet" }
                    p { class: "muted", "Finished and in-progress games show up here." }
                }
            }
            for row in rows {
                HistoryCard {
                    key: "{row.id}",
                    confirming: confirming() == Some(row.id),
                    on_delete: move |id| {
                        if confirming() == Some(id) { delete(id) } else { confirming.set(Some(id)) }
                    },
                    on_keep: move |_| confirming.set(None),
                    row,
                }
            }
        }
    }
}

#[component]
fn HistoryCard(
    row: HistoryRow,
    confirming: bool,
    on_delete: EventHandler<GameId>,
    on_keep: EventHandler<()>,
) -> Element {
    let id = row.id;
    rsx! {
        div { class: "card history-row",
            div { class: "card-title",
                div {
                    h3 { "{row.rules}" }
                    span { class: "muted", "{row.date}" }
                }
                span { class: if row.finished { "tag success" } else { "tag" }, "{row.status}" }
            }
            div { class: "history-teams",
                for team in row.teams {
                    span { class: if team.winner { "winner-name" } else { "" },
                        if team.winner { "🏆 " }
                        "{team.name} "
                        strong { class: "num", "{team.total}" }
                    }
                }
            }
            div { class: "row",
                Link { class: "button primary", to: Route::Scoreboard { id },
                    if row.finished { "View" } else { "Resume" }
                }
                if confirming {
                    span { class: "error", "Delete this game for good?" }
                    button { class: "danger", onclick: move |_| on_delete.call(id), "Delete" }
                    button { class: "ghost", onclick: move |_| on_keep.call(()), "Keep" }
                } else {
                    button { class: "ghost", onclick: move |_| on_delete.call(id), "Delete…" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use meldfelt_core::presets::hand_and_foot;

    use crate::testing::{render_route, saved_game, temp_store};

    #[test]
    fn history_lists_saved_games() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let html = render_route(&store, "/history");
        assert!(html.contains("Hand & Foot"), "{html}");
        assert!(html.contains("Round 1 of 4"), "{html}");
        assert!(html.contains("Ann & Bo"), "{html}");
        assert!(html.contains(&format!("/game/{}", game.id)), "{html}");
        assert!(html.contains("Delete…"), "{html}");
    }

    #[test]
    fn history_without_games_says_so() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/history");
        assert!(html.contains("No games yet"), "{html}");
    }
}

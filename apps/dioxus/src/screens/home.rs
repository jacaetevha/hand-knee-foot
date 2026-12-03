//! Home: Resume card and New Game (spec §8.1).

use dioxus::prelude::*;
use hkf_core::game::Game;

use crate::app::Route;
use crate::model::format;
use crate::model::session::{latest_in_progress, round_progress, team_label};
use crate::state::use_app;

#[component]
pub fn Home() -> Element {
    let mut app = use_app();
    let games = use_hook(move || match app.store().list_games() {
        Ok(listing) => {
            for file in &listing.quarantined {
                app.error(format!(
                    "A saved game was unreadable and was set aside as {file}."
                ));
            }
            if !listing.newer.is_empty() && !*app.warned_newer_games.peek() {
                app.warned_newer_games.set(true);
                app.error(format!(
                    "{} saved game(s) are from a newer version of the app and are hidden.",
                    listing.newer.len()
                ));
            }
            listing
                .items
                .into_iter()
                .map(|loaded| loaded.value)
                .collect::<Vec<Game>>()
        }
        Err(e) => {
            app.error(format!("Couldn't list saved games: {e}"));
            Vec::new()
        }
    });
    let resume = latest_in_progress(&games).cloned();

    rsx! {
        main { class: "page",
            section { class: "home-hero",
                pre { class: "ascii", "aria-hidden": "true",
    "┌─────┐┌─────┐┌─────┐\n│A    ││K    ││Q    │\n│  ♠  ││  ♥  ││  ♣  │\n│    A││    K││    Q│\n└─────┘└─────┘└─────┘"
                }
                h1 { "Hand, Knee & Foot" }
                p { class: "muted", "Score Hand & Foot and Hand, Knee & Foot without the scratch pad." }
            }
            div { class: "columns",
                if let Some(game) = resume {
                    ResumeCard { game }
                }
                div { class: "card",
                    h2 { "New game" }
                    p { class: "muted", "Pick the rules, seat the players, and deal." }
                    div { class: "row",
                        Link { class: "button primary big", to: Route::NewGame {}, "New game" }
                    }
                }
            }
        }
    }
}

#[component]
fn ResumeCard(game: Game) -> Element {
    let app = use_app();
    let progress = round_progress(&game);
    let roster = app.roster.read().roster.clone();
    let rows: Vec<(String, String)> = game
        .standings()
        .iter()
        .filter_map(|s| {
            let team = game.teams.iter().find(|t| t.id == s.team)?;
            Some((team_label(team, &roster), format::points(s.total)))
        })
        .collect();

    rsx! {
        div { class: "card hero",
            div { class: "card-title",
                h2 { "Resume" }
                span { class: "tag", "{progress}" }
            }
            p { class: "muted", "{game.rules.name}" }
            div { class: "stack",
                for (name, total) in rows {
                    div { class: "stepper-row",
                        span { "{name}" }
                        strong { class: "num", "{total}" }
                    }
                }
            }
            div { class: "row",
                Link { class: "button primary big", to: Route::Scoreboard { id: game.id }, "Resume" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use hkf_core::presets::hand_and_foot;

    use crate::testing::{render_route, render_route_full, saved_game, temp_store};

    #[test]
    fn home_without_games_offers_a_new_game() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/");
        assert!(html.contains("New game"), "{html}");
        assert!(!html.contains("Resume"), "{html}");
        // The theme and fonts are in the document.
        let full = render_route_full(&store, "/");
        assert!(full.contains("--accent: #d4af37"));
        assert!(full.contains("data:font/woff2;base64,"));
    }

    #[test]
    fn home_resumes_the_game_in_progress() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let html = render_route(&store, "/");
        assert!(html.contains("Resume"), "{html}");
        assert!(html.contains(&format!("/game/{}", game.id)), "{html}");
        assert!(html.contains("Round 1 of 4"), "{html}");
    }
}

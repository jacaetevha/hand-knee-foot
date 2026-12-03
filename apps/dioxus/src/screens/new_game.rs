//! New Game: rule set → team layout → seats → Start (spec §8.2).

use chrono::Utc;
use dioxus::prelude::*;
use hkf_core::game::Game;
use hkf_core::rules::RuleSet;

use crate::components::inputs::Stepper;
use crate::components::player_picker::PlayerPicker;
use crate::model::session::GameSession;
use crate::model::setup::{LAYOUTS, MAX_PER_TEAM, MAX_TEAMS, NewGameDraft};
use crate::routes::Route;
use crate::state::use_app;

#[component]
pub fn NewGame() -> Element {
    let mut app = use_app();
    let nav = use_navigator();
    let presets: Vec<RuleSet> = use_hook(move || match app.store().list_presets() {
        Ok(listing) => {
            for file in &listing.quarantined {
                app.error(format!(
                    "A rule set was unreadable and was set aside as {file}."
                ));
            }
            listing.items
        }
        Err(e) => {
            app.error(format!("Couldn't list rule sets: {e}"));
            hkf_core::presets::builtin_presets()
        }
    });
    let mut draft = use_signal(|| {
        let mut draft = NewGameDraft::new(2, 2);
        draft.preset = presets.first().map(|p| p.id.clone());
        draft
    });
    // Set on the first click so a double click can't create two games.
    let mut starting = use_signal(|| false);

    let start = {
        let presets = presets.clone();
        move |_| {
            if starting() {
                return;
            }
            starting.set(true);
            let current = draft.read().clone();
            let store = app.store();
            let roster = app.roster.read().roster.clone();
            let Some(rules) = presets
                .iter()
                .find(|p| Some(&p.id) == current.preset.as_ref())
                .cloned()
            else {
                starting.set(false);
                return;
            };
            let result = current
                .build_teams(&roster)
                .map_err(str::to_string)
                .and_then(|teams| Game::new(rules, teams, Utc::now()).map_err(|e| e.to_string()))
                .and_then(|game| GameSession::create(&store, game).map_err(|e| e.to_string()));
            match result {
                Ok(session) => {
                    nav.push(Route::Scoreboard {
                        id: session.game.id,
                    });
                }
                Err(message) => {
                    starting.set(false);
                    app.error(message);
                }
            }
        }
    };

    let current = draft.read().clone();
    let layout = current.layout();
    let individuals = current.individuals();
    let problems = current.problems();
    let ready = problems.is_empty() && !starting();
    let seated: Vec<_> = current.seated().into_iter().collect();
    let roster = app.roster.read().roster.clone();
    let team_count = current.teams.len();

    rsx! {
        main { class: "page",
            div { class: "page-header",
                h1 { "New game" }
                Link { class: "button ghost", to: Route::Home {}, "Cancel" }
            }

            section { class: "card",
                h3 { "1. Rules" }
                div { class: "row",
                    for preset in presets.iter().cloned() {
                        button {
                            key: "{preset.id}",
                            class: if current.preset.as_ref() == Some(&preset.id) { "selected" } else { "" },
                            onclick: move |_| draft.write().preset = Some(preset.id.clone()),
                            "{preset.name}"
                        }
                    }
                }
            }

            section { class: "card",
                h3 { "2. Teams" }
                div { class: "row",
                    for (label, teams, per_team) in LAYOUTS {
                        button {
                            class: if layout == Some((teams, per_team)) { "selected" } else { "" },
                            onclick: move |_| draft.write().set_layout(teams, per_team),
                            "{label}"
                        }
                    }
                }
                div { class: "row",
                    button {
                        disabled: team_count >= MAX_TEAMS,
                        onclick: move |_| draft.write().add_team(),
                        if individuals { "＋ Add a player" } else { "＋ Add a team" }
                    }
                    span { class: "faint", "Change a team's size below for uneven teams." }
                }
            }

            section { class: "card",
                h3 { "3. Players" }
                p { class: "muted", "Type to find someone, or add a new player right here." }
                div { class: "columns",
                    for (team_index , team) in current.teams.iter().enumerate() {
                        div { key: "{team_index}", class: "stack",
                            div { class: "stepper-row",
                                input {
                                    "aria-label": "Team {team_index + 1} name",
                                    placeholder: "{current.team_name(team_index, &roster)}",
                                    value: "{team.name}",
                                    oninput: move |e| draft.write().teams[team_index].name = e.value(),
                                }
                                if team_count > 2 {
                                    button {
                                        class: "ghost",
                                        "aria-label": "Remove team {team_index + 1}",
                                        onclick: move |_| draft.write().remove_team(team_index),
                                        "✕"
                                    }
                                }
                            }
                            div { class: "stepper-row",
                                span { class: "muted", "Players" }
                                Stepper {
                                    value: team.seats.len() as u32,
                                    min: 1,
                                    max: MAX_PER_TEAM as u32,
                                    label: "players on team {team_index + 1}",
                                    on_change: move |n: u32| draft.write().set_seats(team_index, n as usize),
                                }
                            }
                            for (seat_index , seat) in team.seats.iter().enumerate() {
                                PlayerPicker {
                                    key: "{team_index}-{seat_index}",
                                    label: if individuals { format!("Player {}", team_index + 1) } else { format!("Team {} player {}", team_index + 1, seat_index + 1) },
                                    selected: *seat,
                                    taken: seated.clone(),
                                    on_select: move |player| draft.write().seat(team_index, seat_index, player),
                                }
                            }
                        }
                    }
                }
            }

            div { class: "row",
                button {
                    class: "primary big",
                    disabled: !ready,
                    onclick: start,
                    if starting() { "Starting…" } else { "Start game" }
                }
                for problem in problems {
                    span { class: "muted", "{problem}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{render_route, temp_store};

    #[test]
    fn new_game_lists_both_presets_and_seats() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/new");
        assert!(html.contains(">Hand & Foot<"), "{html}");
        assert!(html.contains("Knee"), "{html}");
        assert!(html.contains("Team 2 player 2"), "{html}");
        assert!(html.contains("2 teams of 3"), "{html}");
        assert!(html.contains("Add a team"), "{html}");
        assert!(html.contains("Fill every seat."), "{html}");
    }
}

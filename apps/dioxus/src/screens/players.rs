//! Players & Stats: the roster and the stats table (spec §6, §8.7).

use chrono::Utc;
use dioxus::prelude::*;
use hkf_core::ids::PlayerId;
use hkf_core::roster::Player;

use crate::model::stats::{rules_played, stats_rows};
use crate::screens::list_games;
use crate::state::use_app;

#[component]
pub fn Players() -> Element {
    let mut app = use_app();
    let games = use_hook(move || list_games(&mut app));
    let mut new_name = use_signal(String::new);
    // The player being renamed, and the name typed so far.
    let mut renaming = use_signal(|| None::<(PlayerId, String)>);
    let mut rules_filter = use_signal(String::new);

    let mut add = move || {
        let name = new_name.peek().trim().to_string();
        if name.is_empty() {
            return;
        }
        if app
            .change_roster(|roster| roster.add(&name, Utc::now()))
            .is_some()
        {
            new_name.set(String::new());
        }
    };
    let mut save_rename = move || {
        let Some((id, name)) = renaming.peek().clone() else {
            return;
        };
        if app
            .change_roster(|roster| roster.rename(id, &name))
            .is_some()
        {
            renaming.set(None);
        }
    };

    let roster = app.roster.read().roster.clone();
    let mut active: Vec<Player> = roster.active().cloned().collect();
    active.sort_by_key(|p| p.name.to_lowercase());
    let mut archived: Vec<Player> = roster
        .players
        .iter()
        .filter(|p| p.archived)
        .cloned()
        .collect();
    archived.sort_by_key(|p| p.name.to_lowercase());
    let filter = rules_filter();
    let rows = stats_rows(
        &games,
        &roster,
        (!filter.is_empty()).then_some(filter.as_str()),
    );
    let rules_names = rules_played(&games);

    rsx! {
        main { class: "page",
            div { class: "page-header", h1 { "Players & Stats" } }

            section { class: "card",
                h2 { "Players" }
                form {
                    class: "row",
                    onsubmit: move |e| {
                        e.prevent_default();
                        add();
                    },
                    input {
                        "aria-label": "New player's name",
                        placeholder: "New player's name",
                        value: "{new_name}",
                        oninput: move |e| new_name.set(e.value()),
                    }
                    button { class: "primary", r#type: "submit", disabled: new_name().trim().is_empty(), "Add player" }
                }
                if active.is_empty() {
                    p { class: "muted", "No players yet. Add them here or while starting a game." }
                }
                div { class: "stack",
                    for player in active {
                        div { key: "{player.id}", class: "stepper-row player-row",
                            if let Some((_, name)) = renaming().filter(|(id, _)| *id == player.id) {
                                form {
                                    class: "row",
                                    onsubmit: move |e| {
                                        e.prevent_default();
                                        save_rename();
                                    },
                                    input {
                                        "aria-label": "New name for {player.name}",
                                        value: "{name}",
                                        oninput: move |e| renaming.set(Some((player.id, e.value()))),
                                    }
                                    button { class: "primary", r#type: "submit", "Save" }
                                    button { class: "ghost", r#type: "button", onclick: move |_| renaming.set(None), "Cancel" }
                                }
                            } else {
                                span { "{player.name}" }
                                div { class: "row",
                                    button {
                                        class: "ghost",
                                        onclick: move |_| renaming.set(Some((player.id, player.name.clone()))),
                                        "Rename"
                                    }
                                    button {
                                        class: "ghost",
                                        title: "Hide from new games; stats and history keep them",
                                        onclick: move |_| { app.change_roster(|r| r.set_archived(player.id, true)); },
                                        "Archive"
                                    }
                                }
                            }
                        }
                    }
                }
                if !archived.is_empty() {
                    details {
                        summary { class: "muted", "Archived players ({archived.len()})" }
                        div { class: "stack",
                            for player in archived {
                                div { key: "{player.id}", class: "stepper-row player-row",
                                    span { class: "muted", "{player.name}" }
                                    button {
                                        class: "ghost",
                                        onclick: move |_| { app.change_roster(|r| r.set_archived(player.id, false)); },
                                        "Restore"
                                    }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "card",
                div { class: "card-title",
                    h2 { "Stats" }
                    select {
                        "aria-label": "Rules",
                        value: "{filter}",
                        onchange: move |e| rules_filter.set(e.value()),
                        option { value: "", "All rules" }
                        for name in rules_names {
                            option { value: "{name}", "{name}" }
                        }
                    }
                }
                if rows.is_empty() {
                    p { class: "muted", "Stats appear once a game is finished." }
                } else {
                    div { class: "table-scroll",
                        table { class: "stats",
                            thead {
                                tr {
                                    th { "Player" }
                                    th { "Games" }
                                    th { "Wins" }
                                    th { "Win rate" }
                                    th { title: "Average points per round", "Avg round" }
                                    th { "Books / game" }
                                    th { "Went out" }
                                    th { "Down first" }
                                }
                            }
                            tbody {
                                for row in rows {
                                    tr { key: "{row.player}",
                                        td {
                                            "{row.name}"
                                            if row.archived { span { class: "faint", " (archived)" } }
                                        }
                                        td { "{row.games}" }
                                        td { "{row.wins}" }
                                        td { "{row.win_rate}" }
                                        td { "{row.avg_round}" }
                                        td { "{row.books_per_game}" }
                                        td { "{row.went_out}" }
                                        td { "{row.went_down_first}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use hkf_core::presets::hand_and_foot;
    use hkf_core::scoring::RoundEntry;

    use crate::model::session::GameSession;
    use crate::testing::{play_round, render_route, saved_game, temp_store};

    #[test]
    fn players_lists_the_roster_and_finished_game_stats() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/players");
        assert!(html.contains("No players yet"), "{html}");
        assert!(
            html.contains("Stats appear once a game is finished"),
            "{html}"
        );

        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        play_round(&store, game.id, |i| RoundEntry::empty(teams[i]));
        let mut session = GameSession::load(&store, game.id).unwrap();
        session.update(&store, |g| g.finish(Utc::now())).unwrap();

        let html = render_route(&store, "/players");
        for name in ["Ann", "Bo", "Cy", "Di"] {
            assert!(html.contains(&format!(">{name}<")), "{name}: {html}");
        }
        assert!(html.contains("Win rate"), "{html}");
        assert!(
            html.contains(">Hand & Foot<"),
            "the filter offers it: {html}"
        );
        // A tie: everyone shares the win.
        assert!(html.contains(">100%<"), "{html}");
    }
}

//! Players & Stats: the roster and the stats tables (spec §6, §8.7; rules-and-stats spec §6.4).

use chrono::Utc;
use dioxus::prelude::*;
use hkf_core::ids::{BookTypeId, PlayerId};
use hkf_core::roster::Player;

use crate::model::stats::{StatsCells, book_columns, most_played, rules_played, stats_tables};
use crate::screens::list_games;
use crate::state::use_app;

#[component]
pub fn Players() -> Element {
    let mut app = use_app();
    let games = use_hook(move || list_games(&mut app));
    let mut new_name = use_signal(String::new);
    // The player being renamed, and the name typed so far.
    let mut renaming = use_signal(|| None::<(PlayerId, String)>);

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
    // The game type picked this run; until then the most played one.
    // "" is All games.
    let chosen = app.stats_rules.read().clone();
    let filter = chosen.unwrap_or_else(|| most_played(&games).unwrap_or_default());
    let rules = (!filter.is_empty()).then_some(filter.as_str());
    let tables = stats_tables(&games, &roster, rules);
    let columns = book_columns(&games, rules);
    let player_rows: Vec<TableRow> = tables
        .players
        .into_iter()
        .map(|row| TableRow {
            key: row.player.to_string(),
            label: row.name,
            archived: row.archived,
            cells: row.cells,
        })
        .collect();
    let team_rows: Vec<TableRow> = tables
        .teams
        .into_iter()
        .map(|row| TableRow {
            key: row
                .players
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("+"),
            label: row.label,
            archived: false,
            cells: row.cells,
        })
        .collect();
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
                        "aria-label": "Game type",
                        onchange: move |e| app.stats_rules.set(Some(e.value())),
                        option { value: "", selected: filter.is_empty(), "All games" }
                        for name in rules_names {
                            option { value: "{name}", selected: name == filter, "{name}" }
                        }
                    }
                }
                if player_rows.is_empty() {
                    p { class: "muted", "Stats appear once a game is finished." }
                } else {
                    StatsTable { first: "Player", rows: player_rows, columns: columns.clone() }
                    h3 { "Teams" }
                    StatsTable { first: "Team", rows: team_rows, columns }
                }
            }
        }
    }
}

/// One row of a stats table.
#[derive(Debug, Clone, PartialEq)]
struct TableRow {
    key: String,
    label: String,
    archived: bool,
    cells: StatsCells,
}

/// The player or team table: the counts, then one column per book type
/// (one "Books" column when `columns` is empty, i.e. All games). Scrolls
/// sideways when narrow.
#[component]
fn StatsTable(first: String, rows: Vec<TableRow>, columns: Vec<(BookTypeId, String)>) -> Element {
    rsx! {
        div { class: "table-scroll",
            table { class: "stats",
                thead {
                    tr {
                        th { "{first}" }
                        th { "Games" }
                        th { "Wins" }
                        th { "Win rate" }
                        th { title: "Total points", "Total" }
                        th { title: "Average points per game", "Avg game" }
                        th { title: "Average points per round", "Avg round" }
                        th { "Went out" }
                        th { "Down first" }
                        if columns.is_empty() {
                            th { "Books" }
                        }
                        for (id , name) in columns.iter() {
                            th { key: "{id}", title: "{name} books", "{name}" }
                        }
                    }
                }
                tbody {
                    for row in rows {
                        tr { key: "{row.key}",
                            td {
                                "{row.label}"
                                if row.archived { span { class: "faint", " (archived)" } }
                            }
                            td { "{row.cells.games}" }
                            td { "{row.cells.wins}" }
                            td { "{row.cells.win_rate}" }
                            td { "{row.cells.total}" }
                            td { "{row.cells.avg_game}" }
                            td { "{row.cells.avg_round}" }
                            td { "{row.cells.went_out}" }
                            td { "{row.cells.went_down_first}" }
                            if columns.is_empty() {
                                td { "{row.cells.books}" }
                            }
                            for (id , _) in columns.iter() {
                                td { key: "{id}", "{row.cells.books_of(id)}" }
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
    use hkf_core::book::BookEntry;
    use hkf_core::cards::Rank;
    use hkf_core::presets::hand_and_foot;
    use hkf_core::scoring::RoundEntry;

    use crate::model::session::GameSession;
    use crate::testing::{play_round, render_route, saved_game, temp_store};

    #[test]
    fn players_lists_the_roster_and_stats_tables_for_the_most_played_type() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/players");
        assert!(html.contains("No players yet"), "{html}");
        assert!(
            html.contains("Stats appear once a game is finished"),
            "{html}"
        );

        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        // Ann & Bo: 640 (clean A) + 380 (dirty K, one 2) + 100 (out) = 1,120.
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
            ..RoundEntry::empty(teams[i])
        });
        let mut session = GameSession::load(&store, game.id).unwrap();
        session.update(&store, |g| g.finish(Utc::now())).unwrap();

        let html = render_route(&store, "/players");
        for name in ["Ann", "Bo", "Cy", "Di"] {
            assert!(html.contains(&format!(">{name}<")), "{name}: {html}");
        }
        for text in [
            "Win rate",
            ">Total<",
            "Avg game",
            "Avg round",
            ">Teams<",
            ">Ann & Bo<",
            ">Cy & Di<",
            ">Clean<",
            ">Dirty<",
            ">100%<",
            ">1,120<",
            ">All games<",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
        // Hand & Foot is the most played type: it's picked, and books get a
        // column per type.
        assert!(
            html.contains(r#"<option value="Hand & Foot" selected=true>"#),
            "{html}"
        );
        assert!(!html.contains(">Books<"), "{html}");
    }
}

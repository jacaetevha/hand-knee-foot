//! A visual-review tool, not a check: writes each screen, with a game in
//! progress, as a standalone HTML file to open in any browser. Run with
//! `MELDFELT_SNAPSHOT_DIR=/some/dir cargo test -p meldfelt write_snapshots -- --ignored`.

use chrono::Utc;
use meldfelt_core::book::BookEntry;
use meldfelt_core::cards::Rank;
use meldfelt_core::presets::{hand_and_foot, hand_knee_and_foot};
use meldfelt_core::scoring::RoundEntry;

use crate::model::session::GameSession;
use crate::testing::{play_round, render_route_full, saved_game, temp_store};

#[test]
#[ignore]
fn write_snapshots() {
    let out = std::path::PathBuf::from(
        std::env::var("MELDFELT_SNAPSHOT_DIR").expect("set MELDFELT_SNAPSHOT_DIR"),
    );
    std::fs::create_dir_all(&out).unwrap();
    let (_dir, store) = temp_store();

    let game = saved_game(&store, hand_knee_and_foot());
    let teams = game.team_ids();
    play_round(&store, game.id, |i| RoundEntry {
        books: if i == 0 {
            vec![
                BookEntry::clean(Rank::King),
                BookEntry::dirty(Rank::Eight, 2, 1),
                BookEntry::wild(5, 2),
                BookEntry::clean(Rank::Five),
                BookEntry::clean(Rank::Seven),
            ]
        } else {
            vec![
                BookEntry::clean(Rank::Ace),
                BookEntry::dirty(Rank::Nine, 1, 0),
            ]
        },
        red_threes_laid: 1,
        other_table_points: 85,
        held_points: if i == 0 { 0 } else { 120 },
        went_down_first: i == 1,
        went_out: i == 0,
        ..RoundEntry::empty(teams[i])
    });
    play_round(&store, game.id, |i| RoundEntry {
        books: vec![BookEntry::clean(Rank::Queen)],
        held_points: if i == 0 { 35 } else { 0 },
        ..RoundEntry::empty(teams[i])
    });

    // A finished game (for History and Stats), custom rules and a theme.
    let done = saved_game(&store, hand_and_foot());
    let done_teams = done.team_ids();
    play_round(&store, done.id, |i| RoundEntry {
        // Going out in Hand & Foot needs a clean and a dirty book; and 5
        // decks hold only 20 Jacks, so no third Jack book.
        books: if i == 0 {
            vec![
                BookEntry::clean(Rank::Jack),
                BookEntry::dirty(Rank::Queen, 1, 0),
            ]
        } else {
            vec![BookEntry::clean(Rank::Jack)]
        },
        went_out: i == 0,
        black_threes_melded: if i == 0 { 3 } else { 0 },
        ..RoundEntry::empty(done_teams[i])
    });
    GameSession::load(&store, done.id)
        .unwrap()
        .update(&store, |g| g.finish(Utc::now()))
        .unwrap();
    let house = hand_knee_and_foot().duplicate("House rules");
    store
        .save_preset(&house, &meldfelt_core::store::Revision::absent())
        .unwrap();
    store
        .import_theme(
            "harbor.css",
            "/* @name Harbor @author Kim */ :root { --bg: #1b1d2a; --bg-elevated: #262a3b; \
             --accent: #e07a5f; --accent-contrast: #1a0d08; }",
        )
        .unwrap();

    let pages = [
        ("home", "/".to_string()),
        ("new-game", "/new".to_string()),
        ("scoreboard", format!("/game/{}", game.id)),
        ("score-round", format!("/game/{}/round/0", game.id)),
        ("summary", format!("/game/{}/summary/1", game.id)),
        ("history", "/history".to_string()),
        ("players", "/players".to_string()),
        ("rules", "/rules".to_string()),
        ("rule-editor", format!("/rules/{}", house.id)),
        ("themes", "/themes".to_string()),
        ("settings", "/settings".to_string()),
    ];
    for (name, path) in pages {
        let body = render_route_full(&store, &path);
        let html = format!(
            "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><style>*{{animation:none!important}}</style></head><body>{body}</body></html>"
        );
        std::fs::write(out.join(format!("{name}.html")), html).unwrap();
    }
}

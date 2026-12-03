//! A visual-review tool, not a check: writes each screen, with a game in
//! progress, as a standalone HTML file to open in any browser. Run with
//! `HKF_SNAPSHOT_DIR=/some/dir cargo test -p hkf-dioxus write_snapshots -- --ignored`.

use hkf_core::book::BookEntry;
use hkf_core::cards::Rank;
use hkf_core::presets::hand_knee_and_foot;
use hkf_core::scoring::RoundEntry;

use crate::testing::{play_round, render_route_full, saved_game, temp_store};

#[test]
#[ignore]
fn write_snapshots() {
    let out =
        std::path::PathBuf::from(std::env::var("HKF_SNAPSHOT_DIR").expect("set HKF_SNAPSHOT_DIR"));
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

    let pages = [
        ("home", "/".to_string()),
        ("new-game", "/new".to_string()),
        ("scoreboard", format!("/game/{}", game.id)),
        ("score-round", format!("/game/{}/round/0", game.id)),
        ("summary", format!("/game/{}/summary/1", game.id)),
    ];
    for (name, path) in pages {
        let body = render_route_full(&store, &path);
        let html = format!(
            "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><style>*{{animation:none!important}}</style></head><body>{body}</body></html>"
        );
        std::fs::write(out.join(format!("{name}.html")), html).unwrap();
    }
}

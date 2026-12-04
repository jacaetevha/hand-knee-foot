//! The TypeScript bindings follow the serde shapes (spec §2, §13).
#![cfg(feature = "ts")]

use hkf_core::book::BookFace;
use hkf_core::error::Field;
use hkf_core::game::Game;
use hkf_core::ids::GameId;
use hkf_core::scoring::{BookLine, RoundScore};
use hkf_core::store::Revision;
use ts_rs::TS;

#[test]
fn bindings_follow_the_serde_shapes() {
    let cfg = ts_rs::Config::new().with_large_int("number");
    let has = |ts: &str, needle: &str| {
        assert!(ts.contains(needle), "{needle:?} not in:\n{ts}");
    };

    has(
        &GameId::export_to_string(&cfg).unwrap(),
        "export type GameId = string;",
    );
    has(
        &Revision::export_to_string(&cfg).unwrap(),
        "export type Revision = string | null;",
    );
    has(
        &BookFace::export_to_string(&cfg).unwrap(),
        r#"{ "kind": "rank", "rank": Rank } | { "kind": "wild" }"#,
    );
    has(
        &BookLine::export_to_string(&cfg).unwrap(),
        r#"{ "status": "valid" } & BookValue"#,
    );
    has(
        &Field::export_to_string(&cfg).unwrap(),
        r#"{ "kind": "book", index: number, }"#,
    );
    let round_score = RoundScore::export_to_string(&cfg).unwrap();
    has(&round_score, "total: number");
    assert!(!round_score.contains("bigint"), "{round_score}");
    let game = Game::export_to_string(&cfg).unwrap();
    has(&game, "created_at: string");
    has(&game, "finished_at: string | null");
}

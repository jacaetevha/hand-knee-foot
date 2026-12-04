#![cfg(feature = "ts")]
//! The history and stats rows cross IPC as they are (spec §13); these are
//! their TypeScript shapes.

use hkf_app::history::{HistoryRow, HistoryTeam};
use hkf_app::stats::StatsRow;
use ts_rs::TS;

#[test]
fn rows_have_typescript_bindings() {
    let cfg = ts_rs::Config::new().with_large_int("number");
    let row = HistoryRow::export_to_string(&cfg).unwrap();
    let team = HistoryTeam::export_to_string(&cfg).unwrap();
    let stats = StatsRow::export_to_string(&cfg).unwrap();
    assert!(row.contains("id: GameId"), "{row}");
    assert!(row.contains("teams: Array<HistoryTeam>"), "{row}");
    assert!(team.contains("winner: boolean"), "{team}");
    assert!(stats.contains("player: PlayerId"), "{stats}");
    assert!(stats.contains("games: number"), "{stats}");
    for ts in [&row, &team, &stats] {
        assert!(!ts.contains("bigint"), "{ts}");
    }
}

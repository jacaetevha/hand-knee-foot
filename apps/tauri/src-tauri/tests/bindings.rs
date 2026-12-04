//! The TypeScript bindings in `apps/tauri/src/lib/bindings`, the presets
//! fixture in `apps/tauri/src/test/presets.json` and the labels in
//! `apps/tauri/src/lib/labels.json` must match the Rust types and `hkf-app`
//! (spec §13). `HKF_WRITE_BINDINGS=1` rewrites them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use hkf_app::history::{HistoryRow, HistoryTeam};
use hkf_app::rules_form::{kind_label, pile_label};
use hkf_app::stats::StatsRow;
use hkf_core::book::BookField;
use hkf_core::cards::{CardCounts, CardValues};
use hkf_core::error::{RulesField, ValidationIssue};
use hkf_core::game::{Game, GamePhase, Standing};
use hkf_core::presets::builtin_presets;
use hkf_core::roster::Roster;
use hkf_core::rules::{BookKind, Pile, RuleSet};
use hkf_core::scoring::RoundEntry;
use hkf_core::store::{Loaded, Revision};
use hkf_core::theme::ThemeMeta;
use hkf_tauri::change::{GameChange, RosterChange};
use hkf_tauri::error::{CommandError, ErrorDetails, ErrorKind, RulesProblem};
use hkf_tauri::view::{
    ActiveTheme, BookPreview, GameView, HistoryList, Home, NewTeam, PlayerAdded, PresetCard,
    Presets, RoundPreview, RulesList, SettingsInfo, Startup, StatsTable, TeamPreview, TeamView,
    ThemeCard, ThemeList,
};
use serde::Serialize;
use serde_json::{Map, Value, json};
use ts_rs::{Config, TS};

const REWRITE: &str = "HKF_WRITE_BINDINGS";

fn config(dir: &Path) -> Config {
    Config::new().with_large_int("number").with_out_dir(dir)
}

/// Every type that crosses IPC; their dependencies come along.
fn export(dir: &Path) {
    let cfg = config(dir);
    macro_rules! export_all {
        ($($t:ty),* $(,)?) => {
            $( <$t as TS>::export_all(&cfg).unwrap(); )*
        };
    }
    export_all!(
        Game,
        Loaded<Game>,
        Revision,
        GamePhase,
        Standing,
        Roster,
        RuleSet,
        RoundEntry,
        CardValues,
        CardCounts,
        ValidationIssue,
        BookField,
        BookKind,
        RulesField,
        CommandError,
        ErrorKind,
        ErrorDetails,
        RulesProblem,
        GameChange,
        GameView,
        TeamView,
        Startup,
        ActiveTheme,
        Home,
        Presets,
        NewTeam,
        PlayerAdded,
        RoundPreview,
        TeamPreview,
        BookPreview,
        HistoryList,
        HistoryRow,
        HistoryTeam,
        StatsTable,
        StatsRow,
        RosterChange,
        PresetCard,
        RulesList,
        ThemeMeta,
        ThemeCard,
        ThemeList,
        SettingsInfo,
        Pile,
    );
}

fn frontend(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)
}

/// File name → bytes, for every `*.ts` in `dir` (none if it doesn't exist).
fn ts_files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let Ok(entries) = fs::read_dir(dir) else {
        return BTreeMap::new();
    };
    entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "ts"))
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read(&path).unwrap())
        })
        .collect()
}

fn stale(names: &[String]) -> ! {
    panic!(
        "differing: {names:?}\nTypeScript bindings are stale: run \
         HKF_WRITE_BINDINGS=1 cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --test bindings"
    )
}

#[test]
fn bindings_are_up_to_date() {
    let tmp = tempfile::tempdir().unwrap();
    export(tmp.path());
    let fresh = ts_files(tmp.path());
    let committed_dir = frontend("src/lib/bindings");

    if std::env::var_os(REWRITE).is_some() {
        for name in ts_files(&committed_dir).keys() {
            fs::remove_file(committed_dir.join(name)).unwrap();
        }
        fs::create_dir_all(&committed_dir).unwrap();
        for (name, bytes) in &fresh {
            fs::write(committed_dir.join(name), bytes).unwrap();
        }
        return;
    }

    let committed = ts_files(&committed_dir);
    let differing: BTreeSet<&String> = fresh
        .keys()
        .chain(committed.keys())
        .filter(|name| fresh.get(*name) != committed.get(*name))
        .collect();
    if !differing.is_empty() {
        stale(&differing.into_iter().cloned().collect::<Vec<_>>());
    }
}

#[test]
fn bindings_use_numbers_not_bigint() {
    let tmp = tempfile::tempdir().unwrap();
    export(tmp.path());
    let with_bigint: Vec<String> = ts_files(tmp.path())
        .into_iter()
        .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains("bigint"))
        .map(|(name, _)| name)
        .collect();
    assert!(with_bigint.is_empty(), "bigint in {with_bigint:?}");
}

#[test]
fn presets_fixture_is_up_to_date() {
    let fresh = serde_json::to_string_pretty(&builtin_presets()).unwrap() + "\n";
    let path = frontend("src/test/presets.json");

    if std::env::var_os(REWRITE).is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, fresh).unwrap();
        return;
    }

    let committed = fs::read_to_string(&path).unwrap_or_default();
    if committed != fresh {
        stale(&["presets.json".to_string()]);
    }
}

/// `{ <serde name>: label }` for each value.
fn labels<T: Serialize + Copy>(values: &[T], label: fn(T) -> &'static str) -> Value {
    let map: Map<String, Value> = values
        .iter()
        .map(|v| {
            let name = serde_json::to_value(v)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string();
            (name, Value::from(label(*v)))
        })
        .collect();
    Value::Object(map)
}

#[test]
fn labels_fixture_is_up_to_date() {
    let kinds = [
        BookKind::Clean,
        BookKind::Dirty,
        BookKind::Wild,
        BookKind::Special,
    ];
    let piles = [Pile::Hand, Pile::Knee, Pile::Foot];
    let fresh = serde_json::to_string_pretty(&json!({
        "kinds": labels(&kinds, kind_label),
        "piles": labels(&piles, pile_label),
    }))
    .unwrap()
        + "\n";
    let path = frontend("src/lib/labels.json");

    if std::env::var_os(REWRITE).is_some() {
        fs::write(&path, fresh).unwrap();
        return;
    }

    let committed = fs::read_to_string(&path).unwrap_or_default();
    if committed != fresh {
        stale(&["labels.json".to_string()]);
    }
}

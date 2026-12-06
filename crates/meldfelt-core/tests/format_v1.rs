//! If this fails, the saved-file format changed: bump SCHEMA_VERSION and add a
//! migration instead of editing the fixtures.
//!
//! Each fixture in `tests/fixtures/v1/` is copied into a store folder, loaded
//! through the public `Store` API and saved again. The re-saved file must
//! parse to exactly the same JSON value as the fixture.

use std::fs;
use std::path::{Path, PathBuf};

use meldfelt_core::ids::{GameId, PresetId};
use meldfelt_core::store::Store;
use tempfile::TempDir;
use uuid::Uuid;

const PRESET_ID: &str = "00000000-0000-4000-8000-0000000000a1";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/v1")
        .join(name)
}

/// A store folder holding the fixture at `target` (relative to the folder).
fn store_with(name: &str, target: &str) -> (TempDir, Store, PathBuf, serde_json::Value) {
    let dir = TempDir::new().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let path = dir.path().join(target);
    fs::copy(fixture(name), &path).unwrap();
    let original = read_json(&fixture(name));
    (dir, store, path, original)
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn settings_v1_round_trips() {
    let (_dir, store, path, original) = store_with("settings.json", "settings.json");
    let (settings, quarantined) = store.load_settings().unwrap();
    assert!(quarantined.is_none());
    store.save_settings(&settings).unwrap();
    assert_eq!(read_json(&path), original);
}

#[test]
fn roster_v1_round_trips() {
    let (_dir, store, path, original) = store_with("roster.json", "roster.json");
    let (loaded, quarantined) = store.load_roster().unwrap();
    assert!(quarantined.is_none());
    assert_eq!(loaded.value.players.len(), 4);
    store.save_roster_overwrite(&loaded.value).unwrap();
    assert_eq!(read_json(&path), original);
}

#[test]
fn preset_v1_round_trips() {
    let target = format!("presets/{PRESET_ID}.json");
    let (_dir, store, path, original) = store_with("preset.json", &target);
    let listing = store.list_presets().unwrap();
    assert!(listing.quarantined.is_empty() && listing.newer.is_empty());
    let preset = listing
        .items
        .into_iter()
        .find(|p| p.id == PresetId::new(PRESET_ID))
        .expect("the custom preset is listed");
    store.save_preset_overwrite(&preset).unwrap();
    assert_eq!(read_json(&path), original);
}

#[test]
fn game_v1_round_trips() {
    let id = GameId(Uuid::from_u128(0x31));
    let target = format!("games/{id}.json");
    let (_dir, store, path, original) = store_with("game.json", &target);
    let loaded = store.load_game(id).unwrap();
    assert!(loaded.value.is_finished());
    store.save_game_overwrite(&loaded.value).unwrap();
    assert_eq!(read_json(&path), original);
}

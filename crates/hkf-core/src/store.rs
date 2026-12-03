//! Persistence in the OS data folder, shared by both apps (spec §9).
//!
//! ```text
//! <data_dir>/settings.json, roster.json, presets/<id>.json, games/<id>.json,
//!            themes/<slug>.css, quarantine/
//! ```
//! JSON files are wrapped as `{"schema_version": N, "data": ...}`.

use std::collections::HashMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use directories::ProjectDirs;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::error::{StoreError, ThemeError};
use crate::game::Game;
use crate::ids::GameId;
use crate::ids::PresetId;
use crate::presets::builtin_presets;
use crate::roster::Roster;
use crate::rules::RuleSet;
use crate::theme::{self, BUILTIN_THEME_SLUG, ThemeMeta};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Serialize)]
struct EnvelopeOut<'a, T> {
    schema_version: u32,
    data: &'a T,
}

#[derive(Deserialize)]
struct EnvelopeIn<T> {
    data: T,
}

#[derive(Deserialize)]
struct Probe {
    schema_version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub active_theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            active_theme: BUILTIN_THEME_SLUG.to_string(),
        }
    }
}

/// Result of scanning the games folder.
#[derive(Debug, Default)]
pub struct GameList {
    /// Most recently updated first.
    pub games: Vec<Game>,
    /// Files that could not be read and were moved to `quarantine/`.
    pub quarantined: Vec<String>,
    /// Files written by a newer app version, left in place.
    pub newer: Vec<String>,
}

pub struct Store {
    root: PathBuf,
    /// Content fingerprint of each file when this store last read or wrote it.
    /// `None` means the file was seen to be absent.
    seen: HashMap<PathBuf, Option<u64>>,
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Hash of a file's bytes; deterministic within a process, which is all we need.
fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// Write to a unique temp file in the same folder, fsync, then rename over `path`.
///
/// The parent directory is not fsynced: acceptable for this app, since a power
/// cut can roll back to the previous version but never leaves a torn file.
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    // On Windows an antivirus or indexer can briefly hold the target open.
    let mut retries = 0;
    loop {
        match tmp.persist(path) {
            Ok(_) => return Ok(()),
            Err(e) if is_transient_lock(&e.error) && retries < 5 => {
                retries += 1;
                thread::sleep(Duration::from_millis(25 << retries)); // 50..800 ms
                tmp = e.file;
            }
            Err(e) => return Err(e.error),
        }
    }
}

/// Access denied, or (Windows) a sharing / lock violation: usually an
/// antivirus or indexer holding the file for a moment.
fn is_transient_lock(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied
        || (cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33)))
}

/// Ids used in file names: non-empty ASCII letters, digits and dashes.
pub(crate) fn check_id(id: &str) -> Result<(), StoreError> {
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        Ok(())
    } else {
        Err(StoreError::InvalidId(id.to_string()))
    }
}

pub(crate) fn has_extension(path: &Path, ext: &str) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some(ext)
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let root = root.into();
        for dir in ["games", "presets", "themes", "quarantine"] {
            fs::create_dir_all(root.join(dir))?;
        }
        Ok(Self {
            root,
            seen: HashMap::new(),
        })
    }

    /// The OS data folder, shared by both apps.
    pub fn open_default() -> Result<Self, StoreError> {
        let dirs = ProjectDirs::from("", "", "HandKneeFoot").ok_or(StoreError::NoDataDir)?;
        Self::open(dirs.data_dir())
    }

    /// For the "open data folder" button.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Current fingerprint and bytes on disk; `None` if the file is absent.
    fn current(path: &Path) -> io::Result<Option<(u64, Vec<u8>)>> {
        match fs::read(path) {
            Ok(bytes) => Ok(Some((fingerprint(&bytes), bytes))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Read the version first; refuse newer files; then parse the envelope.
    pub(crate) fn read_versioned<T: DeserializeOwned>(
        &mut self,
        path: &Path,
    ) -> Result<T, StoreError> {
        let bytes = fs::read(path).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => StoreError::NotFound(file_label(path)),
            _ => e.into(),
        })?;
        let parse_error = |e: serde_json::Error| StoreError::Parse {
            file: file_label(path),
            message: e.to_string(),
        };
        let probe: Probe = serde_json::from_slice(&bytes).map_err(parse_error)?;
        if probe.schema_version > SCHEMA_VERSION {
            return Err(StoreError::UnsupportedSchema {
                file: file_label(path),
                found: probe.schema_version,
                supported: SCHEMA_VERSION,
            });
        }
        // Migrations from older schema versions go here once version 2 exists.
        let envelope: EnvelopeIn<T> = serde_json::from_slice(&bytes).map_err(parse_error)?;
        // Stamp exactly the bytes that were parsed.
        self.seen
            .insert(path.to_path_buf(), Some(fingerprint(&bytes)));
        Ok(envelope.data)
    }

    /// Atomic write. With `check_conflict`, refuse if the file changed on disk
    /// since this store last read or wrote it. Never replaces a file written
    /// by a newer app version.
    pub(crate) fn write_versioned<T: Serialize>(
        &mut self,
        path: &Path,
        data: &T,
        check_conflict: bool,
    ) -> Result<(), StoreError> {
        let existing = Self::current(path)?;
        // Checked first: overwriting a newer file can never succeed, so asking
        // the user about a conflict would be pointless.
        // A file whose version cannot be probed is corrupt and may be replaced.
        if let Some((_, bytes)) = &existing
            && let Ok(probe) = serde_json::from_slice::<Probe>(bytes)
            && probe.schema_version > SCHEMA_VERSION
        {
            return Err(StoreError::UnsupportedSchema {
                file: file_label(path),
                found: probe.schema_version,
                supported: SCHEMA_VERSION,
            });
        }
        if check_conflict {
            let file = file_label(path);
            let now = existing.as_ref().map(|(hash, _)| *hash);
            match (self.seen.get(path).copied(), now) {
                // We saw it, and it is gone.
                (Some(Some(_)), None) => return Err(StoreError::Deleted { file }),
                // Same content as when we last saw it.
                (Some(Some(seen)), Some(now)) if seen == now => {}
                // Changed, or created since we saw it absent (or never saw it).
                (_, Some(_)) => return Err(StoreError::Conflict { file }),
                // Absent, and expected to be (or a first save).
                (_, None) => {}
            }
        }
        let json = serde_json::to_vec_pretty(&EnvelopeOut {
            schema_version: SCHEMA_VERSION,
            data,
        })
        .map_err(io::Error::other)?;
        atomic_write(path, &json)?;
        self.seen
            .insert(path.to_path_buf(), Some(fingerprint(&json)));
        Ok(())
    }

    /// Move an unreadable file to `quarantine/` and return its name.
    pub(crate) fn quarantine(&mut self, path: &Path) -> Result<String, StoreError> {
        let name = file_label(path);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let target = self.root.join("quarantine").join(format!("{nanos}-{name}"));
        match fs::rename(path, &target) {
            Ok(()) => {}
            // Someone else already moved it.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        self.seen.insert(path.to_path_buf(), None);
        Ok(name)
    }

    /// Missing → default. Unreadable → quarantined, default, and the file name.
    fn load_or_default<T: DeserializeOwned + Default>(
        &mut self,
        path: &Path,
    ) -> Result<(T, Option<String>), StoreError> {
        match self.read_versioned(path) {
            Ok(value) => Ok((value, None)),
            Err(StoreError::NotFound(_)) => {
                self.seen.insert(path.to_path_buf(), None);
                Ok((T::default(), None))
            }
            Err(StoreError::Parse { .. }) => {
                let name = self.quarantine(path)?;
                Ok((T::default(), Some(name)))
            }
            Err(e) => Err(e),
        }
    }

    fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    fn roster_path(&self) -> PathBuf {
        self.root.join("roster.json")
    }

    /// Settings, plus the name of a quarantined file if the old one was unreadable.
    pub fn load_settings(&mut self) -> Result<(Settings, Option<String>), StoreError> {
        self.load_or_default(&self.settings_path())
    }

    /// Last write wins (settings are trivial).
    pub fn save_settings(&mut self, settings: &Settings) -> Result<(), StoreError> {
        self.write_versioned(&self.settings_path(), settings, false)
    }

    pub fn load_roster(&mut self) -> Result<(Roster, Option<String>), StoreError> {
        self.load_or_default(&self.roster_path())
    }

    /// Fails with `Conflict` if the other app changed the roster since it was
    /// loaded. The UI then offers Reload (`load_roster`) or Overwrite
    /// (`save_roster_overwrite`). Fails with `Deleted` if the file vanished;
    /// the UI offers to keep (overwrite) or discard.
    pub fn save_roster(&mut self, roster: &Roster) -> Result<(), StoreError> {
        self.write_versioned(&self.roster_path(), roster, true)
    }

    pub fn save_roster_overwrite(&mut self, roster: &Roster) -> Result<(), StoreError> {
        self.write_versioned(&self.roster_path(), roster, false)
    }

    fn game_path(&self, id: GameId) -> PathBuf {
        self.root.join("games").join(format!("{id}.json"))
    }

    pub fn list_games(&mut self) -> Result<GameList, StoreError> {
        let mut list = GameList::default();
        for entry in fs::read_dir(self.root.join("games"))? {
            let path = entry?.path();
            if !has_extension(&path, "json") {
                continue;
            }
            match self.read_versioned::<Game>(&path) {
                Ok(game) => list.games.push(game),
                Err(StoreError::Parse { .. }) => list.quarantined.push(self.quarantine(&path)?),
                Err(StoreError::UnsupportedSchema { file, .. }) => list.newer.push(file),
                Err(StoreError::NotFound(_)) => {} // removed since read_dir
                Err(e) => return Err(e),
            }
        }
        list.games.sort_by_key(|g| std::cmp::Reverse(g.updated_at));
        Ok(list)
    }

    pub fn load_game(&mut self, id: GameId) -> Result<Game, StoreError> {
        let path = self.game_path(id);
        self.read_versioned(&path)
    }

    /// Fails with `Conflict` if the other app changed this game since we last
    /// read or wrote it. The UI then offers Reload (`load_game`) or Overwrite
    /// (`save_game_overwrite`). Fails with `Deleted` if the other app removed
    /// it; the UI offers to keep (overwrite) or discard.
    pub fn save_game(&mut self, game: &Game) -> Result<(), StoreError> {
        let path = self.game_path(game.id);
        self.write_versioned(&path, game, true)
    }

    pub fn save_game_overwrite(&mut self, game: &Game) -> Result<(), StoreError> {
        let path = self.game_path(game.id);
        self.write_versioned(&path, game, false)
    }

    pub fn delete_game(&mut self, id: GameId) -> Result<(), StoreError> {
        let path = self.game_path(id);
        if !path.exists() {
            return Err(StoreError::NotFound(file_label(&path)));
        }
        fs::remove_file(&path)?;
        self.seen.insert(path, None);
        Ok(())
    }

    fn preset_path(&self, id: &PresetId) -> Result<PathBuf, StoreError> {
        check_id(id.as_str())?;
        Ok(self.root.join("presets").join(format!("{id}.json")))
    }

    fn is_builtin_preset(id: &PresetId) -> bool {
        builtin_presets().iter().any(|p| &p.id == id)
    }

    /// Built-ins first, then custom presets by name, plus any quarantined files.
    pub fn list_presets(&mut self) -> Result<(Vec<RuleSet>, Vec<String>), StoreError> {
        let mut custom = Vec::new();
        let mut quarantined = Vec::new();
        for entry in fs::read_dir(self.root.join("presets"))? {
            let path = entry?.path();
            if !has_extension(&path, "json") {
                continue;
            }
            match self.read_versioned::<RuleSet>(&path) {
                Ok(rules) => custom.push(rules),
                Err(StoreError::Parse { .. }) => quarantined.push(self.quarantine(&path)?),
                Err(StoreError::UnsupportedSchema { .. }) => {} // left for the newer app
                Err(StoreError::NotFound(_)) => {}              // removed since read_dir
                Err(e) => return Err(e),
            }
        }
        custom.sort_by_key(|r| r.name.to_lowercase());
        let mut all = builtin_presets();
        all.extend(custom);
        Ok((all, quarantined))
    }

    pub fn save_preset(&mut self, rules: &RuleSet) -> Result<(), StoreError> {
        if rules.builtin || Self::is_builtin_preset(&rules.id) {
            return Err(StoreError::BuiltinReadOnly);
        }
        rules.validate()?;
        let path = self.preset_path(&rules.id)?;
        self.write_versioned(&path, rules, false)
    }

    /// Games keep their own rules snapshot, so deleting a preset is always safe.
    pub fn delete_preset(&mut self, id: &PresetId) -> Result<(), StoreError> {
        if Self::is_builtin_preset(id) {
            return Err(StoreError::BuiltinReadOnly);
        }
        let path = self.preset_path(id)?;
        if !path.exists() {
            return Err(StoreError::NotFound(file_label(&path)));
        }
        fs::remove_file(&path)?;
        self.seen.insert(path, None);
        Ok(())
    }

    fn theme_path(&self, slug: &str) -> Result<PathBuf, StoreError> {
        check_id(slug)?;
        Ok(self.root.join("themes").join(format!("{slug}.css")))
    }

    /// The built-in theme first, then uploaded themes by name.
    pub fn list_themes(&self) -> Result<Vec<ThemeMeta>, StoreError> {
        let mut themes = Vec::new();
        for entry in fs::read_dir(self.root.join("themes"))? {
            let path = entry?.path();
            if !has_extension(&path, "css") {
                continue;
            }
            let slug = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            // The UI could neither use nor delete such a file.
            if check_id(&slug).is_err() {
                continue;
            }
            let bytes = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            let Ok(css) = String::from_utf8(bytes) else {
                continue;
            };
            let (name, author) = theme::parse_meta(&css);
            themes.push(ThemeMeta {
                name: name.unwrap_or_else(|| slug.clone()),
                slug,
                author,
                builtin: false,
            });
        }
        themes.sort_by_key(|t| t.name.to_lowercase());
        themes.insert(0, theme::builtin_theme());
        Ok(themes)
    }

    /// Validate and copy an uploaded theme. The name comes from the `@name`
    /// header, or else the file name; the slug is made unique.
    pub fn import_theme(&mut self, file_name: &str, css: &str) -> Result<ThemeMeta, StoreError> {
        theme::validate_css(css)?;
        let (name, author) = theme::parse_meta(css);
        let stem = Path::new(file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("theme");
        let name = name.unwrap_or_else(|| stem.to_string());
        let base = theme::slugify(&name);
        let mut slug = base.clone();
        let mut n = 2;
        while slug == BUILTIN_THEME_SLUG || self.theme_path(&slug)?.exists() {
            slug = format!("{base}-{n}");
            n += 1;
        }
        atomic_write(&self.theme_path(&slug)?, css.as_bytes())?;
        Ok(ThemeMeta {
            slug,
            name,
            author,
            builtin: false,
        })
    }

    /// CSS layered on top of the base stylesheet. Empty for the built-in theme.
    pub fn theme_css(&self, slug: &str) -> Result<String, StoreError> {
        if slug == BUILTIN_THEME_SLUG {
            return Ok(String::new());
        }
        let path = self.theme_path(slug)?;
        fs::read_to_string(&path).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => ThemeError::NotFound(slug.to_string()).into(),
            _ => e.into(),
        })
    }

    /// Deleting the active theme switches back to the built-in theme.
    pub fn delete_theme(&mut self, slug: &str) -> Result<(), StoreError> {
        if slug == BUILTIN_THEME_SLUG {
            return Err(ThemeError::BuiltinReadOnly.into());
        }
        let path = self.theme_path(slug)?;
        if !path.exists() {
            return Err(ThemeError::NotFound(slug.to_string()).into());
        }
        // Load settings first so an error here leaves nothing half-done.
        let (mut settings, _) = self.load_settings()?;
        fs::remove_file(&path)?;
        if settings.active_theme == slug {
            settings.active_theme = BUILTIN_THEME_SLUG.to_string();
            self.save_settings(&settings)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use tempfile::TempDir;

    fn store() -> (TempDir, Store) {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        (dir, store)
    }

    #[test]
    fn open_creates_folders() {
        let (dir, _store) = store();
        for sub in ["games", "presets", "themes", "quarantine"] {
            assert!(dir.path().join(sub).is_dir(), "{sub}");
        }
    }

    #[test]
    fn settings_default_then_round_trip() {
        let (_dir, mut store) = store();
        let (settings, quarantined) = store.load_settings().unwrap();
        assert_eq!(settings.active_theme, BUILTIN_THEME_SLUG);
        assert!(quarantined.is_none());
        store
            .save_settings(&Settings {
                active_theme: "ocean".into(),
            })
            .unwrap();
        assert_eq!(store.load_settings().unwrap().0.active_theme, "ocean");
    }

    #[test]
    fn files_are_wrapped_in_a_versioned_envelope_without_leftover_temp_files() {
        let (dir, mut store) = store();
        store.save_settings(&Settings::default()).unwrap();
        let text = fs::read_to_string(dir.path().join("settings.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["schema_version"], SCHEMA_VERSION);
        assert_eq!(value["data"]["active_theme"], BUILTIN_THEME_SLUG);
        assert!(!dir.path().join("settings.json.tmp").exists());
    }

    #[test]
    fn corrupt_settings_are_quarantined_and_defaulted() {
        let (dir, mut store) = store();
        fs::write(dir.path().join("settings.json"), "garbage").unwrap();
        let (settings, quarantined) = store.load_settings().unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(quarantined.as_deref(), Some("settings.json"));
        assert!(quarantine_has(dir.path(), "-settings.json"));
        assert!(!dir.path().join("settings.json").exists());
    }

    #[test]
    fn newer_schema_is_refused_and_left_in_place() {
        let (dir, mut store) = store();
        fs::write(
            dir.path().join("settings.json"),
            r#"{"schema_version": 99, "data": {}}"#,
        )
        .unwrap();
        let err = store.load_settings().unwrap_err();
        assert!(
            matches!(err, StoreError::UnsupportedSchema { found: 99, .. }),
            "{err}"
        );
        assert!(dir.path().join("settings.json").exists());
    }

    #[test]
    fn roster_round_trip() {
        let (_dir, mut store) = store();
        let (mut roster, _) = store.load_roster().unwrap();
        assert!(roster.players.is_empty());
        roster.add("Jason", Utc::now()).unwrap();
        store.save_roster(&roster).unwrap();
        assert_eq!(store.load_roster().unwrap().0, roster);
    }

    use crate::game::{Game, Team};
    use crate::ids::PlayerId;
    use crate::presets::hand_and_foot;

    fn sample_game() -> Game {
        let teams = vec![
            Team::new("A", vec![PlayerId::new()]),
            Team::new("B", vec![PlayerId::new()]),
        ];
        Game::new(hand_and_foot(), teams, Utc::now()).unwrap()
    }

    /// Rewrite a game file with different (valid) content, as another app would.
    fn change_as_other_app(path: &Path) {
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        let name = value["data"]["teams"][0]["name"]
            .as_str()
            .unwrap()
            .to_string();
        value["data"]["teams"][0]["name"] = format!("{name}x").into();
        fs::write(path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    }

    fn quarantine_has(root: &Path, suffix: &str) -> bool {
        fs::read_dir(root.join("quarantine"))
            .unwrap()
            .any(|e| e.unwrap().file_name().to_string_lossy().ends_with(suffix))
    }

    #[test]
    fn games_round_trip_list_and_delete() {
        let (_dir, mut store) = store();
        let mut older = sample_game();
        older.updated_at = Utc::now() - chrono::Duration::hours(1);
        let newer = sample_game();
        store.save_game(&older).unwrap();
        store.save_game(&newer).unwrap();
        assert_eq!(store.load_game(newer.id).unwrap(), newer);
        let list = store.list_games().unwrap();
        let ids: Vec<_> = list.games.iter().map(|g| g.id).collect();
        assert_eq!(ids, vec![newer.id, older.id]); // most recently updated first
        store.delete_game(older.id).unwrap();
        assert_eq!(store.list_games().unwrap().games.len(), 1);
        assert!(matches!(
            store.delete_game(older.id),
            Err(StoreError::NotFound(_))
        ));
    }

    #[test]
    fn list_quarantines_corrupt_games_and_skips_newer_ones() {
        let (dir, mut store) = store();
        store.save_game(&sample_game()).unwrap();
        fs::write(dir.path().join("games/broken.json"), "not json").unwrap();
        fs::write(
            dir.path().join("games/future.json"),
            r#"{"schema_version": 2, "data": {}}"#,
        )
        .unwrap();
        let list = store.list_games().unwrap();
        assert_eq!(list.games.len(), 1);
        assert_eq!(list.quarantined, vec!["broken.json".to_string()]);
        assert_eq!(list.newer, vec!["future.json".to_string()]);
        assert!(quarantine_has(dir.path(), "-broken.json"));
        assert!(dir.path().join("games/future.json").exists());
    }

    #[test]
    fn saving_after_another_app_changed_the_file_is_a_conflict() {
        let (dir, mut store) = store();
        let game = sample_game();
        store.save_game(&game).unwrap();
        store.save_game(&game).unwrap(); // our own writes never conflict
        change_as_other_app(&dir.path().join(format!("games/{}.json", game.id)));
        assert!(matches!(
            store.save_game(&game),
            Err(StoreError::Conflict { .. })
        ));
        store.save_game_overwrite(&game).unwrap();
        store.save_game(&game).unwrap(); // overwrite refreshed the remembered time
    }

    #[test]
    fn reload_clears_a_conflict() {
        let (dir, mut store) = store();
        let game = sample_game();
        store.save_game(&game).unwrap();
        change_as_other_app(&dir.path().join(format!("games/{}.json", game.id)));
        let reloaded = store.load_game(game.id).unwrap();
        store.save_game(&reloaded).unwrap();
    }

    use crate::presets::{HAND_AND_FOOT_ID, hand_knee_and_foot};

    #[test]
    fn presets_list_builtins_first_then_custom() {
        let (_dir, mut store) = store();
        let custom = hand_knee_and_foot().duplicate("Grandma's rules");
        store.save_preset(&custom).unwrap();
        let (presets, quarantined) = store.list_presets().unwrap();
        let names: Vec<&str> = presets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            ["Hand & Foot", "Hand, Knee & Foot", "Grandma's rules"]
        );
        assert!(quarantined.is_empty());
        assert_eq!(presets[2], custom);
    }

    #[test]
    fn builtin_presets_are_read_only() {
        let (_dir, mut store) = store();
        assert!(matches!(
            store.save_preset(&hand_and_foot()),
            Err(StoreError::BuiltinReadOnly)
        ));
        let mut sneaky = hand_and_foot().duplicate("x");
        sneaky.id = crate::ids::PresetId::new(HAND_AND_FOOT_ID);
        assert!(matches!(
            store.save_preset(&sneaky),
            Err(StoreError::BuiltinReadOnly)
        ));
        let id = crate::ids::PresetId::new(HAND_AND_FOOT_ID);
        assert!(matches!(
            store.delete_preset(&id),
            Err(StoreError::BuiltinReadOnly)
        ));
    }

    #[test]
    fn invalid_presets_are_not_saved_and_presets_can_be_deleted() {
        let (_dir, mut store) = store();
        let mut bad = hand_and_foot().duplicate("Bad");
        bad.rounds.clear();
        assert!(matches!(store.save_preset(&bad), Err(StoreError::Rules(_))));
        let good = hand_and_foot().duplicate("Good");
        store.save_preset(&good).unwrap();
        store.delete_preset(&good.id).unwrap();
        assert_eq!(store.list_presets().unwrap().0.len(), 2);
        assert!(matches!(
            store.delete_preset(&good.id),
            Err(StoreError::NotFound(_))
        ));
    }

    use crate::error::ThemeError;

    const OCEAN: &str = "/* @name Ocean  @author Kim */\n:root { --bg: #001122; }";

    #[test]
    fn import_list_and_read_themes() {
        let (_dir, mut store) = store();
        let meta = store.import_theme("whatever.css", OCEAN).unwrap();
        assert_eq!((meta.slug.as_str(), meta.name.as_str()), ("ocean", "Ocean"));
        assert_eq!(meta.author.as_deref(), Some("Kim"));
        let second = store.import_theme("again.css", OCEAN).unwrap();
        assert_eq!(second.slug, "ocean-2");
        let plain = store.import_theme("Neon Glass.css", ":root{}").unwrap();
        assert_eq!(
            (plain.slug.as_str(), plain.name.as_str()),
            ("neon-glass", "Neon Glass")
        );

        let themes = store.list_themes().unwrap();
        let slugs: Vec<&str> = themes.iter().map(|t| t.slug.as_str()).collect();
        assert_eq!(slugs[0], BUILTIN_THEME_SLUG);
        assert_eq!(themes.len(), 4);
        assert_eq!(store.theme_css("ocean").unwrap(), OCEAN);
        assert_eq!(store.theme_css(BUILTIN_THEME_SLUG).unwrap(), "");
    }

    #[test]
    fn invalid_themes_are_rejected_and_not_saved() {
        let (_dir, mut store) = store();
        let err = store
            .import_theme("bad.css", "@import url(x.css);")
            .unwrap_err();
        assert!(matches!(
            err,
            StoreError::Theme(ThemeError::ForbiddenImport)
        ));
        assert_eq!(store.list_themes().unwrap().len(), 1);
    }

    #[test]
    fn deleting_the_active_theme_resets_to_the_builtin() {
        let (_dir, mut store) = store();
        let meta = store.import_theme("ocean.css", OCEAN).unwrap();
        store
            .save_settings(&Settings {
                active_theme: meta.slug.clone(),
            })
            .unwrap();
        store.delete_theme(&meta.slug).unwrap();
        assert_eq!(
            store.load_settings().unwrap().0.active_theme,
            BUILTIN_THEME_SLUG
        );
        assert!(matches!(
            store.delete_theme(BUILTIN_THEME_SLUG),
            Err(StoreError::Theme(ThemeError::BuiltinReadOnly))
        ));
        assert!(matches!(
            store.theme_css("ocean"),
            Err(StoreError::Theme(ThemeError::NotFound(_)))
        ));
        assert!(matches!(
            store.theme_css("../etc"),
            Err(StoreError::InvalidId(_))
        ));
    }

    #[test]
    fn invalid_utf8_game_is_quarantined_and_others_still_list() {
        let (dir, mut store) = store();
        store.save_game(&sample_game()).unwrap();
        fs::write(dir.path().join("games/bad.json"), [0xff, 0xfe]).unwrap();
        let list = store.list_games().unwrap();
        assert_eq!(list.games.len(), 1);
        assert_eq!(list.quarantined, vec!["bad.json".to_string()]);
        assert!(quarantine_has(dir.path(), "-bad.json"));
    }

    #[test]
    fn invalid_utf8_settings_default_and_quarantine() {
        let (dir, mut store) = store();
        fs::write(dir.path().join("settings.json"), [0xff, 0xfe]).unwrap();
        let (settings, quarantined) = store.load_settings().unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(quarantined.as_deref(), Some("settings.json"));
        assert!(quarantine_has(dir.path(), "-settings.json"));
    }

    #[test]
    fn a_change_with_the_same_mtime_is_still_detected() {
        let (dir, mut store) = store();
        let game = sample_game();
        store.save_game(&game).unwrap();
        let path = dir.path().join(format!("games/{}.json", game.id));
        let mtime = fs::metadata(&path).unwrap().modified().unwrap();
        change_as_other_app(&path);
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(mtime)
            .unwrap();
        assert!(matches!(
            store.save_game(&game),
            Err(StoreError::Conflict { .. })
        ));
    }

    #[test]
    fn a_game_deleted_by_the_other_app_is_reported_and_can_be_kept() {
        let (dir, mut store) = store();
        let game = sample_game();
        store.save_game(&game).unwrap();
        fs::remove_file(dir.path().join(format!("games/{}.json", game.id))).unwrap();
        assert!(matches!(
            store.save_game(&game),
            Err(StoreError::Deleted { .. })
        ));
        store.save_game_overwrite(&game).unwrap();
        store.save_game(&game).unwrap();
    }

    #[test]
    fn a_roster_created_by_the_other_app_after_we_saw_none_is_a_conflict() {
        let (dir, mut store) = store();
        let (mut roster, _) = store.load_roster().unwrap();
        let mut other = Store::open(dir.path()).unwrap();
        let (mut theirs, _) = other.load_roster().unwrap();
        theirs.add("Kim", Utc::now()).unwrap();
        other.save_roster(&theirs).unwrap();
        roster.add("Jason", Utc::now()).unwrap();
        assert!(matches!(
            store.save_roster(&roster),
            Err(StoreError::Conflict { .. })
        ));
    }

    #[test]
    fn newer_schema_files_are_never_overwritten() {
        let (dir, mut store) = store();
        let text = r#"{"schema_version": 99, "data": {}}"#;
        fs::write(dir.path().join("settings.json"), text).unwrap();
        let err = store.save_settings(&Settings::default()).unwrap_err();
        assert!(
            matches!(err, StoreError::UnsupportedSchema { found: 99, .. }),
            "{err}"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("settings.json")).unwrap(),
            text
        );
    }

    #[test]
    fn saving_leaves_no_temp_files() {
        let (dir, mut store) = store();
        for _ in 0..3 {
            store.save_settings(&Settings::default()).unwrap();
            store.save_game(&sample_game()).unwrap();
        }
        let mut top: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        top.sort();
        assert_eq!(
            top,
            ["games", "presets", "quarantine", "settings.json", "themes"]
        );
        for e in fs::read_dir(dir.path().join("games")).unwrap() {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            assert!(name.ends_with(".json"), "{name}");
        }
    }

    #[test]
    fn list_themes_skips_unusable_css_files() {
        let (dir, mut store) = store();
        store.import_theme("ocean.css", OCEAN).unwrap();
        fs::write(dir.path().join("themes/My Theme.css"), ":root{}").unwrap();
        fs::write(dir.path().join("themes/binary.css"), [0xff, 0xfe]).unwrap();
        let slugs: Vec<String> = store
            .list_themes()
            .unwrap()
            .into_iter()
            .map(|t| t.slug)
            .collect();
        assert_eq!(slugs, [BUILTIN_THEME_SLUG, "ocean"]);
    }
}

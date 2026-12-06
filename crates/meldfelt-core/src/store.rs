//! Persistence in the OS data folder (spec §9).
//!
//! ```text
//! <data_dir>/settings.json, roster.json, presets/<id>.json, games/<id>.json,
//!            themes/<slug>.css, quarantine/
//! ```
//! JSON files are wrapped as `{"schema_version": N, "data": ...}`.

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
#[cfg(test)]
use crate::theme::BUILTIN_THEMES;
use crate::theme::{self, BUILTIN_THEME_SLUG, ThemeMeta};

pub const SCHEMA_VERSION: u32 = 1;

/// The OS data folder's name before the app was renamed to Meldfelt.
const LEGACY_DATA_FOLDER: &str = "HandKneeFoot";

/// What [`migrate_data_folder`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Migration {
    /// There was no old folder, or the new one already exists.
    NotNeeded,
    Moved,
    /// The move failed (the reason); the old folder is left where it was.
    Failed(String),
}

/// Move the `old` data folder to `new`, once: only if `new` doesn't exist
/// yet and `old` does. Never deletes anything.
pub fn migrate_data_folder(old: &Path, new: &Path) -> Migration {
    if new.exists() || !old.is_dir() {
        return Migration::NotNeeded;
    }
    let moved = match new.parent() {
        Some(parent) => fs::create_dir_all(parent).and_then(|()| fs::rename(old, new)),
        None => fs::rename(old, new),
    };
    match moved {
        Ok(()) => Migration::Moved,
        Err(e) => Migration::Failed(e.to_string()),
    }
}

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

/// The exact on-disk content a value was loaded from or saved as.
/// `Revision::absent()` = the file did not exist. Only meaningful within one
/// running app; never persisted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Revision(Option<String>); // lowercase hex of the content hash (a string, so it survives JS)

impl Revision {
    pub fn absent() -> Self {
        Self(None)
    }

    pub fn is_absent(&self) -> bool {
        self.0.is_none()
    }

    fn of(bytes: &[u8]) -> Self {
        Self(Some(format!("{:016x}", fingerprint(bytes))))
    }
}

/// A value together with the revision of the file it was loaded from.
/// Pass the revision back when saving.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Loaded<T> {
    pub value: T,
    pub revision: Revision,
}

/// Result of scanning a folder of JSON files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listing<T> {
    pub items: Vec<T>,
    /// Unreadable files moved to `quarantine/`.
    pub quarantined: Vec<String>,
    /// Files written by a newer app version, left in place.
    pub newer: Vec<String>,
    /// Built-in presets whose override file was used (`list_presets` only;
    /// always empty for games).
    pub edited: Vec<PresetId>,
}

impl<T> Default for Listing<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            quarantined: Vec::new(),
            newer: Vec::new(),
            edited: Vec::new(),
        }
    }
}

/// Holds no per-file state: conflict detection uses the `Revision` the caller
/// got from its last load or save.
pub struct Store {
    root: PathBuf,
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Hash of a file's bytes; only compared within one running app.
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

/// Windows only: access denied or a sharing / lock violation, usually an
/// antivirus or indexer holding the file for a moment. On other platforms
/// `PermissionDenied` is a real error.
fn is_transient_lock(error: &io::Error) -> bool {
    cfg!(windows)
        && (error.kind() == io::ErrorKind::PermissionDenied
            || matches!(error.raw_os_error(), Some(32 | 33)))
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
        let store = Self { root };
        store.move_aside_builtin_theme_names();
        Ok(store)
    }

    /// An uploaded theme saved under a name that is now a built-in one (an
    /// "ocean.css" from before Ocean was built in) gets a free name, so it
    /// can still be used and deleted. Best effort: it stays put on error.
    fn move_aside_builtin_theme_names(&self) {
        for builtin in &theme::BUILTIN_THEMES {
            let Ok(path) = self.theme_path(builtin.slug) else {
                continue;
            };
            if !path.is_file() {
                continue;
            }
            if let Ok(slug) = self.free_theme_slug(builtin.slug)
                && let Ok(target) = self.theme_path(&slug)
            {
                let _ = fs::rename(&path, target);
            }
        }
    }

    /// `base`, or `base-2`, `base-3`…: the first that is neither built in nor
    /// an uploaded theme.
    fn free_theme_slug(&self, base: &str) -> Result<String, StoreError> {
        let mut slug = base.to_string();
        let mut n = 2;
        while theme::builtin(&slug).is_some() || self.theme_path(&slug)?.exists() {
            slug = format!("{base}-{n}");
            n += 1;
        }
        Ok(slug)
    }

    /// The OS data folder. The first time, the folder the app used before it
    /// was renamed to Meldfelt is moved there.
    pub fn open_default() -> Result<Self, StoreError> {
        let dirs = ProjectDirs::from("", "", "Meldfelt").ok_or(StoreError::NoDataDir)?;
        let new = dirs.data_dir();
        if let Some(old) = ProjectDirs::from("", "", LEGACY_DATA_FOLDER) {
            let old = old.data_dir();
            match migrate_data_folder(old, new) {
                Migration::NotNeeded => {}
                Migration::Moved => eprintln!(
                    "meldfelt: moved the data folder from {} to {}",
                    old.display(),
                    new.display()
                ),
                Migration::Failed(reason) => eprintln!(
                    "meldfelt: couldn't move the data folder from {} to {} ({reason}); \
                     starting with an empty one",
                    old.display(),
                    new.display()
                ),
            }
        }
        Self::open(new)
    }

    /// For the "open data folder" button.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Current bytes on disk; `None` if the file is absent.
    fn current(path: &Path) -> io::Result<Option<Vec<u8>>> {
        match fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// `UnsupportedSchema` if `bytes` (the contents of `path`) were written by
    /// a newer app version. A file whose version cannot be probed is corrupt
    /// and may be replaced or removed.
    fn refuse_newer(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
        match serde_json::from_slice::<Probe>(bytes) {
            Ok(probe) if probe.schema_version > SCHEMA_VERSION => {
                Err(StoreError::UnsupportedSchema {
                    file: file_label(path),
                    found: probe.schema_version,
                    supported: SCHEMA_VERSION,
                })
            }
            _ => Ok(()),
        }
    }

    /// Read the version first; refuse newer files; then parse the envelope.
    /// Returns the value and the revision of the exact bytes parsed.
    pub(crate) fn read_versioned<T: DeserializeOwned>(
        &self,
        path: &Path,
    ) -> Result<Loaded<T>, StoreError> {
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
        Ok(Loaded {
            value: envelope.data,
            revision: Revision::of(&bytes),
        })
    }

    /// Atomic write; returns the revision of what was written. With
    /// `expected`, refuse unless the file on disk is still exactly that
    /// revision (see the table below). Never replaces a file written by a
    /// newer app version.
    ///
    /// | expected | file on disk now | result      |
    /// |----------|------------------|-------------|
    /// | present  | same content     | written     |
    /// | present  | different        | `Conflict`  |
    /// | present  | absent           | `Deleted`   |
    /// | absent   | absent           | written     |
    /// | absent   | present          | `Conflict`  |
    ///
    /// The check and the rename are not atomic together: another app can still
    /// write in that tiny window. That is accepted for this app.
    pub(crate) fn write_versioned<T: Serialize>(
        &self,
        path: &Path,
        data: &T,
        expected: Option<&Revision>,
    ) -> Result<Revision, StoreError> {
        let existing = Self::current(path)?;
        // Checked first: overwriting a newer file can never succeed, so asking
        // the user about a conflict would be pointless.
        if let Some(bytes) = &existing {
            Self::refuse_newer(path, bytes)?;
        }
        if let Some(expected) = expected {
            let file = file_label(path);
            let now = existing
                .as_deref()
                .map_or_else(Revision::absent, Revision::of);
            match (expected.is_absent(), now.is_absent()) {
                (true, true) => {}
                (false, true) => return Err(StoreError::Deleted { file }),
                (_, false) if *expected == now => {}
                _ => return Err(StoreError::Conflict { file }),
            }
        }
        let json = serde_json::to_vec_pretty(&EnvelopeOut {
            schema_version: SCHEMA_VERSION,
            data,
        })
        .map_err(io::Error::other)?;
        atomic_write(path, &json)?;
        Ok(Revision::of(&json))
    }

    /// Move an unreadable file to `quarantine/` and return its name.
    pub(crate) fn quarantine(&self, path: &Path) -> Result<String, StoreError> {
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
        Ok(name)
    }

    /// Missing → default with an absent revision. Unreadable → quarantined,
    /// default with an absent revision, and the file name.
    fn load_or_default<T: DeserializeOwned + Default>(
        &self,
        path: &Path,
    ) -> Result<(Loaded<T>, Option<String>), StoreError> {
        let fresh = || Loaded {
            value: T::default(),
            revision: Revision::absent(),
        };
        match self.read_versioned(path) {
            Ok(loaded) => Ok((loaded, None)),
            Err(StoreError::NotFound(_)) => Ok((fresh(), None)),
            Err(StoreError::Parse { .. }) => {
                let name = self.quarantine(path)?;
                Ok((fresh(), Some(name)))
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
    pub fn load_settings(&self) -> Result<(Settings, Option<String>), StoreError> {
        let (loaded, quarantined) = self.load_or_default(&self.settings_path())?;
        Ok((loaded.value, quarantined))
    }

    /// Last write wins (settings are trivial).
    pub fn save_settings(&self, settings: &Settings) -> Result<(), StoreError> {
        self.write_versioned(&self.settings_path(), settings, None)
            .map(|_| ())
    }

    /// A missing roster file gives the default roster with an absent revision;
    /// an unreadable one is quarantined (its name is returned) and replaced the
    /// same way.
    pub fn load_roster(&self) -> Result<(Loaded<Roster>, Option<String>), StoreError> {
        self.load_or_default(&self.roster_path())
    }

    /// `expected` is the revision from the caller's last load or save of the
    /// roster. Fails with `Conflict` if the file changed since. The UI then
    /// offers Reload (`load_roster` again, replacing its copy and revision) or
    /// Overwrite (`save_roster_overwrite`). Fails with `Deleted` if the file
    /// vanished; the UI offers to keep (overwrite) or discard.
    /// Returns the new revision, to use for the next save.
    pub fn save_roster(
        &self,
        roster: &Roster,
        expected: &Revision,
    ) -> Result<Revision, StoreError> {
        self.write_versioned(&self.roster_path(), roster, Some(expected))
    }

    pub fn save_roster_overwrite(&self, roster: &Roster) -> Result<Revision, StoreError> {
        self.write_versioned(&self.roster_path(), roster, None)
    }

    fn game_path(&self, id: GameId) -> PathBuf {
        self.root.join("games").join(format!("{id}.json"))
    }

    /// Most recently updated first. Listing does not affect conflict detection:
    /// only the revisions the caller holds count.
    pub fn list_games(&self) -> Result<Listing<Loaded<Game>>, StoreError> {
        let mut list = Listing::default();
        for entry in fs::read_dir(self.root.join("games"))? {
            let path = entry?.path();
            if !has_extension(&path, "json") {
                continue;
            }
            match self.read_versioned::<Game>(&path) {
                Ok(game) => list.items.push(game),
                Err(StoreError::Parse { .. }) => list.quarantined.push(self.quarantine(&path)?),
                Err(StoreError::UnsupportedSchema { file, .. }) => list.newer.push(file),
                Err(StoreError::NotFound(_)) => {} // removed since read_dir
                Err(e) => return Err(e),
            }
        }
        list.items
            .sort_by_key(|g| std::cmp::Reverse(g.value.updated_at));
        Ok(list)
    }

    pub fn load_game(&self, id: GameId) -> Result<Loaded<Game>, StoreError> {
        let path = self.game_path(id);
        self.read_versioned(&path)
    }

    /// `expected` is the revision from the caller's last load or save of this
    /// game; a brand-new game passes `&Revision::absent()`. Fails with
    /// `Conflict` if the other app changed it since. The UI then offers Reload
    /// (`load_game` again, replacing its copy and revision) or Overwrite
    /// (`save_game_overwrite`). Fails with `Deleted` if the other app removed
    /// it; the UI offers to keep (overwrite) or discard.
    /// Returns the new revision, to use for the next save.
    pub fn save_game(&self, game: &Game, expected: &Revision) -> Result<Revision, StoreError> {
        let path = self.game_path(game.id);
        self.write_versioned(&path, game, Some(expected))
    }

    pub fn save_game_overwrite(&self, game: &Game) -> Result<Revision, StoreError> {
        let path = self.game_path(game.id);
        self.write_versioned(&path, game, None)
    }

    pub fn delete_game(&self, id: GameId) -> Result<(), StoreError> {
        let path = self.game_path(id);
        if !path.exists() {
            return Err(StoreError::NotFound(file_label(&path)));
        }
        fs::remove_file(&path)?;
        Ok(())
    }

    fn preset_path(&self, id: &PresetId) -> Result<PathBuf, StoreError> {
        check_id(id.as_str())?;
        Ok(self.root.join("presets").join(format!("{id}.json")))
    }

    /// The app's own version of a built-in preset, if `id` is one.
    fn builtin_default(id: &PresetId) -> Option<RuleSet> {
        builtin_presets().into_iter().find(|p| &p.id == id)
    }

    /// An override always keeps its built-in's id, name and flag, whatever
    /// the file says: stats group by name, and the editor keys on the id.
    fn as_builtin(mut rules: RuleSet, default: &RuleSet) -> RuleSet {
        rules.id = default.id.clone();
        rules.name = default.name.clone();
        rules.builtin = true;
        rules
    }

    /// Built-ins first, in their fixed order, each from its override file
    /// (`presets/<builtin id>.json`) when there is a readable one, else from
    /// code; then custom presets by name. Unreadable files are quarantined;
    /// files from a newer app version are reported in `newer` and left in
    /// place (a built-in whose override is one of them shows its default).
    /// `edited` lists the built-ins whose override was used.
    pub fn list_presets(&self) -> Result<Listing<RuleSet>, StoreError> {
        let mut builtins = builtin_presets();
        let mut overridden = Vec::new();
        let mut custom = Vec::new();
        let mut quarantined = Vec::new();
        let mut newer = Vec::new();
        for entry in fs::read_dir(self.root.join("presets"))? {
            let path = entry?.path();
            if !has_extension(&path, "json") {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            match self.read_versioned::<RuleSet>(&path) {
                Ok(loaded) => match builtins.iter_mut().find(|b| b.id.as_str() == stem) {
                    Some(builtin) => {
                        *builtin = Self::as_builtin(loaded.value, builtin);
                        overridden.push(builtin.id.clone());
                    }
                    None => custom.push(loaded.value),
                },
                Err(StoreError::Parse { .. }) => quarantined.push(self.quarantine(&path)?),
                Err(StoreError::UnsupportedSchema { file, .. }) => newer.push(file), // left in place
                Err(StoreError::NotFound(_)) => {} // removed since read_dir
                Err(e) => return Err(e),
            }
        }
        custom.sort_by_key(|r| r.name.to_lowercase());
        let edited = builtins
            .iter()
            .filter(|b| overridden.contains(&b.id))
            .map(|b| b.id.clone())
            .collect();
        let mut items = builtins;
        items.extend(custom);
        Ok(Listing {
            items,
            quarantined,
            newer,
            edited,
        })
    }

    /// A preset with its revision, for editing (spec §9). A built-in comes
    /// from its override when there is one; otherwise it is the code default
    /// with an absent revision (an unreadable override is quarantined first).
    /// An override from a newer app version is an `UnsupportedSchema` error,
    /// so the editor never offers to replace it.
    pub fn load_preset(&self, id: &PresetId) -> Result<Loaded<RuleSet>, StoreError> {
        let path = self.preset_path(id)?;
        let Some(default) = Self::builtin_default(id) else {
            return self.read_versioned(&path);
        };
        match self.read_versioned::<RuleSet>(&path) {
            Ok(loaded) => Ok(Loaded {
                value: Self::as_builtin(loaded.value, &default),
                revision: loaded.revision,
            }),
            Err(StoreError::NotFound(_)) => Ok(Loaded {
                value: default,
                revision: Revision::absent(),
            }),
            Err(StoreError::Parse { .. }) => {
                self.quarantine(&path)?;
                Ok(Loaded {
                    value: default,
                    revision: Revision::absent(),
                })
            }
            Err(e) => Err(e),
        }
    }

    /// Save if the file is still at `expected` (`Revision::absent()` for a
    /// new preset, or a built-in that has no override yet); otherwise
    /// `Conflict` or `Deleted`, like games. A built-in is saved as its
    /// override.
    pub fn save_preset(
        &self,
        rules: &RuleSet,
        expected: &Revision,
    ) -> Result<Revision, StoreError> {
        self.write_preset(rules, Some(expected))
    }

    /// Save whatever is on disk now (the conflict dialog's "Overwrite").
    pub fn save_preset_overwrite(&self, rules: &RuleSet) -> Result<Revision, StoreError> {
        self.write_preset(rules, None)
    }

    /// A built-in id is saved as that built-in's override, but only as
    /// itself: `builtin` set and its own name. `builtin` on any other id is
    /// refused too.
    fn write_preset(
        &self,
        rules: &RuleSet,
        expected: Option<&Revision>,
    ) -> Result<Revision, StoreError> {
        let allowed = match Self::builtin_default(&rules.id) {
            Some(default) => rules.builtin && rules.name == default.name,
            None => !rules.builtin,
        };
        if !allowed {
            return Err(StoreError::BuiltinReadOnly);
        }
        rules.validate()?;
        let path = self.preset_path(&rules.id)?;
        self.write_versioned(&path, rules, expected)
    }

    /// Back to the app's own rules: removes the built-in's override, if it
    /// has one. `NotBuiltin` for any other id. An override from a newer app
    /// version is refused (`UnsupportedSchema`) and left in place.
    pub fn reset_builtin_preset(&self, id: &PresetId) -> Result<(), StoreError> {
        if Self::builtin_default(id).is_none() {
            return Err(StoreError::NotBuiltin(id.to_string()));
        }
        let path = self.preset_path(id)?;
        if let Some(bytes) = Self::current(&path)? {
            Self::refuse_newer(&path, &bytes)?;
        }
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// Games keep their own rules snapshot, so deleting a preset is always
    /// safe. Built-ins can't be deleted (reset them instead).
    pub fn delete_preset(&self, id: &PresetId) -> Result<(), StoreError> {
        if Self::builtin_default(id).is_some() {
            return Err(StoreError::BuiltinReadOnly);
        }
        let path = self.preset_path(id)?;
        if !path.exists() {
            return Err(StoreError::NotFound(file_label(&path)));
        }
        fs::remove_file(&path)?;
        Ok(())
    }

    fn theme_path(&self, slug: &str) -> Result<PathBuf, StoreError> {
        check_id(slug)?;
        Ok(self.root.join("themes").join(format!("{slug}.css")))
    }

    /// The built-in themes first, then uploaded themes by name (then slug,
    /// so themes sharing a name keep a stable order).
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
            // The UI could neither use nor delete such a file; and a built-in
            // slug always means the built-in theme.
            if check_id(&slug).is_err() || theme::builtin(&slug).is_some() {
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
        themes.sort_by_key(|t| (t.name.to_lowercase(), t.slug.clone()));
        let mut all = theme::builtin_themes();
        all.extend(themes);
        Ok(all)
    }

    /// Validate and copy an uploaded theme. The name comes from the `@name`
    /// header, or else the file name; the slug is made unique.
    pub fn import_theme(&self, file_name: &str, css: &str) -> Result<ThemeMeta, StoreError> {
        theme::validate_css(css)?;
        let (name, author) = theme::parse_meta(css);
        let stem = Path::new(file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("theme");
        let name = name.unwrap_or_else(|| stem.to_string());
        let slug = self.free_theme_slug(&theme::slugify(&name))?;
        atomic_write(&self.theme_path(&slug)?, css.as_bytes())?;
        Ok(ThemeMeta {
            slug,
            name,
            author,
            builtin: false,
        })
    }

    /// CSS layered on top of the base stylesheet. Empty for Midnight felt.
    pub fn theme_css(&self, slug: &str) -> Result<String, StoreError> {
        if let Some(builtin) = theme::builtin(slug) {
            return Ok(builtin.css.to_string());
        }
        let path = self.theme_path(slug)?;
        fs::read_to_string(&path).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => ThemeError::NotFound(slug.to_string()).into(),
            _ => e.into(),
        })
    }

    /// Deleting the active theme switches back to Midnight felt.
    pub fn delete_theme(&self, slug: &str) -> Result<(), StoreError> {
        if theme::builtin(slug).is_some() {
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

    #[test]
    fn the_old_data_folder_moves_when_only_it_exists() {
        let dir = TempDir::new().unwrap();
        let (old, new) = (dir.path().join("HandKneeFoot"), dir.path().join("Meldfelt"));
        fs::create_dir(&old).unwrap();
        fs::write(old.join("roster.json"), "{}").unwrap();
        assert_eq!(migrate_data_folder(&old, &new), Migration::Moved);
        assert!(!old.exists());
        assert_eq!(fs::read_to_string(new.join("roster.json")).unwrap(), "{}");
    }

    #[test]
    fn the_old_data_folder_stays_when_the_new_one_exists() {
        let dir = TempDir::new().unwrap();
        let (old, new) = (dir.path().join("HandKneeFoot"), dir.path().join("Meldfelt"));
        fs::create_dir(&old).unwrap();
        fs::write(old.join("roster.json"), "old").unwrap();
        fs::create_dir(&new).unwrap();
        assert_eq!(migrate_data_folder(&old, &new), Migration::NotNeeded);
        assert_eq!(fs::read_to_string(old.join("roster.json")).unwrap(), "old");
        assert!(!new.join("roster.json").exists());
    }

    #[test]
    fn nothing_to_migrate_without_an_old_data_folder() {
        let dir = TempDir::new().unwrap();
        let (old, new) = (dir.path().join("HandKneeFoot"), dir.path().join("Meldfelt"));
        assert_eq!(migrate_data_folder(&old, &new), Migration::NotNeeded);
        assert!(!old.exists() && !new.exists());
        fs::create_dir(&new).unwrap();
        assert_eq!(migrate_data_folder(&old, &new), Migration::NotNeeded);
        assert!(new.is_dir());
    }

    #[test]
    fn a_failed_migration_reports_why_and_keeps_the_old_folder() {
        let dir = TempDir::new().unwrap();
        let old = dir.path().join("HandKneeFoot");
        fs::create_dir(&old).unwrap();
        // The new folder's parent is a file, so it can't be created.
        let blocker = dir.path().join("blocker");
        fs::write(&blocker, "").unwrap();
        let new = blocker.join("Meldfelt");
        assert!(matches!(
            migrate_data_folder(&old, &new),
            Migration::Failed(reason) if !reason.is_empty()
        ));
        assert!(old.is_dir());
    }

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
        let (_dir, store) = store();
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
    fn files_are_wrapped_in_a_versioned_envelope() {
        let (dir, store) = store();
        store.save_settings(&Settings::default()).unwrap();
        let text = fs::read_to_string(dir.path().join("settings.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["schema_version"], SCHEMA_VERSION);
        assert_eq!(value["data"]["active_theme"], BUILTIN_THEME_SLUG);
    }

    #[test]
    fn corrupt_settings_are_quarantined_and_defaulted() {
        let (dir, store) = store();
        fs::write(dir.path().join("settings.json"), "garbage").unwrap();
        let (settings, quarantined) = store.load_settings().unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(quarantined.as_deref(), Some("settings.json"));
        assert!(quarantine_has(dir.path(), "-settings.json"));
        assert!(!dir.path().join("settings.json").exists());
    }

    #[test]
    fn newer_schema_is_refused_and_left_in_place() {
        let (dir, store) = store();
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
        let (_dir, store) = store();
        let (loaded, quarantined) = store.load_roster().unwrap();
        assert!(quarantined.is_none());
        assert!(loaded.revision.is_absent());
        let mut roster = loaded.value;
        assert!(roster.players.is_empty());
        roster.add("Jason", Utc::now()).unwrap();
        let revision = store.save_roster(&roster, &loaded.revision).unwrap();
        let (reloaded, _) = store.load_roster().unwrap();
        assert_eq!(reloaded.value, roster);
        assert_eq!(reloaded.revision, revision);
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
        let (_dir, store) = store();
        let mut older = sample_game();
        older.updated_at = Utc::now() - chrono::Duration::hours(1);
        let newer = sample_game();
        store.save_game(&older, &Revision::absent()).unwrap();
        store.save_game(&newer, &Revision::absent()).unwrap();
        assert_eq!(store.load_game(newer.id).unwrap().value, newer);
        let list = store.list_games().unwrap();
        let ids: Vec<_> = list.items.iter().map(|g| g.value.id).collect();
        assert_eq!(ids, vec![newer.id, older.id]); // most recently updated first
        store.delete_game(older.id).unwrap();
        assert_eq!(store.list_games().unwrap().items.len(), 1);
        assert!(matches!(
            store.delete_game(older.id),
            Err(StoreError::NotFound(_))
        ));
    }

    #[test]
    fn list_quarantines_corrupt_games_and_skips_newer_ones() {
        let (dir, store) = store();
        store
            .save_game(&sample_game(), &Revision::absent())
            .unwrap();
        fs::write(dir.path().join("games/broken.json"), "not json").unwrap();
        fs::write(
            dir.path().join("games/future.json"),
            r#"{"schema_version": 2, "data": {}}"#,
        )
        .unwrap();
        let list = store.list_games().unwrap();
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.quarantined, vec!["broken.json".to_string()]);
        assert_eq!(list.newer, vec!["future.json".to_string()]);
        assert!(quarantine_has(dir.path(), "-broken.json"));
        assert!(dir.path().join("games/future.json").exists());
    }

    #[test]
    fn saving_after_another_app_changed_the_file_is_a_conflict() {
        let (dir, store) = store();
        let game = sample_game();
        let rev = store.save_game(&game, &Revision::absent()).unwrap();
        change_as_other_app(&dir.path().join(format!("games/{}.json", game.id)));
        assert!(matches!(
            store.save_game(&game, &rev),
            Err(StoreError::Conflict { .. })
        ));
        let rev = store.save_game_overwrite(&game).unwrap();
        store.save_game(&game, &rev).unwrap(); // overwrite returned a usable revision
    }

    #[test]
    fn reload_clears_a_conflict() {
        let (dir, store) = store();
        let game = sample_game();
        let rev = store.save_game(&game, &Revision::absent()).unwrap();
        change_as_other_app(&dir.path().join(format!("games/{}.json", game.id)));
        assert!(matches!(
            store.save_game(&game, &rev),
            Err(StoreError::Conflict { .. })
        ));
        let reloaded = store.load_game(game.id).unwrap();
        store
            .save_game(&reloaded.value, &reloaded.revision)
            .unwrap();
    }

    #[test]
    fn the_revision_from_a_save_is_valid_for_the_next_save() {
        let (_dir, store) = store();
        let mut game = sample_game();
        let mut rev = store.save_game(&game, &Revision::absent()).unwrap();
        for i in 0..3 {
            game.teams[0].name = format!("A{i}");
            rev = store.save_game(&game, &rev).unwrap();
        }
        assert_eq!(store.load_game(game.id).unwrap().revision, rev);
    }

    #[test]
    fn reading_the_other_apps_version_does_not_hide_a_conflict() {
        let (dir, app_a) = store();
        let app_b = Store::open(dir.path()).unwrap();
        let game = sample_game();
        app_a.save_game(&game, &Revision::absent()).unwrap();
        let loaded_a = app_a.load_game(game.id).unwrap();

        let mut theirs = app_b.load_game(game.id).unwrap();
        theirs.value.teams[0].name = "Changed by B".into();
        app_b.save_game(&theirs.value, &theirs.revision).unwrap();

        // A merely looks at the file (History screen, or a load into another variable).
        app_a.list_games().unwrap();
        let _other = app_a.load_game(game.id).unwrap();

        assert!(matches!(
            app_a.save_game(&loaded_a.value, &loaded_a.revision),
            Err(StoreError::Conflict { .. })
        ));
    }

    use crate::presets::{HAND_AND_FOOT_ID, HAND_KNEE_AND_FOOT_ID, hand_knee_and_foot};

    fn hf() -> PresetId {
        PresetId::new(HAND_AND_FOOT_ID)
    }

    #[test]
    fn presets_list_builtins_first_then_custom() {
        let (_dir, store) = store();
        let custom = hand_knee_and_foot().duplicate("Grandma's rules");
        store.save_preset(&custom, &Revision::absent()).unwrap();
        let listing = store.list_presets().unwrap();
        let presets = &listing.items;
        let names: Vec<&str> = presets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            ["Hand & Foot", "Hand, Knee & Foot", "Grandma's rules"]
        );
        assert!(listing.quarantined.is_empty());
        assert!(listing.newer.is_empty());
        assert_eq!(presets[2], custom);
    }

    #[test]
    fn list_presets_reports_newer_schema_presets() {
        let (dir, store) = store();
        fs::write(
            dir.path().join("presets/future.json"),
            r#"{"schema_version": 2, "data": {}}"#,
        )
        .unwrap();
        let listing = store.list_presets().unwrap();
        assert_eq!(listing.items.len(), 2); // built-ins only
        assert_eq!(listing.newer, vec!["future.json".to_string()]);
        assert!(listing.quarantined.is_empty());
        assert!(dir.path().join("presets/future.json").exists());
    }

    #[test]
    fn an_edited_built_in_is_saved_as_its_override_and_listed_in_its_place() {
        let (dir, store) = store();
        let loaded = store.load_preset(&hf()).unwrap();
        assert_eq!(loaded.value, hand_and_foot());
        assert!(loaded.revision.is_absent());

        let mut edited = loaded.value.clone();
        edited.going_out_bonus = 250;
        let revision = store.save_preset(&edited, &loaded.revision).unwrap();
        assert!(dir.path().join("presets/builtin-hf.json").is_file());
        let again = store.load_preset(&hf()).unwrap();
        assert_eq!(again.value, edited);
        assert_eq!(again.revision, revision);
        // Saving as if there were no override is a conflict, like any preset.
        assert!(matches!(
            store.save_preset(&edited, &Revision::absent()),
            Err(StoreError::Conflict { .. })
        ));

        let listing = store.list_presets().unwrap();
        let names: Vec<&str> = listing.items.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Hand & Foot", "Hand, Knee & Foot"]); // never a custom preset
        assert_eq!(listing.items[0], edited);
        assert_eq!(listing.edited, [hf()]);
    }

    #[test]
    fn reset_removes_the_override_even_when_it_matches_the_default() {
        let (dir, store) = store();
        store
            .save_preset(&hand_and_foot(), &Revision::absent())
            .unwrap();
        assert_eq!(store.list_presets().unwrap().edited, [hf()]);
        store.reset_builtin_preset(&hf()).unwrap();
        assert!(!dir.path().join("presets/builtin-hf.json").exists());
        assert!(store.list_presets().unwrap().edited.is_empty());
        assert!(store.load_preset(&hf()).unwrap().revision.is_absent());
        store.reset_builtin_preset(&hf()).unwrap(); // nothing to remove: fine
        let custom = hand_and_foot().duplicate("Mine");
        assert!(matches!(
            store.reset_builtin_preset(&custom.id),
            Err(StoreError::NotBuiltin(_))
        ));
    }

    #[test]
    fn built_ins_keep_their_id_and_name_and_cannot_be_deleted() {
        let (_dir, store) = store();
        let mut renamed = hand_and_foot();
        renamed.name = "My Hand & Foot".into();
        assert!(matches!(
            store.save_preset(&renamed, &Revision::absent()),
            Err(StoreError::BuiltinReadOnly)
        ));
        let mut moved = hand_and_foot();
        moved.id = PresetId::new("my-hf");
        assert!(matches!(
            store.save_preset_overwrite(&moved),
            Err(StoreError::BuiltinReadOnly)
        ));
        let mut sneaky = hand_and_foot().duplicate("x");
        sneaky.id = hf();
        assert!(matches!(
            store.save_preset_overwrite(&sneaky),
            Err(StoreError::BuiltinReadOnly)
        ));
        assert!(matches!(
            store.delete_preset(&hf()),
            Err(StoreError::BuiltinReadOnly)
        ));
        store
            .save_preset(&hand_and_foot(), &Revision::absent())
            .unwrap();
        assert!(matches!(
            store.delete_preset(&hf()),
            Err(StoreError::BuiltinReadOnly)
        ));
    }

    #[test]
    fn a_corrupt_override_is_quarantined_and_the_default_used() {
        let (dir, store) = store();
        let path = dir.path().join("presets/builtin-hkf.json");
        fs::write(&path, "not json").unwrap();
        let listing = store.list_presets().unwrap();
        assert_eq!(listing.quarantined, ["builtin-hkf.json".to_string()]);
        assert_eq!(listing.items[1], hand_knee_and_foot());
        assert!(listing.edited.is_empty());
        assert!(quarantine_has(dir.path(), "-builtin-hkf.json"));

        fs::write(&path, "not json").unwrap();
        let loaded = store
            .load_preset(&PresetId::new(HAND_KNEE_AND_FOOT_ID))
            .unwrap();
        assert_eq!(loaded.value, hand_knee_and_foot());
        assert!(loaded.revision.is_absent());
        assert!(!path.exists());
    }

    #[test]
    fn a_newer_override_is_reported_left_alone_and_never_replaced() {
        let (dir, store) = store();
        let path = dir.path().join("presets/builtin-hf.json");
        fs::write(&path, r#"{"schema_version": 2, "data": {}}"#).unwrap();
        let listing = store.list_presets().unwrap();
        assert_eq!(listing.newer, ["builtin-hf.json".to_string()]);
        assert_eq!(listing.items[0], hand_and_foot());
        assert!(listing.edited.is_empty());
        assert!(matches!(
            store.load_preset(&hf()),
            Err(StoreError::UnsupportedSchema { .. })
        ));
        assert!(matches!(
            store.save_preset_overwrite(&hand_and_foot()),
            Err(StoreError::UnsupportedSchema { .. })
        ));
        assert!(path.exists());
    }

    #[test]
    fn reset_never_deletes_an_override_from_a_newer_app_version() {
        let (dir, store) = store();
        let path = dir.path().join("presets/builtin-hf.json");
        fs::write(&path, r#"{"schema_version": 2, "data": {}}"#).unwrap();
        assert!(matches!(
            store.reset_builtin_preset(&hf()),
            Err(StoreError::UnsupportedSchema { .. })
        ));
        assert!(path.exists());
        // A corrupt override can't be from a newer version, so reset removes it.
        fs::write(&path, "not json").unwrap();
        store.reset_builtin_preset(&hf()).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn an_override_always_keeps_its_built_ins_id_and_name() {
        let (dir, store) = store();
        let mut odd = hand_and_foot().duplicate("Renamed by hand");
        odd.going_out_bonus = 300;
        store
            .write_versioned(&dir.path().join("presets/builtin-hf.json"), &odd, None)
            .unwrap();
        let loaded = store.load_preset(&hf()).unwrap();
        assert_eq!(loaded.value.id, hf());
        assert_eq!(loaded.value.name, "Hand & Foot");
        assert!(loaded.value.builtin);
        assert_eq!(loaded.value.going_out_bonus, 300);
        assert_eq!(store.list_presets().unwrap().items[0], loaded.value);
    }

    #[test]
    fn preset_saves_detect_changes_and_deletes_made_elsewhere() {
        let (_dir, store) = store();
        let mine = hand_knee_and_foot().duplicate("House rules");
        store.save_preset(&mine, &Revision::absent()).unwrap();
        let loaded = store.load_preset(&mine.id).unwrap();
        assert_eq!(loaded.value, mine);

        // Another app renames it first.
        let mut theirs = loaded.value.clone();
        theirs.name = "Their rules".into();
        store.save_preset(&theirs, &loaded.revision).unwrap();
        let mut edit = loaded.value.clone();
        edit.going_out_bonus = 200;
        assert!(matches!(
            store.save_preset(&edit, &loaded.revision),
            Err(StoreError::Conflict { .. })
        ));
        // Saving a new preset over an existing file is a conflict too.
        assert!(matches!(
            store.save_preset(&edit, &Revision::absent()),
            Err(StoreError::Conflict { .. })
        ));
        let revision = store.save_preset_overwrite(&edit).unwrap();

        // Deleted elsewhere: saving doesn't silently bring it back.
        store.delete_preset(&mine.id).unwrap();
        assert!(matches!(
            store.save_preset(&edit, &revision),
            Err(StoreError::Deleted { .. })
        ));
        assert!(matches!(
            store.load_preset(&mine.id),
            Err(StoreError::NotFound(_))
        ));
        // A built-in without an override is the app's own version.
        let builtin = store.load_preset(&hf()).unwrap();
        assert_eq!(builtin.value, hand_and_foot());
        assert!(builtin.revision.is_absent());
    }

    #[test]
    fn invalid_presets_are_not_saved_and_presets_can_be_deleted() {
        let (_dir, store) = store();
        let mut bad = hand_and_foot().duplicate("Bad");
        bad.rounds.clear();
        assert!(matches!(
            store.save_preset(&bad, &Revision::absent()),
            Err(StoreError::Rules(_))
        ));
        let good = hand_and_foot().duplicate("Good");
        store.save_preset(&good, &Revision::absent()).unwrap();
        store.delete_preset(&good.id).unwrap();
        assert_eq!(store.list_presets().unwrap().items.len(), 2);
        assert!(matches!(
            store.delete_preset(&good.id),
            Err(StoreError::NotFound(_))
        ));
    }

    use crate::error::ThemeError;

    const HARBOR: &str = "/* @name Harbor  @author Kim */\n:root { --bg: #001122; }";

    #[test]
    fn import_list_and_read_themes() {
        let (_dir, store) = store();
        let meta = store.import_theme("whatever.css", HARBOR).unwrap();
        assert_eq!(
            (meta.slug.as_str(), meta.name.as_str()),
            ("harbor", "Harbor")
        );
        assert_eq!(meta.author.as_deref(), Some("Kim"));
        let second = store.import_theme("again.css", HARBOR).unwrap();
        assert_eq!(second.slug, "harbor-2");
        let plain = store.import_theme("Neon Glass.css", ":root{}").unwrap();
        assert_eq!(
            (plain.slug.as_str(), plain.name.as_str()),
            ("neon-glass", "Neon Glass")
        );

        let themes = store.list_themes().unwrap();
        let slugs: Vec<&str> = themes.iter().map(|t| t.slug.as_str()).collect();
        assert_eq!(
            slugs,
            [
                BUILTIN_THEME_SLUG,
                "ocean",
                "daylight",
                "harbor",
                "harbor-2",
                "neon-glass"
            ]
        );
        assert!(themes[..3].iter().all(|t| t.builtin));
        assert_eq!(store.theme_css("harbor").unwrap(), HARBOR);
        assert_eq!(store.theme_css(BUILTIN_THEME_SLUG).unwrap(), "");
        assert!(store.theme_css("ocean").unwrap().contains("@name Ocean"));
    }

    #[test]
    fn built_in_theme_names_are_never_used_for_uploads() {
        let (dir, store) = store();
        let meta = store
            .import_theme("x.css", "/* @name Ocean */ :root { --bg: #000; }")
            .unwrap();
        assert_eq!(
            (meta.slug.as_str(), meta.name.as_str()),
            ("ocean-2", "Ocean")
        );
        assert!(matches!(
            store.delete_theme("daylight"),
            Err(StoreError::Theme(ThemeError::BuiltinReadOnly))
        ));

        // An upload saved as ocean.css before Ocean was built in is moved
        // to a free name when the store opens, so it stays usable.
        let old = ":root { --bg: #123456; }";
        fs::write(dir.path().join("themes/ocean.css"), old).unwrap();
        let store = Store::open(dir.path()).unwrap();
        assert!(!dir.path().join("themes/ocean.css").exists());
        assert_eq!(store.theme_css("ocean-3").unwrap(), old);
        assert!(store.theme_css("ocean").unwrap().contains("@name Ocean"));
    }

    #[test]
    fn invalid_themes_are_rejected_and_not_saved() {
        let (_dir, store) = store();
        let err = store
            .import_theme("bad.css", "@import url(x.css);")
            .unwrap_err();
        assert!(matches!(
            err,
            StoreError::Theme(ThemeError::ForbiddenImport)
        ));
        assert_eq!(store.list_themes().unwrap().len(), BUILTIN_THEMES.len());
    }

    #[test]
    fn deleting_the_active_theme_resets_to_the_builtin() {
        let (_dir, store) = store();
        let meta = store.import_theme("harbor.css", HARBOR).unwrap();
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
            store.theme_css("harbor"),
            Err(StoreError::Theme(ThemeError::NotFound(_)))
        ));
        assert!(matches!(
            store.theme_css("../etc"),
            Err(StoreError::InvalidId(_))
        ));
    }

    #[test]
    fn invalid_utf8_game_is_quarantined_and_others_still_list() {
        let (dir, store) = store();
        store
            .save_game(&sample_game(), &Revision::absent())
            .unwrap();
        fs::write(dir.path().join("games/bad.json"), [0xff, 0xfe]).unwrap();
        let list = store.list_games().unwrap();
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.quarantined, vec!["bad.json".to_string()]);
        assert!(quarantine_has(dir.path(), "-bad.json"));
    }

    #[test]
    fn invalid_utf8_settings_default_and_quarantine() {
        let (dir, store) = store();
        fs::write(dir.path().join("settings.json"), [0xff, 0xfe]).unwrap();
        let (settings, quarantined) = store.load_settings().unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(quarantined.as_deref(), Some("settings.json"));
        assert!(quarantine_has(dir.path(), "-settings.json"));
    }

    #[test]
    fn a_change_with_the_same_mtime_is_still_detected() {
        let (dir, store) = store();
        let game = sample_game();
        let rev = store.save_game(&game, &Revision::absent()).unwrap();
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
            store.save_game(&game, &rev),
            Err(StoreError::Conflict { .. })
        ));
    }

    #[test]
    fn a_game_deleted_by_the_other_app_is_reported_and_can_be_kept() {
        let (dir, store) = store();
        let game = sample_game();
        let rev = store.save_game(&game, &Revision::absent()).unwrap();
        fs::remove_file(dir.path().join(format!("games/{}.json", game.id))).unwrap();
        assert!(matches!(
            store.save_game(&game, &rev),
            Err(StoreError::Deleted { .. })
        ));
        let rev = store.save_game_overwrite(&game).unwrap();
        store.save_game(&game, &rev).unwrap();
    }

    #[test]
    fn a_new_game_whose_file_already_exists_is_a_conflict() {
        let (_dir, store) = store();
        let game = sample_game();
        store.save_game(&game, &Revision::absent()).unwrap();
        assert!(matches!(
            store.save_game(&game, &Revision::absent()),
            Err(StoreError::Conflict { .. })
        ));
    }

    #[test]
    fn a_roster_created_by_the_other_app_after_we_saw_none_is_a_conflict() {
        let (dir, store) = store();
        let (mine, _) = store.load_roster().unwrap();
        let mut roster = mine.value.clone();
        let other = Store::open(dir.path()).unwrap();
        let (theirs, _) = other.load_roster().unwrap();
        let mut theirs_roster = theirs.value;
        theirs_roster.add("Kim", Utc::now()).unwrap();
        other.save_roster(&theirs_roster, &theirs.revision).unwrap();
        roster.add("Jason", Utc::now()).unwrap();
        assert!(matches!(
            store.save_roster(&roster, &mine.revision),
            Err(StoreError::Conflict { .. })
        ));
        let rev = store.save_roster_overwrite(&roster).unwrap();
        store.save_roster(&roster, &rev).unwrap();
    }

    #[test]
    fn newer_schema_files_are_never_overwritten() {
        let (dir, store) = store();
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
        let (dir, store) = store();
        for _ in 0..3 {
            store.save_settings(&Settings::default()).unwrap();
            store
                .save_game(&sample_game(), &Revision::absent())
                .unwrap();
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
        let (dir, store) = store();
        store.import_theme("harbor.css", HARBOR).unwrap();
        fs::write(dir.path().join("themes/My Theme.css"), ":root{}").unwrap();
        fs::write(dir.path().join("themes/binary.css"), [0xff, 0xfe]).unwrap();
        let slugs: Vec<String> = store
            .list_themes()
            .unwrap()
            .into_iter()
            .map(|t| t.slug)
            .collect();
        assert_eq!(slugs, [BUILTIN_THEME_SLUG, "ocean", "daylight", "harbor"]);
    }
}

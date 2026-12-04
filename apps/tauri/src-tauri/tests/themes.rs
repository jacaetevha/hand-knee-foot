mod common;

use std::path::PathBuf;

use hkf_tauri::api;
use hkf_tauri::error::ErrorKind;
use hkf_tauri::state::AppState;
use hkf_tauri::view::ActiveTheme;
use tempfile::TempDir;

const OCEAN: &str = "/* @name Ocean @author Kim */ :root { --accent: #3fa7d6; }";

/// A file to upload, outside the data folder.
fn upload(files: &TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let path = files.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn import_ocean(state: &AppState) {
    let files = tempfile::tempdir().unwrap();
    api::import_theme_file(state, &upload(&files, "ocean.css", OCEAN.as_bytes())).unwrap();
}

fn midnight_felt() -> ActiveTheme {
    ActiveTheme {
        slug: "midnight-felt".into(),
        css: String::new(),
    }
}

#[test]
fn themes_list_midnight_felt_first_with_their_css() {
    let (_dir, state) = common::state();
    import_ocean(&state);
    let list = api::themes(&state).unwrap();
    assert_eq!(list.themes.len(), 2);
    let midnight = &list.themes[0];
    assert_eq!(midnight.meta.slug, "midnight-felt");
    assert!(midnight.meta.builtin);
    assert_eq!(midnight.css, "");
    let ocean = &list.themes[1];
    assert_eq!(ocean.meta.slug, "ocean");
    assert_eq!(ocean.meta.name, "Ocean");
    assert_eq!(ocean.meta.author.as_deref(), Some("Kim"));
    assert!(ocean.css.contains("#3fa7d6"));
    assert!(list.notices.is_empty());
}

#[test]
fn switching_theme_applies_and_remembers_it() {
    let (dir, state) = common::state();
    import_ocean(&state);
    let active = api::switch_theme(&state, "ocean".into()).unwrap();
    assert_eq!(active.slug, "ocean");
    assert!(active.css.contains("#3fa7d6"));
    assert_eq!(api::startup(&state).unwrap().theme, active);
    let (settings, _) = state.store.load_settings().unwrap();
    assert_eq!(settings.active_theme, "ocean");
    let next = common::reload(&dir);
    assert_eq!(api::startup(&next).unwrap().theme, active);
}

#[test]
fn switching_to_a_missing_theme_changes_nothing() {
    let (_dir, state) = common::state();
    let err = api::switch_theme(&state, "nope".into()).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Theme);
    assert_eq!(err.message, "theme `nope` not found");
    assert_eq!(api::startup(&state).unwrap().theme.slug, "midnight-felt");
}

#[test]
fn a_theme_file_is_imported_by_its_name() {
    let (_dir, state) = common::state();
    let files = tempfile::tempdir().unwrap();
    let path = upload(&files, "ocean.css", OCEAN.as_bytes());
    let meta = api::import_theme_file(&state, &path).unwrap();
    assert_eq!(meta.slug, "ocean");
    assert_eq!(meta.name, "Ocean");
    assert_eq!(meta.author.as_deref(), Some("Kim"));
    let list = api::themes(&state).unwrap();
    assert!(list.themes.iter().any(|t| t.meta == meta));
}

#[test]
fn a_bad_theme_file_is_refused_with_its_name() {
    let (_dir, state) = common::state();
    let files = tempfile::tempdir().unwrap();

    let bad = upload(
        &files,
        "bad.css",
        br#"@import url("https://example.com/x.css");"#,
    );
    let err = api::import_theme_file(&state, &bad).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Theme);
    assert_eq!(
        err.message,
        "Couldn't add bad.css: themes cannot use @import"
    );

    let huge = upload(
        &files,
        "huge.css",
        &vec![b' '; (api::MAX_THEME_BYTES + 1) as usize],
    );
    let err = api::import_theme_file(&state, &huge).unwrap_err();
    assert_eq!(
        err.message,
        "Couldn't add huge.css: the file is too large for a theme (1 MB at most)"
    );
    let err = api::import_theme_file(&state, files.path()).unwrap_err();
    assert!(err.message.ends_with(": not a file"), "{}", err.message);

    let bin = upload(&files, "bin.css", &[0xff, 0xfe]);
    let err = api::import_theme_file(&state, &bin).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Store);
    assert!(
        err.message.starts_with("Couldn't add bin.css: "),
        "{}",
        err.message
    );

    let list = api::themes(&state).unwrap();
    assert_eq!(list.themes.len(), 1);
    assert_eq!(list.themes[0].meta.slug, "midnight-felt");
}

#[test]
fn deleting_the_active_theme_goes_back_to_midnight_felt() {
    let (_dir, state) = common::state();
    import_ocean(&state);
    api::switch_theme(&state, "ocean".into()).unwrap();
    assert_eq!(
        api::delete_theme(&state, "ocean".into()).unwrap(),
        midnight_felt()
    );
    assert_eq!(api::startup(&state).unwrap().theme, midnight_felt());
    assert_eq!(api::themes(&state).unwrap().themes.len(), 1);
    assert_eq!(
        api::delete_theme(&state, "ocean".into()).unwrap(),
        midnight_felt(),
        "already gone"
    );
}

#[test]
fn midnight_felt_cannot_be_deleted() {
    let (_dir, state) = common::state();
    let err = api::delete_theme(&state, "midnight-felt".into()).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Theme);
    assert_eq!(
        err.message,
        "the built-in theme cannot be changed or deleted"
    );
}

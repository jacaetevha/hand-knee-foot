mod common;

use hkf_core::store::Settings;
use hkf_tauri::api;
use hkf_tauri::view::ActiveTheme;

#[test]
fn a_new_folder_starts_on_midnight_felt_with_no_players() {
    let (_dir, state) = common::state();
    let startup = api::startup(&state).unwrap();
    assert_eq!(
        startup.theme,
        ActiveTheme {
            slug: "midnight-felt".into(),
            css: String::new(),
        }
    );
    assert!(startup.roster.players.is_empty());
    assert!(startup.notices.is_empty());
}

#[test]
fn the_active_theme_is_applied() {
    let (dir, state) = common::state();
    let ocean = state
        .store
        .import_theme("ocean.css", ":root { --accent: #3fa7d6; }")
        .unwrap();
    hkf_app::theme::apply_theme(&state.store, &ocean.slug).unwrap();
    let state = common::reload(&dir);
    let startup = api::startup(&state).unwrap();
    assert_eq!(startup.theme.slug, "ocean");
    assert!(startup.theme.css.contains("#3fa7d6"));
}

#[test]
fn a_missing_theme_falls_back_with_a_notice() {
    let (dir, state) = common::state();
    state
        .store
        .save_settings(&Settings {
            active_theme: "ocean".into(),
        })
        .unwrap();
    let state = common::reload(&dir);
    let startup = api::startup(&state).unwrap();
    assert_eq!(startup.theme.slug, "midnight-felt");
    assert_eq!(startup.theme.css, "");
    assert_eq!(
        startup.notices,
        ["Theme “ocean” is gone, so Midnight felt is back."]
    );
}

#[test]
fn notices_are_given_once() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("roster.json"), "not json").unwrap();
    let state = common::reload(&dir);
    let first = api::startup(&state).unwrap();
    assert!(
        first.notices.contains(
            &"The player list was unreadable and was set aside as roster.json.".to_string()
        ),
        "{:?}",
        first.notices
    );
    assert!(api::startup(&state).unwrap().notices.is_empty());
}

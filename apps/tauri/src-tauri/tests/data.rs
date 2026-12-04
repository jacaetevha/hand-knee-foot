use hkf_tauri::data::{open_store, wants_reset_theme};

#[test]
fn hkf_data_dir_wins() {
    let tmp = tempfile::tempdir().unwrap();
    let store = open_store(Some(tmp.path().into())).unwrap();
    assert_eq!(store.root(), tmp.path());
    assert!(tmp.path().join("games").exists());
}

#[test]
fn reset_theme_flag_is_found_among_the_args() {
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(wants_reset_theme(args(&[
        "hand-knee-foot-tauri",
        "--reset-theme"
    ])));
    assert!(!wants_reset_theme(args(&["hand-knee-foot-tauri"])));
}

mod common;

use hkf_tauri::api;

#[test]
fn settings_show_the_themes_the_folder_and_the_version() {
    let (dir, state) = common::state();
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("ocean.css");
    std::fs::write(
        &path,
        "/* @name Ocean @author Kim */ :root { --accent: #3fa7d6; }",
    )
    .unwrap();
    api::import_theme_file(&state, &path).unwrap();

    let settings = api::settings(&state).unwrap();
    let names: Vec<&str> = settings.themes.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Midnight felt", "Ocean"]);
    assert_eq!(settings.data_dir, dir.path().display().to_string());
    assert_eq!(settings.version, env!("CARGO_PKG_VERSION"));
    assert!(settings.notices.is_empty());
}

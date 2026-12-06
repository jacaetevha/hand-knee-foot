//! Loading and switching the active theme (spec §7).

use meldfelt_core::error::{StoreError, ThemeError};
use meldfelt_core::store::Store;
use meldfelt_core::theme::BUILTIN_THEME_SLUG;

/// Switch to `slug` and remember it (spec §7): its CSS, for the active
/// `<style>`. Nothing is saved if the theme can't be read.
pub fn apply_theme(store: &Store, slug: &str) -> Result<String, StoreError> {
    let css = store.theme_css(slug)?;
    let (mut settings, _) = store.load_settings()?;
    settings.active_theme = slug.to_string();
    store.save_settings(&settings)?;
    Ok(css)
}

/// The active theme's CSS, layered over the base. Midnight felt (the base
/// itself) has none. A theme that is missing or unreadable falls back to
/// Midnight felt; the second value says so, for a toast.
pub fn active_theme_css(store: &Store, slug: &str) -> (String, Option<String>) {
    if slug == BUILTIN_THEME_SLUG || slug.is_empty() {
        return (String::new(), None);
    }
    match store.theme_css(slug) {
        Ok(css) => (css, None),
        Err(StoreError::Theme(ThemeError::NotFound(_)) | StoreError::NotFound(_)) => (
            String::new(),
            Some(format!("Theme “{slug}” is gone, so Midnight felt is back.")),
        ),
        Err(e) => (
            String::new(),
            Some(format!("Couldn't load theme “{slug}”: {e}")),
        ),
    }
}

/// `--reset-theme`: back to Midnight felt, for a theme that made the app unusable.
pub fn reset_theme(store: &Store) -> Result<(), StoreError> {
    let (mut settings, _) = store.load_settings()?;
    settings.active_theme = BUILTIN_THEME_SLUG.to_string();
    store.save_settings(&settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applying_a_theme_remembers_it_and_a_missing_one_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let harbor = store
            .import_theme("harbor.css", ":root { --accent: #3fa7d6; }")
            .unwrap();
        assert!(
            apply_theme(&store, &harbor.slug)
                .unwrap()
                .contains("#3fa7d6")
        );
        assert_eq!(store.load_settings().unwrap().0.active_theme, harbor.slug);
        assert!(apply_theme(&store, "gone").is_err());
        assert_eq!(store.load_settings().unwrap().0.active_theme, harbor.slug);
        assert_eq!(apply_theme(&store, BUILTIN_THEME_SLUG).unwrap(), "");
    }

    #[test]
    fn missing_theme_falls_back_with_a_message() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        assert_eq!(
            active_theme_css(&store, BUILTIN_THEME_SLUG),
            (String::new(), None)
        );
        let (css, message) = active_theme_css(&store, "daylight");
        assert!(css.contains("--color-scheme: light") && message.is_none());
        let (css, message) = active_theme_css(&store, "harbor");
        assert!(css.is_empty());
        assert!(message.unwrap().contains("Midnight felt"));

        store
            .import_theme("harbor.css", ":root { --accent: #3fa7d6; }")
            .unwrap();
        let (css, message) = active_theme_css(&store, "harbor");
        assert!(css.contains("#3fa7d6"));
        assert!(message.is_none());
    }

    #[test]
    fn reset_theme_goes_back_to_midnight_felt() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let harbor = store
            .import_theme("harbor.css", ":root { --accent: #3fa7d6; }")
            .unwrap();
        apply_theme(&store, &harbor.slug).unwrap();
        reset_theme(&store).unwrap();
        assert_eq!(
            store.load_settings().unwrap().0.active_theme,
            BUILTIN_THEME_SLUG
        );
    }
}

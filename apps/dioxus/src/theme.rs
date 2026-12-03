//! Stylesheets: bundled fonts, the Midnight felt base and the active theme (spec §7).
//!
//! Fonts are embedded as `data:` URLs so the app works offline, needs no asset
//! server, and the same `@font-face` CSS can go into theme previews later.

use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hkf_core::error::{StoreError, ThemeError};
use hkf_core::store::Store;
use hkf_core::theme::BUILTIN_THEME_SLUG;

pub const BASE_CSS: &str = include_str!("../../../shared/theme/base.css");

const INTER: &[u8] = include_bytes!("../../../shared/theme/fonts/inter-variable.woff2");
const PLAYFAIR: &[u8] =
    include_bytes!("../../../shared/theme/fonts/playfair-display-variable.woff2");

/// The webview's Content-Security-Policy (spec §7): nothing remote, ever.
/// `'unsafe-inline'` scripts are needed by the Dioxus desktop bridge, and
/// `ws://127.0.0.1:*` is how Dioxus desktop 0.7 sends every screen update to
/// the webview (dioxus-desktop `edits.rs`): without it the window stays blank.
pub const CSP: &str = "default-src 'self'; \
    script-src 'self' 'unsafe-inline'; \
    style-src 'self' 'unsafe-inline'; \
    img-src 'self' data:; \
    font-src 'self' data:; \
    connect-src 'self' ipc: http://ipc.localhost ws://127.0.0.1:*; \
    object-src 'none'; base-uri 'none'; form-action 'none'";

/// `@font-face` rules for the bundled fonts.
pub static FONT_FACES: LazyLock<String> = LazyLock::new(|| {
    let face = |family: &str, bytes: &[u8]| {
        format!(
            "@font-face {{ font-family: \"{family}\"; font-style: normal; font-weight: 100 900; \
             font-display: swap; src: url(\"data:font/woff2;base64,{}\") format(\"woff2\"); }}\n",
            STANDARD.encode(bytes)
        )
    };
    face("Inter", INTER) + &face("Playfair Display", PLAYFAIR)
});

const PREVIEW_HTML: &str = include_str!("../../../shared/theme/preview.html");

/// The document inside every theme preview `<iframe srcdoc>` (spec §7): the
/// fonts, the base and a sample scoreboard. It holds no theme CSS: the
/// iframe's `data-css` attribute carries it, and a script copies it into a
/// `<style>` as text (never parsed as HTML), again whenever it changes.
pub static PREVIEW_DOC: LazyLock<String> = LazyLock::new(|| {
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\">\
         <style>{fonts}</style><style>{BASE_CSS}</style>\
         <style>html {{ zoom: 0.6; overflow: hidden; }} body {{ pointer-events: none; }}</style>\
         <style id=\"theme\"></style>\
         <script>\
         const apply = () => {{ document.getElementById(\"theme\").textContent = frameElement.getAttribute(\"data-css\") || \"\"; }};\
         apply();\
         new MutationObserver(apply).observe(frameElement, {{ attributes: true, attributeFilter: [\"data-css\"] }});\
         </script></head><body>{PREVIEW_HTML}</body></html>",
        fonts = FONT_FACES.as_str(),
    )
});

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csp_allows_the_dioxus_bridge_and_nothing_remote() {
        assert!(CSP.contains("connect-src 'self' ipc: http://ipc.localhost ws://127.0.0.1:*;"));
        assert!(!CSP.contains("https:"));
        assert_eq!(
            CSP.matches('*').count(),
            1,
            "only the local websocket port is open-ended"
        );
        assert!(!CSP.contains("unsafe-eval"));
    }

    #[test]
    fn base_css_passes_theme_validation() {
        // Not uploaded, but it must follow the same rules as any theme.
        hkf_core::theme::validate_css(BASE_CSS).unwrap();
    }

    #[test]
    fn base_declares_every_token_the_spec_names() {
        for token in [
            "--bg:",
            "--bg-elevated:",
            "--text:",
            "--text-muted:",
            "--accent:",
            "--accent-contrast:",
            "--danger:",
            "--success:",
            "--font-body:",
            "--font-display:",
            "--radius:",
            "--shadow:",
            "--leader-glow:",
        ] {
            assert!(BASE_CSS.contains(token), "missing {token}");
        }
    }

    #[test]
    fn fonts_are_inline_woff2() {
        assert_eq!(FONT_FACES.matches("data:font/woff2;base64,").count(), 2);
        hkf_core::theme::validate_css(&FONT_FACES).unwrap();
    }

    #[test]
    fn previews_get_their_theme_as_text_never_as_markup() {
        assert!(PREVIEW_DOC.contains(r#"<style id="theme"></style>"#));
        assert!(PREVIEW_DOC.contains("textContent = frameElement.getAttribute(\"data-css\")"));
        assert!(PREVIEW_DOC.contains("Jason &amp; Kim"));
        assert!(PREVIEW_DOC.contains("--accent: #d4af37"));
    }

    #[test]
    fn applying_a_theme_remembers_it_and_a_missing_one_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let ocean = store
            .import_theme("ocean.css", ":root { --accent: #3fa7d6; }")
            .unwrap();
        assert!(
            apply_theme(&store, &ocean.slug)
                .unwrap()
                .contains("#3fa7d6")
        );
        assert_eq!(store.load_settings().unwrap().0.active_theme, ocean.slug);
        assert!(apply_theme(&store, "gone").is_err());
        assert_eq!(store.load_settings().unwrap().0.active_theme, ocean.slug);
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
        let (css, message) = active_theme_css(&store, "ocean");
        assert!(css.is_empty());
        assert!(message.unwrap().contains("Midnight felt"));

        store
            .import_theme("ocean.css", ":root { --accent: #3fa7d6; }")
            .unwrap();
        let (css, message) = active_theme_css(&store, "ocean");
        assert!(css.contains("#3fa7d6"));
        assert!(message.is_none());
    }
}

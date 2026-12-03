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

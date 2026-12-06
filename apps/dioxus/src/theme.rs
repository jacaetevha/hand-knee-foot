//! Stylesheets: bundled fonts, the Midnight felt base and the active theme (spec §7).
//!
//! Fonts are embedded as `data:` URLs so the app works offline, needs no asset
//! server, and the same `@font-face` CSS can go into theme previews later.

use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
pub use meldfelt_app::theme::{active_theme_css, apply_theme};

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
        meldfelt_core::theme::validate_css(BASE_CSS).unwrap();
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
    fn a_starter_theme_lists_every_base_token_and_uploads() {
        let ocean = meldfelt_core::theme::builtin("ocean").unwrap();
        let out = meldfelt_app::starter::starter_theme(BASE_CSS, ocean.css, ocean.name);
        let root = &BASE_CSS[BASE_CSS.find(":root").unwrap()..];
        let root = &root[..root.find("\n}").unwrap()];
        for line in root.lines().map(str::trim).filter(|l| l.starts_with("--")) {
            let name = &line[..line.find(':').unwrap() + 1];
            assert!(
                out.contains(&format!("  {name} ")),
                "missing {name}:\n{out}"
            );
        }
        assert!(out.contains("  --accent: #3fa7d6;\n"), "{out}");
        assert!(
            out.contains("  --success: #5fc48d;\n"),
            "base value kept: {out}"
        );
        meldfelt_core::theme::validate_css(&out).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = meldfelt_core::store::Store::open(dir.path()).unwrap();
        let meta = store.import_theme("my-theme.css", &out).unwrap();
        assert_eq!(meta.name, "My theme");
    }

    #[test]
    fn fonts_are_inline_woff2() {
        assert_eq!(FONT_FACES.matches("data:font/woff2;base64,").count(), 2);
        meldfelt_core::theme::validate_css(&FONT_FACES).unwrap();
    }

    #[test]
    fn previews_get_their_theme_as_text_never_as_markup() {
        assert!(PREVIEW_DOC.contains(r#"<style id="theme"></style>"#));
        assert!(PREVIEW_DOC.contains("textContent = frameElement.getAttribute(\"data-css\")"));
        assert!(PREVIEW_DOC.contains("Jason &amp; Kim"));
        assert!(PREVIEW_DOC.contains("--accent: #d4af37"));
    }
}

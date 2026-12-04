//! Opens the real app in a real window, under the app's real
//! Content-Security-Policy, clicks from Home to New Game and then to Themes,
//! and checks what the webview shows: fonts, theme previews (each iframe
//! must have its theme's CSS) and switching to a theme. Server-side rendering tests can't catch a blank window
//! (e.g. a CSP that blocks the Dioxus bridge); this can.
//!
//! `cargo run -p hkf-dioxus --example live_check`
//!
//! Prints `LIVE_CHECK ok {...}` and exits 0, or `LIVE_CHECK FAILED {...}` and
//! exits 1. If the webview never answers within 30 s (the bridge is blocked),
//! it prints `LIVE_CHECK FAILED timeout` and exits 2. Uses a fresh temp data
//! folder.
//!
//! The check script runs through `document::eval`, which needs `'unsafe-eval'`;
//! that is added here only. Everything else is the app's CSP unchanged.

use std::sync::Arc;

use dioxus::prelude::*;
use hkf_core::store::Store;
use hkf_dioxus::app::App;
use hkf_dioxus::theme::CSP;

const SCRIPT: &str = r#"
const out = { violations: [] };
document.addEventListener('securitypolicyviolation', e =>
    out.violations.push(e.violatedDirective + ' ' + e.blockedURI));
try {
    await new Promise(r => setTimeout(r, 1000));
    out.home = document.querySelector('h1')?.textContent;
    [...document.querySelectorAll('a')].find(a => a.textContent.trim() === 'New game')?.click();
    await new Promise(r => setTimeout(r, 1000));
    out.after_click = document.querySelector('h1')?.textContent;
    await document.fonts.ready;
    out.fonts = document.fonts.check('16px "Playfair Display"') && document.fonts.check('16px Inter');
    [...document.querySelectorAll('nav a')].find(a => a.textContent.trim() === 'Themes')?.click();
    await new Promise(r => setTimeout(r, 1500));
    out.previews = [...document.querySelectorAll('iframe.theme-preview')]
        .map(f => f.contentDocument?.getElementById('theme')?.textContent ?? null)
        .map(css => css?.match(/@name (\w+)/)?.[1] ?? css);
    [...document.querySelectorAll('button')].filter(b => b.textContent.trim() === 'Use').at(-1)?.click();
    await new Promise(r => setTimeout(r, 500));
    out.accent = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim();
} catch (e) {
    out.error = String(e);
}
dioxus.send(JSON.stringify(out));
"#;

#[component]
fn Check() -> Element {
    use_effect(|| {
        spawn(async {
            let result = match document::eval(SCRIPT).recv::<String>().await {
                Ok(json) => json,
                Err(e) => format!("{{\"error\": \"{e:?}\"}}"),
            };
            let ok = result.contains(r#""home":"Hand, Knee & Foot""#)
                && result.contains(r#""after_click":"New game""#)
                && result.contains(r#""fonts":true"#)
                && result.contains(
                    r#""previews":["","Ocean","Daylight",":root { --accent: #e07a5f; }"]"#,
                )
                && result.contains(r##""accent":"#e07a5f""##)
                && result.contains(r#""violations":[]"#);
            println!("LIVE_CHECK {} {result}", if ok { "ok" } else { "FAILED" });
            let _ = std::fs::remove_dir_all(data_dir());
            std::process::exit(if ok { 0 } else { 1 });
        });
    });
    rsx! { App {} }
}

fn data_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("hkf-live-check-{}", std::process::id()))
}

fn main() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(30));
        println!("LIVE_CHECK FAILED timeout: the webview never answered (check the CSP)");
        let _ = std::fs::remove_dir_all(data_dir());
        std::process::exit(2);
    });
    let store = Store::open(data_dir()).expect("open a temp data folder");
    store
        .import_theme("harbor.css", ":root { --accent: #e07a5f; }")
        .expect("add a theme to preview");
    let csp = CSP.replace(
        "script-src 'self' 'unsafe-inline'",
        "script-src 'self' 'unsafe-inline' 'unsafe-eval'",
    );
    let config = dioxus::desktop::Config::new()
        .with_menu(None)
        .with_custom_head(format!(
            r#"<meta http-equiv="Content-Security-Policy" content="{csp}">"#
        ));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .with_context(Arc::new(store))
        .launch(Check);
}

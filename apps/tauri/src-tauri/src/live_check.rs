//! Opens the real app in a real window, under the app's real
//! Content-Security-Policy, clicks from Home (Resume) to the Scoreboard, to
//! Score round 1, saves the round, lands on the Round summary, then opens
//! New Game, then goes to Themes through the nav bar, and checks what the
//! webview shows: the headings, the fonts, that the active theme (imported
//! and applied at startup) really applies, that every theme preview gets its
//! CSS and loads the fonts inside it, that Use restyles the app and is saved,
//! and that nothing broke the CSP. Unit tests with a mocked backend can't
//! catch a blank window (e.g. a CSP that blocks the bundle); this can.
//!
//! In `apps/tauri`: `npm run build`; then, from the repository root:
//! `cargo run --manifest-path apps/tauri/src-tauri/Cargo.toml --features live-check`
//!
//! Prints `LIVE_CHECK ok {...} persisted=true` and exits 0, or
//! `LIVE_CHECK FAILED {...} persisted=…` and exits 1. If the webview never answers within 30 s (the bundle or IPC is
//! blocked), it prints `LIVE_CHECK FAILED timeout` and exits 2. Uses a fresh
//! temp data folder (with a game to resume, the applied theme `ocean` and a
//! second theme, Rose), and removes it.
//!
//! The script runs through `Webview::eval`, which the page's CSP doesn't
//! govern, so the CSP needs no `'unsafe-eval'` for it. It reports back with
//! `__TAURI_INTERNALS__.invoke('live_check_report', …)`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use chrono::Utc;
use hkf_app::players::RosterSession;
use hkf_app::session::GameSession;
use hkf_core::game::{Game, Team};
use hkf_core::presets::hand_and_foot;
use hkf_core::store::Store;
use tauri::webview::{PageLoadEvent, PageLoadPayload};

use crate::state::AppState;

const SCRIPT: &str = r#"
(async () => {
const out = { violations: [] };
document.addEventListener('securitypolicyviolation', e =>
    out.violations.push(e.violatedDirective + ' ' + e.blockedURI));
const wait = ms => new Promise(r => setTimeout(r, ms));
const click = (sel, text) => [...document.querySelectorAll(sel)].find(el => el.textContent.trim() === text)?.click();
try {
    await wait(1000);
    out.home = document.querySelector('h1')?.textContent;
    click('a', 'Resume');
    await wait(1000);
    out.scoreboard = document.querySelector('h1')?.textContent;
    click('a', 'Score round 1');
    await wait(1500);
    out.score_round = document.querySelector('h1')?.textContent;
    click('button', 'Save round');
    await wait(1500);
    out.summary = document.querySelector('h2')?.textContent;
    location.hash = '#/new';
    await wait(1000);
    out.new_game = document.querySelector('h1')?.textContent;
    await document.fonts.ready;
    out.fonts = document.fonts.check('16px "Playfair Display"') && document.fonts.check('16px Inter');
    out.accent = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim();
    click('nav.topnav a', 'Themes');
    await wait(1500);
    out.themes = document.querySelector('h1')?.textContent;
    const frames = [...document.querySelectorAll('iframe.theme-preview')];
    out.preview_accents = frames.map(f => f.contentDocument
        ? f.contentWindow.getComputedStyle(f.contentDocument.documentElement).getPropertyValue('--accent').trim() : null);
    let previewFonts = frames.length > 0;
    for (const f of frames) {
        await f.contentDocument.fonts.ready;
        previewFonts = previewFonts && f.contentDocument.fonts.check('16px "Playfair Display"')
            && f.contentDocument.fonts.check('16px Inter');
    }
    out.preview_fonts = previewFonts;
    const rose = [...document.querySelectorAll('.theme-card')].find(c => c.querySelector('h3')?.textContent.trim() === 'Rose');
    [...(rose?.querySelectorAll('button') ?? [])].find(b => b.textContent.trim() === 'Use')?.click();
    await wait(500);
    out.used = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim();
    out.in_use = document.querySelector('.theme-card.active h3')?.textContent.trim();
} catch (e) {
    out.error = String(e);
}
await window.__TAURI_INTERNALS__.invoke('live_check_report', { json: JSON.stringify(out) });
})();
"#;

/// What a passing report contains.
const EXPECTED: [&str; 13] = [
    r#""home":"Hand, Knee & Foot""#,
    r#""scoreboard":"Hand & Foot""#,
    r#""score_round":"Score round 1""#,
    r#""summary":"Round 1""#,
    r#""new_game":"New game""#,
    r#""fonts":true"#,
    r##""accent":"#3fa7d6""##,
    r#""violations":[]"#,
    r#""themes":"Themes""#,
    r##""preview_accents":["#d4af37","#3fa7d6","#c2185b"]"##,
    r#""preview_fonts":true"#,
    r##""used":"#c2185b""##,
    r#""in_use":"Rose""#,
];

fn data_dir() -> PathBuf {
    std::env::temp_dir().join(format!("hkf-live-check-{}", std::process::id()))
}

/// Starts the 30 s timeout and opens a fresh data folder with a theme
/// applied (so startup must load it), a second theme to switch to on Themes,
/// and a game to resume.
pub fn prepare() -> Store {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(30));
        println!("LIVE_CHECK FAILED timeout: the webview never answered (check the CSP)");
        let _ = std::fs::remove_dir_all(data_dir());
        std::process::exit(2);
    });
    let store = Store::open(data_dir()).expect("open a temp data folder");
    let theme = store
        .import_theme("ocean.css", ":root { --accent: #3fa7d6; }")
        .expect("add a theme");
    hkf_app::theme::apply_theme(&store, &theme.slug).expect("apply the theme");
    store
        .import_theme("rose.css", "/* @name Rose */ :root { --accent: #c2185b; }")
        .expect("add a second theme");
    let (mut roster, _) = RosterSession::load(&store).expect("load the roster");
    let mut player = |name: &str| {
        roster
            .find_or_add(&store, name)
            .expect("add a player to the roster")
    };
    let teams = vec![
        Team::new("Ann & Bo", vec![player("Ann"), player("Bo")]),
        Team::new("Cy & Di", vec![player("Cy"), player("Di")]),
    ];
    let game = Game::new(hand_and_foot(), teams, Utc::now()).expect("a valid game");
    GameSession::create(&store, game).expect("save the game");
    store
}

static STARTED: AtomicBool = AtomicBool::new(false);

/// Runs the script once, when the first page has loaded.
pub fn on_page_load(webview: &tauri::Webview, payload: &PageLoadPayload<'_>) {
    if payload.event() == PageLoadEvent::Finished
        && !STARTED.swap(true, Ordering::SeqCst)
        && let Err(e) = webview.eval(SCRIPT)
    {
        println!("LIVE_CHECK FAILED eval: {e}");
        let _ = std::fs::remove_dir_all(data_dir());
        std::process::exit(1);
    }
}

/// The script's report: print the verdict (Rose, chosen with Use, must be
/// saved as the active theme too), clean up and exit.
#[tauri::command]
pub fn live_check_report(state: tauri::State<'_, AppState>, json: String) {
    let persisted = state
        .store
        .load_settings()
        .is_ok_and(|(s, _)| s.active_theme == "rose");
    let ok = EXPECTED.iter().all(|part| json.contains(part)) && persisted;
    println!(
        "LIVE_CHECK {} {json} persisted={persisted}",
        if ok { "ok" } else { "FAILED" }
    );
    let _ = std::fs::remove_dir_all(data_dir());
    std::process::exit(if ok { 0 } else { 1 });
}

//! Test helpers: render components and whole routes to HTML.
//!
//! Components that take event handlers need a Dioxus runtime, so tests
//! always render through a `VirtualDom` (never `dioxus_ssr::render_element`).

use std::rc::Rc;
use std::sync::Arc;

use chrono::Utc;
use dioxus::history::{History, MemoryHistory};
use dioxus::prelude::*;
use meldfelt_core::game::{Game, Team};
use meldfelt_core::ids::{GameId, PlayerId};
use meldfelt_core::rules::RuleSet;
use meldfelt_core::scoring::RoundEntry;
use meldfelt_core::store::Store;

use crate::app::App;
use crate::model::players::RosterSession;
use crate::model::session::GameSession;

/// Render a root component once.
pub fn render(root: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(root);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

/// Render the whole app at `path` (e.g. `/game/<id>`) over `store`.
/// Returns the full document, styles included.
pub fn render_route_full(store: &Arc<Store>, path: &str) -> String {
    let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(path));
    let mut dom = VirtualDom::new(App)
        .with_root_context(store.clone())
        .with_root_context(history);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

/// Like [`render_route_full`], but only the page markup (no `<style>`s, so
/// failure messages stay readable), with `&` and `'` unescaped.
pub fn render_route(store: &Arc<Store>, path: &str) -> String {
    let html = render_route_full(store, path);
    let start = html.find(r#"<div class="app""#).unwrap_or(0);
    html[start..]
        .replace("&#38;", "&")
        .replace("&amp;", "&")
        .replace("&#39;", "'")
}

/// A store in a temp folder (keep the guard alive for the test).
pub fn temp_store() -> (tempfile::TempDir, Arc<Store>) {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    (dir, store)
}

/// A saved two-team game with roster players "Ann & Bo" vs "Cy & Di".
pub fn saved_game(store: &Store, rules: RuleSet) -> Game {
    let (mut roster, _) = RosterSession::load(store).unwrap();
    let ids: Vec<PlayerId> = ["Ann", "Bo", "Cy", "Di"]
        .iter()
        .map(|n| roster.find_or_add(store, n).unwrap())
        .collect();
    let teams = vec![
        Team::new("Ann & Bo", vec![ids[0], ids[1]]),
        Team::new("Cy & Di", vec![ids[2], ids[3]]),
    ];
    let game = Game::new(rules, teams, Utc::now()).unwrap();
    GameSession::create(store, game).unwrap().game
}

/// Record the next round of a saved game; `entries(i)` is team `i`'s entry.
pub fn play_round(store: &Store, id: GameId, entries: impl Fn(usize) -> RoundEntry) {
    let mut session = GameSession::load(store, id).unwrap();
    let all: Vec<RoundEntry> = (0..session.game.teams.len()).map(entries).collect();
    session
        .update(store, |g| g.record_round(all, Utc::now()))
        .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use meldfelt_core::presets::hand_and_foot;

    #[test]
    fn helpers_save_a_game_and_record_rounds() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let teams = game.team_ids();
        play_round(&store, game.id, |i| RoundEntry::empty(teams[i]));
        let saved = GameSession::load(&store, game.id).unwrap().game;
        assert_eq!(saved.rounds.len(), 1);
        assert_eq!(saved.teams[1].name, "Cy & Di");
    }

    #[test]
    fn render_runs_components_inside_a_runtime() {
        fn root() -> Element {
            let count = use_signal(|| 3);
            rsx! { p { "count {count}" } }
        }
        assert_eq!(render(root), "<p>count 3</p>");
    }
}

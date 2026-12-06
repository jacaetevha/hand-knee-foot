//! One module per screen (spec §8), plus what the game screens share.

pub mod history;
pub mod home;
pub mod new_game;
pub mod players;
pub mod round_summary;
pub mod rule_editor;
pub mod rules;
pub mod score_round;
pub mod scoreboard;
pub mod settings;
pub mod themes;

use dioxus::prelude::*;
use meldfelt_core::error::GameError;
use meldfelt_core::game::Game;
use meldfelt_core::ids::{GameId, PresetId};
use meldfelt_core::rules::RuleSet;

use crate::app::Route;
use crate::components::conflict::{ConflictDialog, ConflictKind};
use crate::model::session::{GameSession, SessionError};
use crate::state::{AppState, use_app};

/// Every saved game, with toasts for files that were set aside or are from a
/// newer app (the "newer" notice once per run). Never fails: an error is a
/// toast and an empty list.
pub fn list_games(app: &mut AppState) -> Vec<Game> {
    match app.store().list_games() {
        Ok(listing) => {
            for file in &listing.quarantined {
                app.error(format!(
                    "A saved game was unreadable and was set aside as {file}."
                ));
            }
            if !listing.newer.is_empty() && !*app.warned_newer_games.peek() {
                app.warned_newer_games.set(true);
                app.error(format!(
                    "{} saved game(s) are from a newer version of the app and are hidden.",
                    listing.newer.len()
                ));
            }
            listing
                .items
                .into_iter()
                .map(|loaded| loaded.value)
                .collect()
        }
        Err(e) => {
            app.error(format!("Couldn't list saved games: {e}"));
            Vec::new()
        }
    }
}

/// Built-in and custom rule sets, and the built-ins that have been edited,
/// with a toast for any file set aside. On error, the built-ins alone (they
/// need no files).
pub fn list_presets_with_edits(app: &mut AppState) -> (Vec<RuleSet>, Vec<PresetId>) {
    match app.store().list_presets() {
        Ok(listing) => {
            for file in &listing.quarantined {
                app.error(format!(
                    "A rule set was unreadable and was set aside as {file}."
                ));
            }
            if !listing.newer.is_empty() && !*app.warned_newer_presets.peek() {
                app.warned_newer_presets.set(true);
                app.error(format!(
                    "{} rule set(s) are from a newer version of the app and are hidden.",
                    listing.newer.len()
                ));
            }
            (listing.items, listing.edited)
        }
        Err(e) => {
            app.error(format!("Couldn't list rule sets: {e}"));
            (meldfelt_core::presets::builtin_presets(), Vec::new())
        }
    }
}

/// [`list_presets_with_edits`] without the edits (New Game).
pub fn list_presets(app: &mut AppState) -> Vec<RuleSet> {
    list_presets_with_edits(app).0
}

/// A game screen's state: the loaded session (or why it couldn't load) and
/// a save waiting on the conflict dialog.
#[derive(Clone, Copy)]
pub struct GameHandle {
    pub session: Signal<Result<GameSession, String>>,
    pending: Signal<Option<(ConflictKind, Game)>>,
}

/// Load the game for a route. Loads once per mounted screen.
pub fn use_game(id: GameId) -> GameHandle {
    let app = use_app();
    let session =
        use_signal(move || GameSession::load(&app.store(), id).map_err(|e| e.to_string()));
    let pending = use_signal(|| None);
    GameHandle { session, pending }
}

impl GameHandle {
    /// Save a change. `true` if it was saved; otherwise the reason is shown
    /// (a toast, or the conflict dialog) and the screen keeps its state.
    pub fn apply(
        mut self,
        mut app: AppState,
        change: impl FnOnce(&mut Game) -> Result<(), GameError>,
    ) -> bool {
        let store = app.store();
        let result = match &mut *self.session.write() {
            Ok(session) => session.update(&store, change),
            Err(_) => return false,
        };
        match result {
            Ok(()) => true,
            Err(SessionError::Conflict { pending }) => {
                self.pending.set(Some((ConflictKind::Changed, *pending)));
                false
            }
            Err(SessionError::Deleted { pending }) => {
                self.pending.set(Some((ConflictKind::Deleted, *pending)));
                false
            }
            Err(e) => {
                app.error(e.to_string());
                false
            }
        }
    }
}

/// Renders the conflict dialog while a save is waiting on it.
/// `on_resolved(true)`: our version was saved after all (carry on as if the
/// save succeeded). `on_resolved(false)`: we took the version on disk.
#[component]
pub fn ConflictResolver(handle: GameHandle, on_resolved: EventHandler<bool>) -> Element {
    let mut app = use_app();
    let nav = use_navigator();
    let mut handle = handle;
    let Some((kind, _)) = handle.pending.read().clone() else {
        return rsx! {};
    };

    let theirs = move |_| {
        handle.pending.set(None);
        let store = app.store();
        match kind {
            ConflictKind::Changed => {
                let result = match &mut *handle.session.write() {
                    Ok(session) => session.reload(&store).map_err(|e| e.to_string()),
                    Err(e) => Err(e.clone()),
                };
                match result {
                    Ok(()) => app.info("Reloaded the saved version."),
                    Err(e) => app.error(e),
                }
                on_resolved.call(false);
            }
            ConflictKind::Deleted => {
                nav.push(Route::Home {});
            }
        }
    };
    let mine = move |_| {
        let Some((_, game)) = handle.pending.take() else {
            return;
        };
        let store = app.store();
        let result = match &mut *handle.session.write() {
            Ok(session) => session.overwrite(&store, game).map_err(|e| e.to_string()),
            Err(e) => Err(e.clone()),
        };
        match result {
            Ok(()) => on_resolved.call(true),
            Err(e) => app.error(e),
        }
    };
    rsx! { ConflictDialog { kind, on_theirs: theirs, on_mine: mine } }
}

impl PartialEq for GameHandle {
    fn eq(&self, other: &Self) -> bool {
        self.session == other.session && self.pending == other.pending
    }
}

/// Shown when a game can't be opened.
#[component]
pub fn LoadFailed(message: String) -> Element {
    rsx! {
        main { class: "page",
            div { class: "card",
                h2 { "Couldn't open this game" }
                p { class: "error", "{message}" }
                Link { class: "button primary", to: Route::Home {}, "Home" }
            }
        }
    }
}

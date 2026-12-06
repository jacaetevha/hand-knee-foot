//! App-wide state, shared with every screen through Dioxus context.

use std::sync::Arc;

use dioxus::prelude::*;
use meldfelt_core::error::RosterError;
use meldfelt_core::roster::Roster;
use meldfelt_core::store::Store;
use meldfelt_core::theme::BUILTIN_THEME_SLUG;

use crate::model::import::ImportPlan;
use crate::model::players::RosterSession;
use crate::theme;

/// How long an info toast stays up.
const INFO_TOAST_TIME: std::time::Duration = std::time::Duration::from_secs(4);

#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub message: String,
    pub error: bool,
}

#[derive(Clone, Copy)]
pub struct AppState {
    /// Set at launch (`LaunchBuilder::with_context`); tests give a temp store.
    pub store: Signal<Arc<Store>>,
    pub roster: Signal<RosterSession>,
    /// The active theme's slug, and its CSS (empty for Midnight felt).
    pub active_theme: Signal<String>,
    pub theme_css: Signal<String>,
    pub toasts: Signal<Vec<Toast>>,
    /// An import waiting for "Replace yours / Keep both / Cancel".
    pub pending_import: Signal<Option<ImportPlan>>,
    /// Bumped by every import, so an open Scoreboard reloads (see
    /// `Scoreboard` in screens/scoreboard.rs).
    pub imports: Signal<u64>,
    /// How many conflict dialogs are showing (each counts itself in while
    /// mounted); see [`AppState::modal_open`].
    pub open_dialogs: Signal<u32>,
    /// The game type picked on Players & Stats this run: `None` until one is
    /// picked (the most played type is shown), `Some("")` for All games.
    pub stats_rules: Signal<Option<String>>,
    next_toast: Signal<u64>,
    /// Some notices are worth saying once per run, not on every visit to Home.
    pub warned_newer_games: Signal<bool>,
    pub warned_newer_presets: Signal<bool>,
}

impl AppState {
    /// Build the state from the store, with toasts for anything that went
    /// wrong while loading (nothing here is fatal).
    pub fn load(store: Arc<Store>) -> Self {
        let mut messages = Vec::new();
        let roster = match RosterSession::load(&store) {
            Ok((roster, quarantined)) => {
                if let Some(file) = quarantined {
                    messages.push(format!(
                        "The player list was unreadable and was set aside as {file}."
                    ));
                }
                roster
            }
            Err(e) => {
                messages.push(format!("Couldn't load players: {e}"));
                RosterSession {
                    roster: Default::default(),
                    revision: meldfelt_core::store::Revision::absent(),
                }
            }
        };
        let active = match store.load_settings() {
            Ok((settings, quarantined)) => {
                if let Some(file) = quarantined {
                    messages.push(format!(
                        "Settings were unreadable and were set aside as {file}."
                    ));
                }
                settings.active_theme
            }
            Err(e) => {
                messages.push(format!("Couldn't load settings: {e}"));
                String::new()
            }
        };
        let (css, theme_message) = theme::active_theme_css(&store, &active);
        // A theme that couldn't be loaded means Midnight felt is showing.
        let active = if theme_message.is_some() || active.is_empty() {
            BUILTIN_THEME_SLUG.to_string()
        } else {
            active
        };
        messages.extend(theme_message);

        let mut state = Self {
            store: Signal::new(store),
            roster: Signal::new(roster),
            active_theme: Signal::new(active),
            theme_css: Signal::new(css),
            toasts: Signal::new(Vec::new()),
            pending_import: Signal::new(None),
            imports: Signal::new(0),
            open_dialogs: Signal::new(0),
            stats_rules: Signal::new(None),
            next_toast: Signal::new(0),
            warned_newer_games: Signal::new(false),
            warned_newer_presets: Signal::new(false),
        };
        for message in messages {
            state.error(message);
        }
        state
    }

    /// A dialog is waiting on an answer (the import prompt, or a conflict
    /// holding an unsaved change): menu actions that navigate or import
    /// must wait, or the change behind it is dropped. Doesn't subscribe.
    pub fn modal_open(&self) -> bool {
        self.pending_import.peek().is_some() || *self.open_dialogs.peek() > 0
    }

    pub fn store(&self) -> Arc<Store> {
        self.store.peek().clone()
    }

    /// Change the roster through the shared session, so every open screen
    /// sees the new names; a failure is an error toast and `None`.
    pub fn change_roster<T>(
        &mut self,
        edit: impl FnMut(&mut Roster) -> Result<T, RosterError>,
    ) -> Option<T> {
        let store = self.store();
        let mut session = self.roster.peek().clone();
        let result = session.change(&store, edit);
        // Even a failed change may have reloaded a newer roster: keep it.
        self.roster.set(session);
        match result {
            Ok(value) => Some(value),
            Err(message) => {
                self.error(message);
                None
            }
        }
    }

    /// Switch theme now and remember it (spec §7); a failure is a toast and
    /// leaves the current theme on.
    pub fn switch_theme(&mut self, slug: &str) -> bool {
        match theme::apply_theme(&self.store(), slug) {
            Ok(css) => {
                self.theme_css.set(css);
                self.active_theme.set(slug.to_string());
                true
            }
            Err(e) => {
                self.error(format!("Couldn't switch theme: {e}"));
                false
            }
        }
    }

    pub fn info(&mut self, message: impl Into<String>) {
        self.push(message.into(), false);
    }

    pub fn error(&mut self, message: impl Into<String>) {
        self.push(message.into(), true);
    }

    fn push(&mut self, message: String, error: bool) {
        let id = *self.next_toast.peek();
        self.next_toast.set(id + 1);
        let mut toasts = self.toasts.write();
        toasts.push(Toast { id, message, error });
        // Keep the newest few.
        let excess = toasts.len().saturating_sub(4);
        toasts.drain(..excess);
        drop(toasts);
        // Info clears itself; errors stay until dismissed, so they get read.
        if !error {
            let mut state = *self;
            // `spawn_forever`: the timer must outlive the screen that showed
            // the toast (a plain `spawn` dies with its component).
            dioxus::core::spawn_forever(async move {
                tokio::time::sleep(INFO_TOAST_TIME).await;
                state.dismiss(id);
            });
        }
    }

    pub fn dismiss(&mut self, id: u64) {
        self.toasts.write().retain(|t| t.id != id);
    }
}

/// The state, from any component below `App`.
pub fn use_app() -> AppState {
    use_context::<AppState>()
}

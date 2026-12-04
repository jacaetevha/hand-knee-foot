//! The state every command sees: the store, the roster, the active theme
//! and the startup notices.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use hkf_app::players::RosterSession;
use hkf_core::store::{Revision, Store};
use hkf_core::theme::BUILTIN_THEME_SLUG;

use crate::view::ActiveTheme;

pub struct AppState {
    pub store: Store,
    pub roster: Mutex<RosterSession>,
    pub theme: Mutex<ActiveTheme>,
    notices: Mutex<Vec<String>>,
    warned_newer_games: AtomicBool,
    warned_newer_presets: AtomicBool,
}

/// Lock without ever panicking: a poisoned lock still holds usable data.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl AppState {
    /// Mirrors `apps/dioxus/src/state.rs` `AppState::load`: the same
    /// messages, kept as startup notices instead of toasts.
    pub fn load(store: Store) -> Self {
        let mut notices = Vec::new();
        let roster = match RosterSession::load(&store) {
            Ok((roster, quarantined)) => {
                if let Some(file) = quarantined {
                    notices.push(format!(
                        "The player list was unreadable and was set aside as {file}."
                    ));
                }
                roster
            }
            Err(e) => {
                notices.push(format!("Couldn't load players: {e}"));
                RosterSession {
                    roster: Default::default(),
                    revision: Revision::absent(),
                }
            }
        };
        let active = match store.load_settings() {
            Ok((settings, quarantined)) => {
                if let Some(file) = quarantined {
                    notices.push(format!(
                        "Settings were unreadable and were set aside as {file}."
                    ));
                }
                settings.active_theme
            }
            Err(e) => {
                notices.push(format!("Couldn't load settings: {e}"));
                String::new()
            }
        };
        let (css, theme_message) = hkf_app::theme::active_theme_css(&store, &active);
        // A theme that couldn't be loaded means Midnight felt is showing.
        let slug = if theme_message.is_some() || active.is_empty() {
            BUILTIN_THEME_SLUG.to_string()
        } else {
            active
        };
        notices.extend(theme_message);

        Self {
            store,
            roster: Mutex::new(roster),
            theme: Mutex::new(ActiveTheme { slug, css }),
            notices: Mutex::new(notices),
            warned_newer_games: AtomicBool::new(false),
            warned_newer_presets: AtomicBool::new(false),
        }
    }

    /// The startup notices, once (later calls get none).
    pub fn take_notices(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.notices))
    }

    /// `swap(true)`: true the first time only ("newer" notices are said once per run).
    pub fn first_newer_games_notice(&self) -> bool {
        !self.warned_newer_games.swap(true, Ordering::SeqCst)
    }

    pub fn first_newer_presets_notice(&self) -> bool {
        !self.warned_newer_presets.swap(true, Ordering::SeqCst)
    }
}

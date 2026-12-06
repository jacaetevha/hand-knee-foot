//! Export and import of `.hkf` game files: dialogs, file reads and writes,
//! and toasts around `meldfelt_app::import` (spec 2026-12-05 §5.4).

use std::path::Path;

use chrono::Local;
use dioxus::prelude::*;
use dioxus::router::Navigator;
use meldfelt_core::error::ExchangeError;
use meldfelt_core::exchange::{FILE_EXTENSION, export_file_name, export_game};
use meldfelt_core::ids::GameId;

use crate::model::import::{ImportChoice, ImportPlan, apply_import, imported_message, plan_import};
use crate::routes::Route;
use crate::state::AppState;

const FILTER_NAME: &str = "Hand, Knee & Foot game";

/// File › Export Game…: save the game as it is on disk.
pub async fn export(mut app: AppState, id: GameId) {
    let store = app.store();
    let game = match store.load_game(id) {
        Ok(loaded) => loaded.value,
        Err(e) => return app.error(format!("Couldn't export the game: {e}")),
    };
    let exported = export_game(&game, &app.roster.peek().roster);
    let text = match exported {
        Ok(text) => text,
        Err(e) => return app.error(format!("Couldn't export the game: {e}")),
    };
    let name = export_file_name(&game, game.created_at.with_timezone(&Local).date_naive());
    let target = rfd::AsyncFileDialog::new()
        .set_title("Export game")
        .set_file_name(&name)
        .add_filter(FILTER_NAME, &[FILE_EXTENSION])
        .save_file()
        .await;
    let Some(target) = target else { return };
    let file = target.file_name();
    match std::fs::write(target.path(), text) {
        Ok(()) => app.info(format!("Exported {file}, ready to attach to an email.")),
        Err(e) => app.error(format!("Couldn't save {file}: {e}")),
    }
}

/// File › Import Game…
pub async fn pick_and_import(app: AppState, nav: Navigator) {
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Import game")
        .add_filter(FILTER_NAME, &[FILE_EXTENSION])
        .pick_file()
        .await;
    if let Some(file) = picked {
        import_file(app, nav, file.path());
    }
}

/// Import from a path (the dialog, a double-click, or the command line).
pub fn import_file(mut app: AppState, nav: Navigator, path: &Path) {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    if dioxus::router::router().current::<Route>().is_editing() {
        return app.error(finish_editing_first(&format!("{name} again")));
    }
    // The import prompt, or a conflict holding an unsaved change: opening
    // the game now would drop the change or stack a second prompt.
    if app.modal_open() {
        return app.error("Answer the dialog that's open first.");
    }
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        // Not UTF-8 text, so not one of ours.
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
            return app.error(ExchangeError::NotAGameFile.to_string());
        }
        Err(e) => return app.error(format!("Couldn't read {name}: {e}")),
    };
    let planned = plan_import(&app.store(), &app.roster.peek().roster, &text);
    let plan = match planned {
        Ok(plan) => plan,
        Err(message) => return app.error(message),
    };
    if plan.identical() {
        app.imports += 1;
        nav.push(Route::Scoreboard { id: plan.game.id });
        app.info("Already up to date.");
    } else if plan.existing.is_some() {
        app.pending_import.set(Some(plan));
    } else {
        finish_import(app, nav, &plan, ImportChoice::New);
    }
}

/// Imports wait until an editing screen is finished or cancelled: opening
/// the game would leave it and drop the edits.
pub fn finish_editing_first(what: &str) -> String {
    format!("Finish or cancel what you're editing, then import {what}.")
}

/// Save the import and open the game.
pub fn finish_import(mut app: AppState, nav: Navigator, plan: &ImportPlan, choice: ImportChoice) {
    let store = app.store();
    let mut roster = app.roster.peek().clone();
    let result = apply_import(&store, &mut roster, plan, choice);
    // Even a failed import may have saved new players: keep what's on disk.
    app.roster.set(roster);
    match result {
        Ok(imported) => {
            app.imports += 1;
            nav.push(Route::Scoreboard { id: imported.id });
            app.info(imported_message(&plan.title(), imported.added.len()));
        }
        Err(message) => app.error(message),
    }
}

//! The dialog for a save that hit a conflict or a deleted file (spec §9).

use dioxus::prelude::*;

use crate::state::use_app;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    /// Changed elsewhere: Reload or Overwrite.
    Changed,
    /// Deleted elsewhere: Keep (save it again) or Discard.
    Deleted,
}

#[component]
pub fn ConflictDialog(
    kind: ConflictKind,
    /// Reload (Changed) or Discard (Deleted).
    on_theirs: EventHandler<()>,
    /// Overwrite (Changed) or Keep (Deleted).
    on_mine: EventHandler<()>,
) -> Element {
    // Count this dialog in while it's up, so menu shortcuts wait for an
    // answer instead of navigating away from the unsaved change.
    let mut open_dialogs = use_app().open_dialogs;
    use_hook(move || open_dialogs += 1);
    use_drop(move || {
        // The app's state may already be gone when the window closes.
        if let Ok(mut count) = open_dialogs.try_write() {
            *count = count.saturating_sub(1);
        }
    });
    let (title, body, theirs, mine) = match kind {
        ConflictKind::Changed => (
            "Changed somewhere else",
            "This was saved from another window or app since you opened it.",
            "Reload theirs",
            "Overwrite with mine",
        ),
        ConflictKind::Deleted => (
            "Deleted somewhere else",
            "This was deleted from another window or app.",
            "Discard",
            "Keep it",
        ),
    };
    rsx! {
        div { class: "backdrop",
            div { class: "card dialog", role: "alertdialog", "aria-modal": "true",
                h3 { "{title}" }
                p { class: "muted", "{body}" }
                div { class: "row",
                    button { onclick: move |_| on_theirs.call(()), "{theirs}" }
                    button {
                        class: "primary",
                        // Take focus so the keyboard is in the dialog, not
                        // on the page behind it.
                        onmounted: move |e| async move {
                            let _ = e.set_focus(true).await;
                        },
                        onclick: move |_| on_mine.call(()),
                        "{mine}"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::state::AppState;
    use crate::testing::temp_store;

    thread_local! {
        static HANDLES: RefCell<Option<(AppState, Signal<bool>)>> = const { RefCell::new(None) };
    }

    #[test]
    fn an_open_conflict_dialog_counts_as_a_modal_until_it_goes_away() {
        fn root() -> Element {
            // Keep the temp folder for the life of the test.
            let (_, store) = &*use_hook(|| Rc::new(temp_store()));
            let app = use_context_provider(|| AppState::load(store.clone()));
            let show = use_signal(|| true);
            use_hook(|| HANDLES.with(|h| *h.borrow_mut() = Some((app, show))));
            rsx! {
                if show() {
                    ConflictDialog {
                        kind: ConflictKind::Changed,
                        on_theirs: |_| {},
                        on_mine: |_| {},
                    }
                }
            }
        }
        let mut dom = VirtualDom::new(root);
        dom.rebuild_in_place();
        let (app, mut show) = HANDLES.with(|h| h.borrow().unwrap());
        assert!(dom.in_runtime(|| app.modal_open()));

        dom.in_runtime(|| show.set(false));
        dom.render_immediate(&mut dioxus::core::NoOpMutations);
        assert!(!dom.in_runtime(|| app.modal_open()));
    }
}

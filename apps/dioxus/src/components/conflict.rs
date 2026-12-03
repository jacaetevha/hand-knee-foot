//! The dialog for a save that hit a conflict or a deleted file (spec §9).

use dioxus::prelude::*;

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
    let (title, body, theirs, mine) = match kind {
        ConflictKind::Changed => (
            "Changed somewhere else",
            "This game was saved from another window or app since you opened it.",
            "Reload theirs",
            "Overwrite with mine",
        ),
        ConflictKind::Deleted => (
            "Deleted somewhere else",
            "This game was deleted from another window or app.",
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
                    button { class: "primary", onclick: move |_| on_mine.call(()), "{mine}" }
                }
            }
        }
    }
}

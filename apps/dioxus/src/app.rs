//! The root component, routes and the shell around every screen.

use std::sync::Arc;

use dioxus::prelude::*;
use hkf_core::store::Store;

use crate::state::{AppState, use_app};
use crate::theme::{BASE_CSS, FONT_FACES};

pub use crate::routes::Route;

/// The store comes from context (`LaunchBuilder::with_context` in `main`,
/// `VirtualDom::with_root_context` in tests).
#[component]
pub fn App() -> Element {
    let store = use_context::<Arc<Store>>();
    use_context_provider(|| AppState::load(store));
    rsx! { Router::<Route> {} }
}

#[component]
pub fn Shell() -> Element {
    let app = use_app();
    // Theme CSS goes in as the text of a <style> element (never parsed as
    // HTML), so `</style` in a theme couldn't escape it even if it got past
    // the core's check (spec §7).
    rsx! {
        style { {FONT_FACES.as_str()} }
        style { {BASE_CSS} }
        style { id: "active-theme", {app.theme_css.read().clone()} }
        div { class: "app",
            header { class: "topbar",
                Link { class: "brand", to: Route::Home {},
                    span { class: "suits",
                        span { class: "suit-black", "♠" }
                        span { class: "suit-red", "♥" }
                        span { class: "suit-black", "♣" }
                        span { class: "suit-red", "♦" }
                    }
                    "Hand, Knee & Foot"
                }
                div { class: "spacer" }
            }
            Outlet::<Route> {}
            Toasts {}
        }
    }
}

#[component]
fn Toasts() -> Element {
    let mut app = use_app();
    let toasts = app.toasts.read().clone();
    rsx! {
        div { class: "toasts", role: "status",
            for toast in toasts {
                div { key: "{toast.id}", class: if toast.error { "toast error" } else { "toast" },
                    span { class: "message", "{toast.message}" }
                    button { class: "ghost", "aria-label": "Dismiss", onclick: move |_| app.dismiss(toast.id), "✕" }
                }
            }
        }
    }
}

#[component]
pub fn NotFound(segments: Vec<String>) -> Element {
    rsx! {
        main { class: "page",
            div { class: "card",
                h2 { "Nothing here" }
                p { class: "muted", "That page doesn't exist." }
                Link { class: "button primary", to: Route::Home {}, "Home" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{render_route, temp_store};

    #[test]
    fn unknown_pages_fail_gently() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/no/such/page");
        assert!(html.contains("Nothing here"), "{html}");
    }
}

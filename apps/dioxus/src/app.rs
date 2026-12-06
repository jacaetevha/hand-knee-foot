//! The root component, routes and the shell around every screen.

use std::path::PathBuf;
use std::sync::Arc;

use dioxus::desktop::DesktopContext;
use dioxus::prelude::*;
use meldfelt_core::store::Store;

use crate::components::import_prompt::ImportPrompt;
use crate::exchange;
use crate::opener::Opener;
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
    // Editing screens have their own Cancel, which asks before discarding;
    // a nav link there would drop the edits in one click.
    let editing = use_route::<Route>().is_editing();
    // Only in a real window: SSR tests have none.
    let opener = try_use_context::<Arc<Opener>>();
    // Only in a real window: SSR tests have no desktop context.
    let desktop = try_use_context::<DesktopContext>().is_some();
    let pending = app.pending_import.read().clone();
    let nav = use_navigator();
    let brand = rsx! {
        span { class: "suits",
            span { class: "suit-black", "♠" }
            span { class: "suit-red", "♥" }
            span { class: "suit-black", "♣" }
            span { class: "suit-red", "♦" }
        }
        "Hand, Knee & Foot"
    };
    // Theme CSS goes in as the text of a <style> element (never parsed as
    // HTML), so `</style` in a theme couldn't escape it even if it got past
    // the core's check (spec §7).
    rsx! {
        style { {FONT_FACES.as_str()} }
        style { {BASE_CSS} }
        style { id: "active-theme", {app.theme_css.read().clone()} }
        div { class: "app",
            header { class: "topbar",
                if editing {
                    span { class: "brand", {brand.clone()} }
                } else {
                    Link { class: "brand", to: Route::Home {}, {brand} }
                }
                div { class: "spacer" }
                if !editing {
                    nav { class: "topnav", "aria-label": "Main",
                        for (label, route) in nav_links() {
                            Link { to: route, active_class: "active", "{label}" }
                        }
                    }
                }
            }
            Outlet::<Route> {}
            Toasts {}
            if let Some(plan) = pending {
                ImportPrompt {
                    plan: plan.clone(),
                    on_choice: move |choice| {
                        let mut app = app;
                        app.pending_import.set(None);
                        if let Some(choice) = choice {
                            exchange::finish_import(app, nav, &plan, choice);
                        }
                    },
                }
            }
            if let Some(opener) = opener {
                OpenFiles { opener }
            }
            if desktop {
                crate::menu::MenuBridge {}
            }
        }
    }
}

/// Every screen you can reach from anywhere (spec §8.1).
pub fn nav_links() -> [(&'static str, Route); 5] {
    [
        ("History", Route::History {}),
        ("Players & Stats", Route::Players {}),
        ("Rules", Route::Rules {}),
        ("Themes", Route::Themes {}),
        ("Settings", Route::Settings {}),
    ]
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

/// Feeds files opened from outside (Finder, command line) into Import.
#[component]
fn OpenFiles(opener: Arc<Opener>) -> Element {
    let app = use_app();
    let nav = use_navigator();
    let files = use_coroutine(move |mut rx: UnboundedReceiver<PathBuf>| async move {
        while let Ok(path) = rx.recv().await {
            exchange::import_file(app, nav, &path);
        }
    });
    use_hook(move || {
        let tx = files.tx();
        opener.connect(Box::new(move |path| {
            let _ = tx.unbounded_send(path);
        }));
    });
    rsx! {}
}

#[cfg(test)]
mod tests {
    use meldfelt_core::presets::hand_and_foot;

    use crate::testing::{render_route, saved_game, temp_store};

    #[test]
    fn unknown_pages_fail_gently() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/no/such/page");
        assert!(html.contains("Nothing here"), "{html}");
    }

    #[test]
    fn editing_screens_hide_the_nav_so_edits_are_not_dropped() {
        let (_dir, store) = temp_store();
        let game = saved_game(&store, hand_and_foot());
        let html = render_route(&store, &format!("/game/{}/round/0", game.id));
        assert!(!html.contains(r#"href="/history""#), "{html}");
        assert!(
            !html.contains(r#"href="/""#),
            "the brand isn't a link: {html}"
        );
        let html = render_route(&store, &format!("/game/{}", game.id));
        assert!(html.contains(r#"href="/history""#), "{html}");
    }

    #[test]
    fn every_page_links_to_every_section() {
        let (_dir, store) = temp_store();
        let html = render_route(&store, "/no/such/page");
        for path in ["/history", "/players", "/rules", "/themes", "/settings"] {
            assert!(
                html.contains(&format!(r#"href="{path}""#)),
                "{path}: {html}"
            );
        }
    }
}

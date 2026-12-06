//! Settings: the theme and the data folder (spec §8.10).

use dioxus::prelude::*;
use meldfelt_core::theme::BUILTIN_THEME_SLUG;

use crate::app::Route;
use crate::os::open_folder;
use crate::state::use_app;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[component]
pub fn Settings() -> Element {
    let mut app = use_app();
    let mut failed_switches = use_signal(|| 0u32);
    let themes = use_hook(move || match app.store().list_themes() {
        Ok(themes) => themes,
        Err(e) => {
            app.error(format!("Couldn't list themes: {e}"));
            meldfelt_core::theme::builtin_themes()
        }
    });
    let folder = app.store().root().to_path_buf();
    let active = app.active_theme.read().clone();
    // A failed switch leaves `active` as it was, so nothing in the menu would
    // re-render; a new key remounts it showing the theme that is still on.
    let menu = failed_switches();

    rsx! {
        main { class: "page",
            div { class: "page-header", h1 { "Settings" } }

            section { class: "card",
                h2 { "Theme" }
                div { class: "row",
                    for menu in std::iter::once(menu) {
                        select {
                            key: "{menu}",
                            "aria-label": "Theme",
                            onchange: move |e| {
                                if !app.switch_theme(&e.value()) {
                                    *failed_switches.write() += 1;
                                }
                            },
                            for theme in themes.iter() {
                                option { value: "{theme.slug}", selected: theme.slug == active, "{theme.name}" }
                            }
                        }
                    }
                    button {
                        class: "ghost",
                        disabled: active == BUILTIN_THEME_SLUG,
                        onclick: move |_| { app.switch_theme(BUILTIN_THEME_SLUG); },
                        "Reset to Midnight felt"
                    }
                    Link { class: "button ghost", to: Route::Themes {}, "Manage themes" }
                }
                p { class: "faint",
                    "If a theme ever makes the app unreadable, start it with "
                    code { "--reset-theme" }
                    "."
                }
            }

            section { class: "card",
                h2 { "Your data" }
                p { class: "muted",
                    "Games, players, rules and themes are plain files in this folder. "
                    "Back it up or sync it like any other folder."
                }
                code { class: "path", "{folder.display()}" }
                div { class: "row",
                    button {
                        onclick: move |_| {
                            if let Err(e) = open_folder(&folder) {
                                app.error(format!("Couldn't open the folder: {e}"));
                            }
                        },
                        "Open data folder"
                    }
                }
            }

            section { class: "card",
                h2 { "About" }
                p { class: "muted", "Meldfelt, a scorer for Hand & Foot and Hand, Knee & Foot. Version {VERSION}." }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{render_route, temp_store};

    #[test]
    fn settings_show_the_theme_and_the_data_folder() {
        let (dir, store) = temp_store();
        store
            .import_theme("harbor.css", ":root { --accent: #3fa7d6; }")
            .unwrap();
        let html = render_route(&store, "/settings");
        assert!(html.contains(r#"value="midnight-felt" selected"#), "{html}");
        for name in [">Ocean<", ">Daylight<", ">harbor<"] {
            assert!(html.contains(name), "{name}: {html}");
        }
        assert!(html.contains(&dir.path().display().to_string()), "{html}");
        assert!(html.contains("Open data folder"), "{html}");
        assert!(html.contains("--reset-theme"), "{html}");
    }
}

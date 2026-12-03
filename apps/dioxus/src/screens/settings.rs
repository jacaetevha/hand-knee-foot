//! Settings: the theme and the data folder (spec §8.10).

use dioxus::prelude::*;
use hkf_core::theme::BUILTIN_THEME_SLUG;

use crate::app::Route;
use crate::os::open_folder;
use crate::state::use_app;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[component]
pub fn Settings() -> Element {
    let mut app = use_app();
    let themes = use_hook(move || match app.store().list_themes() {
        Ok(themes) => themes,
        Err(e) => {
            app.error(format!("Couldn't list themes: {e}"));
            vec![hkf_core::theme::builtin_theme()]
        }
    });
    let folder = app.store().root().to_path_buf();
    let active = app.active_theme.read().clone();

    rsx! {
        main { class: "page",
            div { class: "page-header", h1 { "Settings" } }

            section { class: "card",
                h2 { "Theme" }
                div { class: "row",
                    select {
                        "aria-label": "Theme",
                        // Bound to the theme in use, so a failed switch
                        // shows the theme that is still on.
                        value: "{active}",
                        onchange: move |e| { app.switch_theme(&e.value()); },
                        for theme in themes {
                            option { value: "{theme.slug}", selected: theme.slug == active, "{theme.name}" }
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
                p { class: "muted", "Hand, Knee & Foot scorer, version {VERSION}." }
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
            .import_theme("ocean.css", ":root { --accent: #3fa7d6; }")
            .unwrap();
        let html = render_route(&store, "/settings");
        assert!(html.contains(r#"value="midnight-felt" selected"#), "{html}");
        assert!(html.contains(">ocean<"), "{html}");
        assert!(html.contains(&dir.path().display().to_string()), "{html}");
        assert!(html.contains("Open data folder"), "{html}");
        assert!(html.contains("--reset-theme"), "{html}");
    }
}

//! Themes: a live preview of each, switch, upload and delete (spec §7, §8.9).

use dioxus::prelude::*;
use meldfelt_core::error::{StoreError, ThemeError};
use meldfelt_core::theme::{BUILTIN_THEME_SLUG, ThemeMeta};

use crate::state::{AppState, use_app};
use meldfelt_app::starter::starter_theme;

use crate::theme::{BASE_CSS, PREVIEW_DOC};

#[derive(Debug, Clone, PartialEq)]
struct ThemeCard {
    meta: ThemeMeta,
    /// Empty for Midnight felt.
    css: String,
}

/// Every theme with its CSS. A theme deleted mid-scan is skipped; a listing
/// error is a toast, and the built-in themes are always there.
fn load_themes(app: &mut AppState) -> Vec<ThemeCard> {
    let store = app.store();
    let metas = match store.list_themes() {
        Ok(metas) => metas,
        Err(e) => {
            app.error(format!("Couldn't list themes: {e}"));
            meldfelt_core::theme::builtin_themes()
        }
    };
    metas
        .into_iter()
        .filter_map(|meta| {
            let css = store.theme_css(&meta.slug).ok()?;
            Some(ThemeCard { meta, css })
        })
        .collect()
}

#[component]
pub fn Themes() -> Element {
    let mut app = use_app();
    let mut themes = use_signal(move || load_themes(&mut app));
    let mut confirming = use_signal(|| None::<String>);

    let upload = move |e: FormEvent| async move {
        for file in e.files() {
            let name = file.name();
            let added = match file.read_string().await {
                Ok(css) => app
                    .store()
                    .import_theme(&name, &css)
                    .map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            match added {
                Ok(meta) => {
                    themes.set(load_themes(&mut app));
                    app.info(format!(
                        "Added “{}”. Choose Use to switch to it.",
                        meta.name
                    ));
                }
                Err(message) => app.error(format!("Couldn't add {name}: {message}")),
            }
        }
    };
    let mut delete = move |slug: String| {
        match app.store().delete_theme(&slug) {
            // Gone already (another window): the same outcome.
            Ok(()) | Err(StoreError::Theme(ThemeError::NotFound(_))) => {
                // The core has switched settings back to Midnight felt.
                if *app.active_theme.peek() == slug {
                    app.theme_css.set(String::new());
                    app.active_theme.set(BUILTIN_THEME_SLUG.to_string());
                }
                themes.write().retain(|t| t.meta.slug != slug);
                app.info("Theme deleted.");
            }
            Err(e) => app.error(format!("Couldn't delete the theme: {e}")),
        }
        confirming.set(None);
    };

    // The save dialog is open: a second click would open another.
    let mut saving_starter = use_signal(|| false);
    let start_theme_file = move |_| async move {
        if *saving_starter.peek() {
            return;
        }
        saving_starter.set(true);
        let slug = app.active_theme.peek().clone();
        let name = themes
            .peek()
            .iter()
            .find(|t| t.meta.slug == slug)
            .map_or(slug, |t| t.meta.name.clone());
        let css = starter_theme(BASE_CSS, &app.theme_css.peek(), &name);
        let target = rfd::AsyncFileDialog::new()
            .set_title("Save a starter theme")
            .set_file_name("my-theme.css")
            .add_filter("CSS", &["css"])
            .save_file()
            .await;
        if let Some(target) = target {
            let file = target.file_name();
            match std::fs::write(target.path(), css) {
                Ok(()) => app.info(format!(
                    "Saved {file}. Edit it in any text editor, then add it with “Upload a theme…”."
                )),
                Err(e) => app.error(format!("Couldn't save {file}: {e}")),
            }
        }
        saving_starter.set(false);
    };

    let active = app.active_theme.read().clone();

    rsx! {
        main { class: "page",
            div { class: "page-header",
                h1 { "Themes" }
                div { class: "row",
                    button {
                        class: "ghost",
                        disabled: active == BUILTIN_THEME_SLUG,
                        onclick: move |_| { app.switch_theme(BUILTIN_THEME_SLUG); },
                        "Reset to Midnight felt"
                    }
                    // The label is the button; the file input inside it opens
                    // the system's file picker.
                    label { class: "button primary",
                        "Upload a theme…"
                        input {
                            class: "visually-hidden",
                            r#type: "file",
                            accept: ".css,text/css",
                            onchange: upload,
                        }
                    }
                }
            }
            div { class: "grid themes",
                for card in themes() {
                    ThemeTile {
                        key: "{card.meta.slug}",
                        active: card.meta.slug == active,
                        confirming: confirming().as_deref() == Some(card.meta.slug.as_str()),
                        on_use: move |slug: String| { app.switch_theme(&slug); },
                        on_delete: move |slug: String| {
                            if confirming().as_deref() == Some(slug.as_str()) {
                                delete(slug)
                            } else {
                                confirming.set(Some(slug))
                            }
                        },
                        on_keep: move |_| confirming.set(None),
                        card,
                    }
                }
            }
            details { class: "card",
                summary { "Make your own theme" }
                p { class: "muted",
                    "A theme is a CSS file that changes Midnight felt's design tokens. "
                    "Anything it leaves out keeps its Midnight felt value. Themes can't load anything "
                    "from the internet: use data: URLs for images and fonts."
                }
                div { class: "row",
                    button {
                        disabled: saving_starter(),
                        onclick: start_theme_file,
                        "Start a theme file…"
                    }
                    span { class: "faint",
                        "Saves every token with the values of the theme in use, ready to edit."
                    }
                }
                p { class: "muted", "Or start small: a few tokens are enough." }
                pre { class: "code",
                    "/* @name Harbor  @author You */\n:root {{\n  --bg: #1b1d2a;\n  --bg-elevated: #262a3b;\n  --accent: #e07a5f;\n  --accent-contrast: #1a0d08;\n}}"
                }
            }
        }
    }
}

#[component]
fn ThemeTile(
    card: ThemeCard,
    active: bool,
    confirming: bool,
    on_use: EventHandler<String>,
    on_delete: EventHandler<String>,
    on_keep: EventHandler<()>,
) -> Element {
    let ThemeCard { meta, css } = card;
    let slug = meta.slug.clone();
    rsx! {
        div { class: if active { "card theme-card active" } else { "card theme-card" },
            iframe {
                class: "theme-preview",
                title: "Preview of {meta.name}",
                tabindex: "-1",
                srcdoc: PREVIEW_DOC.as_str(),
                "data-css": "{css}",
            }
            div { class: "card-title",
                div {
                    h3 { "{meta.name}" }
                    if meta.builtin {
                        span { class: "tag", "Built in" }
                    }
                    if let Some(author) = &meta.author {
                        span { class: "muted", "by {author}" }
                    }
                }
                if active {
                    span { class: "tag success", "In use" }
                }
            }
            div { class: "row",
                if !active {
                    button {
                        class: "primary",
                        onclick: {
                            let slug = slug.clone();
                            move |_| on_use.call(slug.clone())
                        },
                        "Use"
                    }
                }
                if !meta.builtin {
                    if confirming {
                        span { class: "error", "Delete this theme?" }
                        button {
                            class: "danger",
                            onclick: {
                                let slug = slug.clone();
                                move |_| on_delete.call(slug.clone())
                            },
                            "Delete"
                        }
                        button { class: "ghost", onclick: move |_| on_keep.call(()), "Keep" }
                    } else {
                        button {
                            class: "ghost",
                            onclick: move |_| on_delete.call(slug.clone()),
                            "Delete…"
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{render_route, temp_store};

    /// The page without the (large) preview documents, for readable failures.
    fn without_previews(html: &str) -> String {
        let mut out = String::new();
        let mut rest = html;
        while let Some(start) = rest.find(r#"srcdoc=""#) {
            out.push_str(&rest[..start]);
            let after = &rest[start + 8..];
            rest = after.find('"').map_or("", |end| &after[end + 1..]);
        }
        out + rest
    }

    #[test]
    fn themes_preview_each_theme_and_mark_the_one_in_use() {
        let (_dir, store) = temp_store();
        store
            .import_theme(
                "harbor.css",
                "/* @name Harbor @author Kim */ :root { --accent: #e07a5f; }",
            )
            .unwrap();
        let full = render_route(&store, "/themes");
        assert_eq!(full.matches("srcdoc=").count(), 4);
        let html = without_previews(&full);
        for name in ["Midnight felt", "Ocean", "Daylight", "Harbor"] {
            assert!(html.contains(name), "{name}: {html}");
        }
        assert_eq!(html.matches(">Built in<").count(), 3, "{html}");
        assert_eq!(html.matches("Delete…").count(), 1, "{html}");
        assert!(html.contains("by Kim"), "{html}");
        assert!(
            html.contains("--accent: #e07a5f"),
            "the CSS rides in data-css: {html}"
        );
        assert_eq!(html.matches("In use").count(), 1, "{html}");
        assert!(html.contains(r#"type="file""#), "{html}");
        assert!(html.contains("Reset to Midnight felt"), "{html}");
        assert!(html.contains("Start a theme file…"), "{html}");
    }
}

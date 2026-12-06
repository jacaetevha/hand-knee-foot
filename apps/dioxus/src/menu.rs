//! The menu bar (spec 2026-12-05 §4): the layout per platform as plain data
//! (tested), built into a `muda` menu at launch, and `MenuBridge`, which
//! turns menu clicks into app actions.

use std::cell::RefCell;

use dioxus::desktop::muda::{self, AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use dioxus::desktop::use_muda_event_handler;
use dioxus::prelude::*;

use crate::exchange;
use crate::routes::Route;
use crate::state::use_app;

pub const APP_NAME: &str = "Hand, Knee & Foot";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Platform::Mac
        } else if cfg!(target_os = "windows") {
            Platform::Windows
        } else {
            Platform::Linux
        }
    }
}

/// The app's own menu actions; muda reports them by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Import,
    Export,
    Settings,
    /// Linux only: muda has no predefined Quit there.
    Quit,
}

impl Action {
    pub const ALL: [Action; 4] = [
        Action::Import,
        Action::Export,
        Action::Settings,
        Action::Quit,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Action::Import => "hkf-import",
            Action::Export => "hkf-export",
            Action::Settings => "hkf-settings",
            Action::Quit => "hkf-quit",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }
}

/// System items muda provides (they work without our code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standard {
    About,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    CloseWindow,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    Zoom,
    Fullscreen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Action {
        action: Action,
        label: &'static str,
        /// muda accelerator syntax, e.g. "CmdOrCtrl+E".
        shortcut: Option<&'static str>,
    },
    /// `label` overrides muda's default text.
    Standard(Standard, Option<&'static str>),
    Separator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    pub entries: Vec<Entry>,
}

fn action(action: Action, label: &'static str, shortcut: &'static str) -> Entry {
    Entry::Action {
        action,
        label,
        shortcut: Some(shortcut),
    }
}

fn standard_entry(item: Standard) -> Entry {
    Entry::Standard(item, None)
}

pub fn layout(platform: Platform) -> Vec<Section> {
    use Standard::*;
    let import = action(Action::Import, "Import Game…", "CmdOrCtrl+O");
    let export = action(Action::Export, "Export Game…", "CmdOrCtrl+E");
    let settings = action(Action::Settings, "Settings…", "CmdOrCtrl+Comma");
    // Explicit, so an unbundled `cargo run` doesn't say "About hand-knee-foot".
    let about = Entry::Standard(About, Some("About Hand, Knee & Foot"));
    let help = Section {
        title: "Help",
        entries: vec![about.clone()],
    };
    match platform {
        Platform::Mac => vec![
            Section {
                title: APP_NAME,
                entries: vec![
                    about,
                    Entry::Separator,
                    settings,
                    Entry::Separator,
                    standard_entry(Hide),
                    standard_entry(HideOthers),
                    standard_entry(ShowAll),
                    Entry::Separator,
                    Entry::Standard(Quit, Some("Quit Hand, Knee & Foot")),
                ],
            },
            Section {
                title: "File",
                entries: vec![
                    import,
                    export,
                    Entry::Separator,
                    standard_entry(CloseWindow),
                ],
            },
            Section {
                title: "Edit",
                entries: vec![
                    standard_entry(Undo),
                    standard_entry(Redo),
                    Entry::Separator,
                    standard_entry(Cut),
                    standard_entry(Copy),
                    standard_entry(Paste),
                    standard_entry(SelectAll),
                ],
            },
            Section {
                title: "Window",
                entries: vec![
                    standard_entry(Minimize),
                    standard_entry(Zoom),
                    standard_entry(Fullscreen),
                ],
            },
        ],
        Platform::Windows => vec![
            Section {
                title: "File",
                entries: vec![
                    import,
                    export,
                    Entry::Separator,
                    settings,
                    Entry::Separator,
                    Entry::Standard(Quit, Some("Exit")),
                ],
            },
            help,
        ],
        Platform::Linux => vec![
            Section {
                title: "File",
                entries: vec![
                    import,
                    export,
                    Entry::Separator,
                    settings,
                    Entry::Separator,
                    action(Action::Quit, "Quit", "CmdOrCtrl+Q"),
                ],
            },
            help,
        ],
    }
}

thread_local! {
    /// The Export item, to grey it out away from game screens. Menus live on
    /// the main thread, where the UI runs too.
    static EXPORT_ITEM: RefCell<Option<MenuItem>> = const { RefCell::new(None) };
}

#[cfg(target_os = "macos")]
thread_local! {
    /// The Window menu, registered with NSApp once the menu bar is installed
    /// (muda ignores it before then).
    static WINDOW_MENU: RefCell<Option<Submenu>> = const { RefCell::new(None) };
}

/// macOS: let the system list open windows in the Window menu. Call after
/// launch (dioxus installs the menu bar when it creates the window).
#[cfg(target_os = "macos")]
fn register_window_menu() {
    WINDOW_MENU.with(|menu| {
        if let Some(menu) = menu.borrow().as_ref() {
            menu.set_as_windows_menu_for_nsapp();
        }
    });
}

pub fn set_export_enabled(enabled: bool) {
    EXPORT_ITEM.with(|item| {
        if let Some(item) = item.borrow().as_ref() {
            item.set_enabled(enabled);
        }
    });
}

/// The muda menu for this platform. Call on the main thread, before launch.
pub fn build() -> Menu {
    let menu = Menu::new();
    for section in layout(Platform::current()) {
        let submenu = Submenu::new(section.title, true);
        for entry in &section.entries {
            let result = match entry {
                Entry::Action {
                    action,
                    label,
                    shortcut,
                } => {
                    let accelerator = shortcut.and_then(|s| s.parse().ok());
                    let enabled = *action != Action::Export;
                    let item = MenuItem::with_id(action.id(), label, enabled, accelerator);
                    if *action == Action::Export {
                        EXPORT_ITEM.with(|slot| *slot.borrow_mut() = Some(item.clone()));
                    }
                    submenu.append(&item)
                }
                Entry::Standard(item, label) => submenu.append(&standard(*item, *label)),
                Entry::Separator => submenu.append(&PredefinedMenuItem::separator()),
            };
            result.expect("menu item");
        }
        #[cfg(target_os = "macos")]
        if section.title == "Window" {
            WINDOW_MENU.with(|slot| *slot.borrow_mut() = Some(submenu.clone()));
        }
        menu.append(&submenu).expect("menu");
    }
    menu
}

fn standard(item: Standard, label: Option<&str>) -> PredefinedMenuItem {
    match item {
        Standard::About => PredefinedMenuItem::about(label, Some(about())),
        Standard::Hide => PredefinedMenuItem::hide(label),
        Standard::HideOthers => PredefinedMenuItem::hide_others(label),
        Standard::ShowAll => PredefinedMenuItem::show_all(label),
        Standard::Quit => PredefinedMenuItem::quit(label),
        Standard::CloseWindow => PredefinedMenuItem::close_window(label),
        Standard::Undo => PredefinedMenuItem::undo(label),
        Standard::Redo => PredefinedMenuItem::redo(label),
        Standard::Cut => PredefinedMenuItem::cut(label),
        Standard::Copy => PredefinedMenuItem::copy(label),
        Standard::Paste => PredefinedMenuItem::paste(label),
        Standard::SelectAll => PredefinedMenuItem::select_all(label),
        Standard::Minimize => PredefinedMenuItem::minimize(label),
        Standard::Zoom => PredefinedMenuItem::maximize(label),
        Standard::Fullscreen => PredefinedMenuItem::fullscreen(label),
    }
}

fn about() -> AboutMetadata {
    AboutMetadata {
        name: Some(APP_NAME.into()),
        version: Some(env!("CARGO_PKG_VERSION").into()),
        comments: Some("A scorer for Hand & Foot and Hand, Knee & Foot.".into()),
        ..Default::default()
    }
}

/// Menu clicks → app actions, and Export enabled only on game screens.
/// Rendered only in a real window.
#[component]
pub fn MenuBridge() -> Element {
    let app = use_app();
    let nav = use_navigator();
    set_export_enabled(use_route::<Route>().game_id().is_some());
    #[cfg(target_os = "macos")]
    use_hook(register_window_menu);
    use_muda_event_handler(move |event: &muda::MenuEvent| {
        let action = Action::from_id(event.id().0.as_str());
        // A dialog is open (the import prompt, or a conflict holding an
        // unsaved change): navigating behind it could drop the change or
        // stack a second prompt. Quit still works.
        if app.modal_open() && action != Some(Action::Quit) {
            return;
        }
        match action {
            Some(Action::Import) => {
                // Before the file dialog, not after picking a file.
                if dioxus::router::router().current::<Route>().is_editing() {
                    let mut app = app;
                    app.error(exchange::finish_editing_first("a game"));
                } else {
                    spawn(exchange::pick_and_import(app, nav));
                }
            }
            Some(Action::Export) => {
                if let Some(id) = dioxus::router::router().current::<Route>().game_id() {
                    spawn(exchange::export(app, id));
                }
            }
            // Like the hidden nav: leaving an editing screen would drop its edits.
            Some(Action::Settings) => {
                if !dioxus::router::router().current::<Route>().is_editing() {
                    nav.push(Route::Settings {});
                }
            }
            Some(Action::Quit) => dioxus::desktop::window().close(),
            None => {}
        }
    });
    rsx! {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcuts(platform: Platform) -> Vec<(Action, &'static str)> {
        layout(platform)
            .into_iter()
            .flat_map(|s| s.entries)
            .filter_map(|e| match e {
                Entry::Action {
                    action,
                    shortcut: Some(s),
                    ..
                } => Some((action, s)),
                _ => None,
            })
            .collect()
    }

    fn titles(platform: Platform) -> Vec<&'static str> {
        layout(platform).into_iter().map(|s| s.title).collect()
    }

    #[test]
    fn mac_has_the_app_file_edit_and_window_menus() {
        assert_eq!(titles(Platform::Mac), [APP_NAME, "File", "Edit", "Window"]);
        assert_eq!(
            shortcuts(Platform::Mac),
            [
                (Action::Settings, "CmdOrCtrl+Comma"),
                (Action::Import, "CmdOrCtrl+O"),
                (Action::Export, "CmdOrCtrl+E"),
            ]
        );
        let app_menu = &layout(Platform::Mac)[0].entries;
        assert!(app_menu.contains(&Entry::Standard(
            Standard::About,
            Some("About Hand, Knee & Foot")
        )));
        assert!(app_menu.contains(&Entry::Standard(
            Standard::Quit,
            Some("Quit Hand, Knee & Foot")
        )));
        let edit = &layout(Platform::Mac)[2];
        assert!(
            edit.entries
                .contains(&Entry::Standard(Standard::Paste, None))
        );
    }

    #[test]
    fn windows_and_linux_have_file_and_help_and_no_edit_menu() {
        for platform in [Platform::Windows, Platform::Linux] {
            assert_eq!(titles(platform), ["File", "Help"], "{platform:?}");
        }
        assert!(
            layout(Platform::Windows)[0]
                .entries
                .contains(&Entry::Standard(Standard::Quit, Some("Exit")))
        );
        assert!(shortcuts(Platform::Linux).contains(&(Action::Quit, "CmdOrCtrl+Q")));
    }

    #[test]
    fn every_shortcut_parses_and_every_action_round_trips() {
        for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
            for (_, shortcut) in shortcuts(platform) {
                assert!(
                    shortcut.parse::<muda::accelerator::Accelerator>().is_ok(),
                    "{shortcut}"
                );
            }
        }
        for action in Action::ALL {
            assert_eq!(Action::from_id(action.id()), Some(action));
        }
    }
}

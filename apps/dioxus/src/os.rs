//! The one thing the app asks of the operating system directly.

use std::path::Path;

/// Show `path` in the system's file browser.
pub fn open_folder(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let program = "xdg-open";
    let mut child = std::process::Command::new(program).arg(path).spawn()?;
    // Reap it when it exits, so it doesn't linger as a zombie process.
    std::thread::spawn(move || child.wait());
    Ok(())
}

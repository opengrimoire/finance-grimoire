//! Thin Tauri layer over the Finance Grimoire crates.

/// Starts the app and blocks until its window closes.
///
/// # Errors
///
/// Returns the Tauri error when the app cannot start.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default().run(tauri::generate_context!())
}

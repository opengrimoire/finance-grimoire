//! Thin Tauri layer over the Finance Grimoire crates.

mod commands;
mod filing_pages;

use fg_data::library::Library;
use tauri::Manager;

/// Starts the app and blocks until its window closes.
///
/// # Errors
///
/// Returns the Tauri error when the app cannot start.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            app.manage(Library::new(commands::library_folder(app.handle())?));
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol(
            filing_pages::PROTOCOL,
            |context, request, responder| {
                let library = context.app_handle().state::<Library>().inner().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    responder.respond(filing_pages::respond(&library, request.uri().path()));
                });
            },
        )
        .invoke_handler(tauri::generate_handler![
            commands::companies,
            commands::filings,
            commands::reported_statements,
        ])
        .run(tauri::generate_context!())
}

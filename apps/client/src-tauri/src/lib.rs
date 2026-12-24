//! Thin Tauri layer over the Finance Grimoire crates.

mod commands;
mod filing_pages;
mod window;

use fg_data::library::Library;
use fg_data::user::{Settings, UserData, UserDataError};
use tauri::{AppHandle, Manager};

/// Name of the database with the choices of the user, in the data folder of the app.
const USER_DATABASE: &str = "user.sqlite";

/// Starts the app and blocks until its window closes.
///
/// # Errors
///
/// Returns the Tauri error when the app cannot start.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            app.manage(Library::new(commands::library_folder(app.handle())?));
            let (data, settings) = tauri::async_runtime::block_on(open_user_data(app.handle()))?;
            app.manage(data);
            window::create(app.handle(), settings.theme, settings.window)?;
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
            commands::check_page,
            commands::preferences,
            commands::save_setting,
            commands::show_window,
            commands::open_address,
        ])
        .run(tauri::generate_context!())
}

/// Opens and reads the choices of the user. The app also works without the file, and the interface says
/// that nothing is kept.
async fn open_user_data(app: &AppHandle) -> Result<(UserData, Settings), UserDataError> {
    match read_user_data(app).await {
        Ok(found) => Ok(found),
        Err(error) => {
            eprintln!("{error}");
            Ok((UserData::temporary().await?, Settings::default()))
        }
    }
}

async fn read_user_data(app: &AppHandle) -> Result<(UserData, Settings), UserDataError> {
    let folder = app.path().app_data_dir().map_err(std::io::Error::other)?;
    let data = UserData::open(&folder.join(USER_DATABASE)).await?;
    let settings = data.settings().await?;
    Ok((data, settings))
}

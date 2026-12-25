//! Thin Tauri layer over the Finance Grimoire crates.

mod commands;
mod export;
mod figures;
mod filing_pages;
mod folders;
mod numbers;
mod window;

use std::path::Path;
use std::sync::Arc;

use commands::About;
use export::LastExport;
use fg_data::index::Index;
use fg_data::library::Library;
use fg_data::user::{Settings, UserData, UserDataError};
use fg_updates::downloads::{DownloadSettings, Downloads};
use fg_updates::updates::Updates;
use fg_updates::web::WebSettings;
use filing_pages::Pages;
use folders::Folders;
use tauri::Manager;

/// Folder with the downloaded companies.
const COMPANIES: &str = "companies";
/// Database with the numbers that the app calculates from the companies.
const INDEX: &str = "index.sqlite";
/// Database with the choices of the user.
const USER_DATABASE: &str = "user.sqlite";

/// Starts the app and blocks until its window closes.
///
/// # Errors
///
/// Returns the Tauri error when the app cannot start.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let source = folders::source()?;
            app.manage(About::new(
                app.package_info().version.to_string(),
                source.as_ref(),
            ));
            let folders = Folders::find(app.handle(), source.as_ref())?;
            let library = Library::new(folders.data.join(COMPANIES));
            let index = tauri::async_runtime::block_on(Index::open(
                folders.data.join(INDEX),
                library.clone(),
            ))?;
            let index = Arc::new(index);
            let updates = tauri::async_runtime::block_on(Updates::open(
                folders.data,
                source,
                WebSettings::default(),
            ))?;
            let downloads = Downloads::new(
                Arc::new(updates),
                library.clone(),
                DownloadSettings::default(),
            );
            app.manage(library);
            app.manage(Pages::default());
            app.manage(LastExport::default());
            app.manage(downloads.clone());
            app.manage(Arc::clone(&index));
            tauri::async_runtime::spawn(numbers::follow(index, downloads.clone()));
            tauri::async_runtime::spawn(async move { downloads.run().await });
            let (data, settings) = tauri::async_runtime::block_on(open_user_data(&folders.user))?;
            app.manage(data);
            window::create(app.handle(), settings.theme, settings.window)?;
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol(
            filing_pages::PROTOCOL,
            |context, request, responder| {
                let app = context.app_handle();
                let library = app.state::<Library>().inner().clone();
                let pages = app.state::<Pages>().inner().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let uri = request.uri();
                    responder.respond(filing_pages::respond(
                        &pages,
                        &library,
                        uri.path(),
                        uri.query(),
                    ));
                });
            },
        )
        .invoke_handler(tauri::generate_handler![
            commands::follow_companies,
            commands::start_download,
            commands::cancel_download,
            commands::remove_company,
            commands::refresh_list,
            commands::recent_companies,
            commands::company_opened,
            commands::summary,
            commands::statement,
            commands::ratios,
            commands::valuation,
            commands::figure,
            commands::figure_now,
            commands::forecast,
            commands::forecast_figure,
            commands::revenue_on,
            commands::worth,
            commands::type_prices,
            commands::remove_typed_prices,
            commands::filings,
            commands::reported_statement,
            commands::page_part,
            commands::page_sections,
            commands::about,
            commands::preferences,
            commands::save_setting,
            commands::show_window,
            commands::open_address,
            figures::figures,
            figures::figures_now,
            figures::outlook_figures,
            export::save_export,
            export::open_export_folder,
        ])
        .run(tauri::generate_context!())
}

/// Opens and reads the choices of the user. The app also works without the file, and the interface says
/// that nothing is kept.
async fn open_user_data(folder: &Path) -> Result<(UserData, Settings), UserDataError> {
    match read_user_data(folder).await {
        Ok(found) => Ok(found),
        Err(error) => {
            eprintln!("{error}");
            Ok((UserData::temporary().await?, Settings::default()))
        }
    }
}

async fn read_user_data(folder: &Path) -> Result<(UserData, Settings), UserDataError> {
    let data = UserData::open(&folder.join(USER_DATABASE)).await?;
    let settings = data.settings().await?;
    Ok((data, settings))
}

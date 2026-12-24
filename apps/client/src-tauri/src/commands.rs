//! Commands that the interface can call. Each one only reads its input and calls a crate.

use fg_core::fact::Statement;
use fg_core::reported::{ReportedStatement, reported_statement};
use fg_data::company::{Company, CompanyError, Filing};
use fg_data::library::Library;
use fg_data::rows::RowError;
use fg_data::user::{Language, Setting, Theme, UserData, UserDataError};
use fg_updates::downloads::{CompanyStatus, Downloads};
use fg_updates::updates::ListState;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, State, Url};
use thiserror::Error;

use crate::numbers::repair;
use crate::window;

/// Hosts of the pages that a link can open.
const LINKED_HOSTS: [&str; 1] = ["www.sec.gov"];

/// Why a command failed. The interface has a text for each kind.
#[derive(Debug, Error, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum CommandError {
    /// There is no such company on the device.
    #[error("the company {0} is not on this device")]
    UnknownCompany(String),
    /// A data file is missing or damaged.
    #[error("the data cannot be read: {0}")]
    Unreadable(String),
    /// The choices of the user cannot be read or written.
    #[error("the choices cannot be read or stored: {0}")]
    UserData(String),
    /// The window did not follow a request.
    #[error("the window cannot be changed: {0}")]
    Window(String),
    /// The app does not link to this address.
    #[error("the address {0} is not one that the app opens")]
    AddressNotAllowed(String),
    /// The system did not open its browser.
    #[error("the browser cannot be opened: {0}")]
    NoBrowser(String),
}

impl From<UserDataError> for CommandError {
    fn from(error: UserDataError) -> Self {
        Self::UserData(error.to_string())
    }
}

impl From<CompanyError> for CommandError {
    fn from(error: CompanyError) -> Self {
        match error {
            CompanyError::Missing(company) => Self::UnknownCompany(company),
            other => Self::Unreadable(other.to_string()),
        }
    }
}

impl From<RowError> for CommandError {
    fn from(error: RowError) -> Self {
        Self::Unreadable(error.to_string())
    }
}

/// What the interface needs to know before it draws its first screen.
#[derive(Debug, Serialize)]
pub struct Preferences {
    theme: Theme,
    language: Option<Language>,
    panel_share: Option<u8>,
    /// The choices are still there the next time.
    kept: bool,
}

/// Returns the choices of the user.
#[tauri::command]
pub async fn preferences(data: State<'_, UserData>) -> Result<Preferences, CommandError> {
    let settings = data.settings().await?;
    Ok(Preferences {
        theme: settings.theme,
        language: settings.language,
        panel_share: settings.panel_share,
        kept: data.is_kept(),
    })
}

/// Stores one choice of the user. A new theme also changes the title bar.
#[tauri::command]
pub async fn save_setting(
    app: AppHandle,
    data: State<'_, UserData>,
    setting: Setting,
) -> Result<(), CommandError> {
    if let Setting::Theme(theme) = setting {
        window::set_theme(&app, theme).map_err(|error| CommandError::Window(error.to_string()))?;
    }
    Ok(data.save(setting).await?)
}

/// Shows the window, after the interface applied the theme and the language.
#[tauri::command]
pub async fn show_window(app: AppHandle) -> Result<(), CommandError> {
    window::show(&app).map_err(|error| CommandError::Window(error.to_string()))
}

/// Opens a page of the regulator in the browser of the system.
#[tauri::command(async)]
pub fn open_address(address: &str) -> Result<(), CommandError> {
    let allowed = allowed_address(address)
        .ok_or_else(|| CommandError::AddressNotAllowed(address.to_owned()))?;
    tauri_plugin_opener::open_url(allowed.as_str(), None::<&str>)
        .map_err(|error| CommandError::NoBrowser(error.to_string()))
}

/// Accepts only secure addresses of the hosts that the app links to.
fn allowed_address(address: &str) -> Option<Url> {
    let url = Url::parse(address).ok()?;
    let is_known = url
        .host_str()
        .is_some_and(|host| LINKED_HOSTS.contains(&host));
    let is_plain = url.username().is_empty() && url.password().is_none() && url.port().is_none();
    (url.scheme() == "https" && is_known && is_plain).then_some(url)
}

/// Tells the interface about the companies of the list and of the device, now and after each change.
#[tauri::command]
pub async fn follow_companies(
    downloads: State<'_, Downloads>,
    channel: Channel<Vec<CompanyStatus>>,
) -> Result<(), CommandError> {
    let mut companies = downloads.watch();
    tauri::async_runtime::spawn(async move {
        loop {
            let now = companies.borrow_and_update().clone();
            // The interface is gone when it cannot get a message.
            if channel.send(now).is_err() || companies.changed().await.is_err() {
                return;
            }
        }
    });
    Ok(())
}

/// Puts a company in the queue of the downloads. A failure shows in the state of the company.
#[tauri::command]
pub async fn start_download(
    downloads: State<'_, Downloads>,
    company: String,
) -> Result<(), CommandError> {
    downloads.start(&company).await;
    Ok(())
}

/// Ends the download of a company, and keeps the data that was complete before.
#[tauri::command]
pub async fn cancel_download(
    downloads: State<'_, Downloads>,
    company: String,
) -> Result<(), CommandError> {
    downloads.cancel(&company).await;
    Ok(())
}

/// Asks the source for a new list. A failure is a part of the answer, because the app goes on.
#[tauri::command]
pub async fn refresh_list(downloads: State<'_, Downloads>) -> Result<ListState, CommandError> {
    Ok(downloads.refresh().await)
}

/// Lists the filings of a company, with the newest first.
#[tauri::command(async)]
pub fn filings(library: State<'_, Library>, company: String) -> Result<Vec<Filing>, CommandError> {
    read_filings(&library, &company)
}

/// Returns a statement of each filing as the company wrote it, with the newest first.
#[tauri::command(async)]
pub fn reported_statements(
    library: State<'_, Library>,
    company: String,
    statement: Statement,
) -> Result<Vec<ReportedStatement>, CommandError> {
    read_statements(&library, &company, statement)
}

/// Tells whether the page of a filing can be read. The frame that shows it cannot tell.
///
/// A damaged file is removed, so that the row of the company offers its download again.
#[tauri::command]
pub async fn check_page(
    library: State<'_, Library>,
    downloads: State<'_, Downloads>,
    company: String,
    accession: String,
    document: String,
) -> Result<(), CommandError> {
    let (library, id) = (library.inner().clone(), company.clone());
    let job = move || find_page(&library, &id, &accession, &document);
    let found = tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|error| CommandError::Unreadable(error.to_string()))?;
    if let Err(CommandError::Unreadable(_)) = &found {
        repair(&downloads, &company).await;
    }
    found
}

fn find_page(
    library: &Library,
    company: &str,
    accession: &str,
    document: &str,
) -> Result<(), CommandError> {
    library
        .read(company, |company| company.read_page(accession, document))?
        .map(|_| ())
        .map_err(|error| CommandError::Unreadable(error.to_string()))
}

fn read_filings(library: &Library, company: &str) -> Result<Vec<Filing>, CommandError> {
    Ok(library.read(company, |company| {
        company.filings().into_iter().cloned().collect()
    })?)
}

fn read_statements(
    library: &Library,
    company: &str,
    statement: Statement,
) -> Result<Vec<ReportedStatement>, CommandError> {
    let read = |company: &Company| -> Result<_, RowError> {
        let (facts, lines) = (company.facts()?, company.lines()?);
        Ok(company
            .filings()
            .into_iter()
            .filter_map(|filing| reported_statement(&facts, &lines, &filing.accession, statement))
            .collect())
    };
    Ok(library.read(company, read)??)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use fg_core::fact::PlaceKind;
    use fg_core::figure::Figure;
    use fg_updates::downloads::Step;
    use fg_updates::updates::{ListSummary, Problem};

    use super::*;

    /// Set it to write the answers again after a wanted change.
    const UPDATE_VARIABLE: &str = "UPDATE_FIXTURES";

    fn fixtures() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures")
    }

    fn library() -> Library {
        Library::new(fixtures().join("companies"))
    }

    fn good_list() -> ListState {
        ListState {
            list: Some(ListSummary {
                version: 1,
                expires: "2027-03-24T00:00:00Z".parse().expect("a moment"),
                expired: false,
                revoked: false,
            }),
            problem: None,
        }
    }

    /// `notice.test.ts` has the same names, because the interface needs a text for each one.
    #[test]
    fn the_problems_have_the_names_that_the_interface_knows() {
        let problems = [
            (Problem::NoSource, "no_source"),
            (Problem::OtherApp, "other_app"),
            (Problem::Connection, "connection"),
            (Problem::Server, "server"),
            (Problem::Expired, "expired"),
            (Problem::Older, "older"),
            (Problem::Signature, "signature"),
            (Problem::NewerApp, "newer_app"),
            (Problem::Content, "content"),
            (Problem::Disk, "disk"),
            (Problem::Space, "space"),
            (Problem::Revoked, "revoked"),
        ];
        for (problem, name) in problems {
            let written = serde_json::to_value(problem).expect("JSON");
            assert_eq!(written, name);
        }
    }

    /// The answer has a company in each step. `types.test.ts` reads it with the types of the interface.
    fn companies_in_every_step(library: &Library) -> Vec<CompanyStatus> {
        let ready = library.companies().expect("companies").into_iter();
        let status = |id: &str, ready, done, step| CompanyStatus {
            id: id.to_owned(),
            ready,
            size: if ready { 0 } else { 5_300_000 },
            done,
            step,
        };
        let problem = Problem::Connection;
        ready
            .map(|id| status(&id, true, 0, Step::Idle))
            .chain([
                status("dis", false, 2_100_000, Step::Downloading),
                status("ko", false, 0, Step::Waiting),
                status("msft", false, 800_000, Step::Failed { problem }),
                status("nvda", false, 0, Step::Idle),
            ])
            .collect()
    }

    /// The interface is tested with these answers, so they must be what the commands return.
    #[test]
    fn the_recorded_answers_are_current() {
        let library = library();
        let mut answers = vec![
            (
                "companies".to_owned(),
                serde_json::to_string(&companies_in_every_step(&library)),
            ),
            (
                "aapl/filings".to_owned(),
                serde_json::to_string(&read_filings(&library, "aapl").expect("filings")),
            ),
            ("list".to_owned(), serde_json::to_string(&good_list())),
        ];
        for statement in Statement::ALL {
            let shown = read_statements(&library, "aapl", statement).expect("a statement");
            answers.push((
                format!("aapl/{}", statement.name()),
                serde_json::to_string(&shown),
            ));
        }
        for (name, answer) in answers {
            let path = fixtures().join("answers").join(format!("{name}.json"));
            let answer = answer.expect("JSON") + "\n";
            if std::env::var_os(UPDATE_VARIABLE).is_some() {
                fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
                fs::write(&path, &answer).expect("the answer is written");
            }
            let recorded = fs::read_to_string(&path).expect("a recorded answer");
            assert!(
                recorded == answer,
                "{name} changed. Set {UPDATE_VARIABLE}=1 to record it again."
            );
        }
    }

    #[test]
    fn a_number_that_can_be_marked_exists_in_its_page() {
        let library = library();
        let mut marked = 0;
        for statement in Statement::ALL {
            let shown = read_statements(&library, "aapl", statement).expect("a statement");
            for figure in shown
                .into_iter()
                .flat_map(|one| one.rows)
                .flat_map(|row| row.figures)
            {
                let Figure::Reported { source, .. } = figure else {
                    continue;
                };
                let place = source.place;
                let page = library
                    .read("aapl", |company| {
                        company.read_page(&place.accession, &place.document)
                    })
                    .expect("a company")
                    .expect("a page");
                let Some(anchor) = place.anchor else {
                    assert_eq!(place.kind, PlaceKind::Statement);
                    continue;
                };
                let mark = format!("id=\"{anchor}\"");
                assert!(String::from_utf8_lossy(&page).contains(&mark), "{anchor}");
                marked += 1;
            }
        }
        assert!(marked > 400, "{marked}");
    }

    #[test]
    fn a_page_that_cannot_be_read_is_an_error() {
        let library = library();
        let filing = &read_filings(&library, "aapl").expect("filings")[0];
        let main = &filing.documents[0].name;
        assert!(find_page(&library, "aapl", &filing.accession, main).is_ok());
        for document in ["none.htm", "../facts.parquet"] {
            let error = find_page(&library, "aapl", &filing.accession, document);
            assert!(matches!(error, Err(CommandError::Unreadable(_))));
        }
    }

    /// Apple shows this line without a number. Every other empty place would be a lost number.
    #[test]
    fn only_a_line_without_numbers_is_empty() {
        let library = library();
        for statement in Statement::ALL {
            for shown in read_statements(&library, "aapl", statement).expect("a statement") {
                assert!(!shown.periods.is_empty() && shown.periods.len() <= 3);
                for row in shown.rows {
                    let empty = row
                        .figures
                        .iter()
                        .any(|figure| matches!(figure, Figure::Missing { .. }));
                    assert!(
                        !empty || row.label == "Commitments and contingencies",
                        "{} {}",
                        shown.filing.accession,
                        row.label
                    );
                }
            }
        }
    }

    #[test]
    fn only_pages_of_the_regulator_open_in_the_browser() {
        let page = "https://www.sec.gov/Archives/edgar/data/320193/000032019326000026/a.htm";
        assert_eq!(allowed_address(page).expect("allowed").as_str(), page);
        for address in [
            "http://www.sec.gov/",
            "https://www.sec.gov.example.com/",
            "https://example.com/www.sec.gov",
            "https://user@www.sec.gov/",
            "https://www.sec.gov:8443/",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "--help",
            "",
        ] {
            assert!(allowed_address(address).is_none(), "{address}");
        }
    }

    #[test]
    fn an_unknown_company_has_a_clear_error() {
        for company in ["none", "../aapl"] {
            let error = read_filings(&library(), company).expect_err("no such company");
            assert!(!error.to_string().is_empty());
        }
        let error = read_filings(&library(), "../aapl").expect_err("no such company");
        assert_eq!(
            serde_json::to_string(&error).expect("JSON"),
            r#"{"kind":"unknown_company","detail":"../aapl"}"#
        );
    }
}

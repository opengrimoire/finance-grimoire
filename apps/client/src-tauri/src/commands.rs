//! Commands that the interface can call. Each one only reads its input and calls a crate.

use std::collections::BTreeMap;
use std::sync::Arc;

use fg_core::fact::Statement;
use fg_core::figure::Figure;
use fg_core::forecast::Quarter;
use fg_core::market::{Market, Worth};
use fg_core::ratios::Ratio;
use fg_core::reported::ReportedStatement;
use fg_core::standard::{Periods, Span};
use fg_data::company::{CompanyError, Filing};
use fg_data::index::{Index, IndexError, Outlook, StandardStatement, Summary, Valuation};
use fg_data::library::Library;
use fg_data::pages::PageError;
use fg_data::sections::Section;
use fg_data::user::{Language, Setting, Theme, UserData, UserDataError};
use fg_updates::downloads::{CompanyStatus, Downloads};
use fg_updates::source::Source;
use fg_updates::updates::{ListState, Problem};
use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use rust_decimal::Decimal;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, State, Url};
use thiserror::Error;

use crate::filing_pages::{FindError, Pages};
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
    /// The filing is of a source whose documents are not pages.
    #[error("there is no page: {0}")]
    NoPage(String),
    /// A data file is missing or damaged.
    #[error("the data cannot be read: {0}")]
    Unreadable(String),
    /// A file of the company was damaged. It is gone now, so the company can be downloaded again.
    #[error("a file of {0} was damaged")]
    Damaged(String),
    /// The files of a company are still on the device.
    #[error("the company cannot be removed: {0:?}")]
    NotRemoved(Problem),
    /// The choices of the user cannot be read or written.
    #[error("the choices cannot be read or stored: {0}")]
    UserData(String),
    /// A typed price is not accepted.
    #[error("the price is not accepted: {0}")]
    WrongPrice(String),
    /// The window did not follow a request.
    #[error("the window cannot be changed: {0}")]
    Window(String),
    /// The app does not link to this address.
    #[error("the address {0} is not one that the app opens")]
    AddressNotAllowed(String),
    /// The system did not open its browser.
    #[error("the browser cannot be opened: {0}")]
    NoBrowser(String),
    /// A file with numbers was not written.
    #[error("the file cannot be saved: {0}")]
    NotSaved(String),
    /// The system did not show the folder of a file.
    #[error("the folder cannot be opened: {0}")]
    NoFolder(String),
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

impl From<FindError> for CommandError {
    fn from(error: FindError) -> Self {
        match error {
            FindError::Company(error) => error.into(),
            FindError::Page(error @ PageError::NoPages) => Self::NoPage(error.to_string()),
            FindError::Page(error) => Self::Unreadable(error.to_string()),
        }
    }
}

impl From<IndexError> for CommandError {
    fn from(error: IndexError) -> Self {
        match error {
            IndexError::Company(error) => error.into(),
            IndexError::Damaged(company) => Self::Damaged(company),
            other => Self::Unreadable(other.to_string()),
        }
    }
}

/// What the interface needs to know before it draws its first screen.
#[derive(Debug, Serialize)]
pub struct Preferences {
    theme: Theme,
    language: Option<Language>,
    panel_share: Option<u8>,
    chart_band: Option<bool>,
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
        chart_band: settings.chart_band,
        kept: data.is_kept(),
    })
}

/// What the settings say about the app.
#[derive(Clone, Debug, Serialize)]
pub struct About {
    version: String,
    /// Nothing for a build without a trusted root, which cannot download anything.
    source: Option<DataSource>,
}

/// Where the data comes from.
#[derive(Clone, Debug, Serialize)]
struct DataSource {
    address: String,
    hosts: Vec<String>,
}

impl About {
    /// Describes a version of the app and its data source.
    #[must_use]
    pub fn new(version: String, source: Option<&Source>) -> Self {
        Self {
            version,
            source: source.map(|source| DataSource {
                address: source.page().to_string(),
                hosts: source.hosts().into_iter().map(str::to_owned).collect(),
            }),
        }
    }
}

/// Returns the version of the app and the address of its data.
#[tauri::command]
pub fn about(about: State<'_, About>) -> About {
    about.inner().clone()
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

/// Removes the files of a company from the device. It can be downloaded again.
#[tauri::command]
pub async fn remove_company(
    downloads: State<'_, Downloads>,
    company: String,
) -> Result<(), CommandError> {
    downloads
        .remove(&company)
        .await
        .map_err(CommandError::NotRemoved)
}

/// Asks the source for a new list. A failure is a part of the answer, because the app goes on.
#[tauri::command]
pub async fn refresh_list(downloads: State<'_, Downloads>) -> Result<ListState, CommandError> {
    Ok(downloads.refresh().await)
}

/// Names the companies that the user opened, with the last one first.
#[tauri::command]
pub async fn recent_companies(data: State<'_, UserData>) -> Result<Vec<String>, CommandError> {
    Ok(data.recent_companies().await?)
}

/// Remembers that the user opened a company now.
#[tauri::command]
pub async fn company_opened(
    data: State<'_, UserData>,
    company: String,
) -> Result<(), CommandError> {
    Ok(data.company_opened(&company).await?)
}

/// Returns the last quarter of a company in short, or nothing if it has no periods.
#[tauri::command]
pub async fn summary(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    company: String,
) -> Result<Option<Summary>, CommandError> {
    let answer = index.summary(&downloads.rules(), &company).await;
    answered(&downloads, answer).await
}

/// Returns a statement with the same lines for every company, in one kind of period.
#[tauri::command]
pub async fn statement(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    company: String,
    statement: Statement,
    periods: Periods,
) -> Result<StandardStatement, CommandError> {
    let answer = index
        .statement(&downloads.rules(), &company, statement, periods, None)
        .await;
    answered(&downloads, answer).await
}

/// Returns the ratios of the statements, in one kind of period.
#[tauri::command]
pub async fn ratios(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    company: String,
    periods: Periods,
) -> Result<StandardStatement, CommandError> {
    let answer = index.ratios(&downloads.rules(), &company, periods).await;
    answered(&downloads, answer).await
}

/// Returns the ratios with the price of the shares: each period with the price of its time, and the newest 12
/// months with the price of now, which can be a typed one.
#[tauri::command]
pub async fn valuation(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    data: State<'_, UserData>,
    company: String,
    periods: Periods,
) -> Result<Valuation, CommandError> {
    let typed = data.typed_quote(&company).await?;
    let answer = index
        .valuation(&downloads.rules(), &company, periods, typed)
        .await;
    answered(&downloads, answer).await
}

/// Returns a number of a statement, or a ratio, with everything that it was calculated from.
#[tauri::command]
pub async fn figure(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    company: String,
    year: i16,
    span: Span,
    measure: String,
) -> Result<Option<Figure>, CommandError> {
    let rules = downloads.rules();
    let answer = if Ratio::find(&measure).is_some() {
        index.ratio(&rules, &company, year, span, &measure).await
    } else {
        index
            .figure(&rules, &company, year, span, &measure, None)
            .await
    };
    answered(&downloads, answer).await
}

/// Returns a ratio of the newest 12 months with the price of now, and with everything that it was calculated
/// from.
#[tauri::command]
pub async fn figure_now(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    data: State<'_, UserData>,
    company: String,
    measure: String,
) -> Result<Option<Figure>, CommandError> {
    let typed = data.typed_quote(&company).await?;
    let answer = index
        .ratio_now(&downloads.rules(), &company, &measure, typed)
        .await;
    answered(&downloads, answer).await
}

/// Returns the forecast of the revenue, or why there is none.
#[tauri::command]
pub async fn forecast(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    company: String,
) -> Result<Outlook, CommandError> {
    let answer = index.forecast(&downloads.rules(), &company).await;
    answered(&downloads, answer).await
}

/// Returns a forecast that was made on a day, with everything that explains it.
#[tauri::command]
pub async fn forecast_figure(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    company: String,
    quarter: Quarter,
    day: Date,
) -> Result<Option<Figure>, CommandError> {
    let answer = index
        .forecast_figure(&downloads.rules(), &company, quarter, day)
        .await;
    answered(&downloads, answer).await
}

/// Returns the revenue of a quarter as it was known on a day.
#[tauri::command]
pub async fn revenue_on(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    company: String,
    quarter: Quarter,
    day: Date,
) -> Result<Option<Figure>, CommandError> {
    let answer = index
        .revenue_on(&downloads.rules(), &company, quarter, day)
        .await;
    answered(&downloads, answer).await
}

/// Returns what a company is worth now, with the newest prices of the SEC or the ones that the user typed.
#[tauri::command]
pub async fn worth(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    data: State<'_, UserData>,
    company: String,
) -> Result<Worth, CommandError> {
    let market = market(&index, &downloads, &company).await?;
    Ok(market.worth(data.typed_quote(&company).await?))
}

/// Stores the prices that the user typed for one day, one for each listed share, and returns what the company
/// is worth with them.
#[tauri::command]
pub async fn type_prices(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    data: State<'_, UserData>,
    company: String,
    day: Date,
    values: BTreeMap<String, Decimal>,
) -> Result<Worth, CommandError> {
    let market = market(&index, &downloads, &company).await?;
    let quote = market
        .typed(day, &values, latest_day())
        .map_err(|error| CommandError::WrongPrice(error.to_string()))?;
    data.save_quote(&company, Some(&quote)).await?;
    Ok(market.worth(Some(quote)))
}

/// Returns the day that it is now in the first time zone of the world. The interface knows the day of the user,
/// and only offers days until then.
fn latest_day() -> Date {
    const FIRST_ZONE: SignedDuration = SignedDuration::from_hours(14);
    TimeZone::UTC
        .to_datetime(Timestamp::now() + FIRST_ZONE)
        .date()
}

/// Forgets the prices that the user typed for a company, and returns what it is worth without them.
#[tauri::command]
pub async fn remove_typed_prices(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    data: State<'_, UserData>,
    company: String,
) -> Result<Worth, CommandError> {
    let market = market(&index, &downloads, &company).await?;
    data.save_quote(&company, None).await?;
    Ok(market.worth(None))
}

async fn market(
    index: &Index,
    downloads: &Downloads,
    company: &str,
) -> Result<Market, CommandError> {
    let answer = index.market(&downloads.rules(), company).await;
    answered(downloads, answer).await
}

/// Gives an answer of the index to the interface. A damaged file is removed before, so that the row of the
/// company offers its download again.
pub async fn answered<T>(
    downloads: &Downloads,
    answer: Result<T, IndexError>,
) -> Result<T, CommandError> {
    if let Err(IndexError::Damaged(company)) = &answer {
        repair(downloads, company).await;
    }
    Ok(answer?)
}

/// Lists the filings of a company, with the newest first.
#[tauri::command(async)]
pub fn filings(library: State<'_, Library>, company: String) -> Result<Vec<Filing>, CommandError> {
    read_filings(&library, &company)
}

/// Returns a statement of a filing as the company wrote it, or nothing if the filing does not have it. Without
/// a filing, it is the newest one that has the statement.
#[tauri::command]
pub async fn reported_statement(
    index: State<'_, Arc<Index>>,
    downloads: State<'_, Downloads>,
    company: String,
    statement: Statement,
    accession: Option<String>,
) -> Result<Option<ReportedStatement>, CommandError> {
    let answer = index
        .reported(
            &downloads.rules(),
            &company,
            statement,
            accession.as_deref(),
        )
        .await;
    answered(&downloads, answer).await
}

/// Where a place is inside a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Position {
    /// Part of the page, counted from 1.
    part: usize,
    /// The page does not have the place, so the part is the first one.
    lost: bool,
}

/// Returns the part of a page that has a number. A frame cannot tell that a page is
/// unreadable, so this also fails if it is.
///
/// A damaged file is removed, so that the row of the company offers its download again.
#[tauri::command]
pub async fn page_part(
    library: State<'_, Library>,
    pages: State<'_, Pages>,
    downloads: State<'_, Downloads>,
    company: String,
    accession: String,
    document: String,
    anchor: Option<String>,
) -> Result<Position, CommandError> {
    let id = company.clone();
    let job = move |library: &Library, pages: &Pages| {
        find_part(
            pages,
            library,
            &id,
            &accession,
            &document,
            anchor.as_deref(),
        )
    };
    read_page(&library, &pages, &downloads, &company, job).await
}

/// Finds the sections of a document in its table of contents. A document without one has none.
///
/// # Errors
///
/// Fails if the page is not there or cannot be read.
#[tauri::command]
pub async fn page_sections(
    library: State<'_, Library>,
    pages: State<'_, Pages>,
    downloads: State<'_, Downloads>,
    company: String,
    accession: String,
    document: String,
) -> Result<Vec<Section>, CommandError> {
    let id = company.clone();
    let job = move |library: &Library, pages: &Pages| {
        let page = pages.find(library, &id, &accession, &document)?;
        Ok(page.sections())
    };
    read_page(&library, &pages, &downloads, &company, job).await
}

/// Runs a job that reads a page, without holding up the window. A damaged file is downloaded again.
async fn read_page<T: Send + 'static>(
    library: &Library,
    pages: &Pages,
    downloads: &Downloads,
    company: &str,
    job: impl FnOnce(&Library, &Pages) -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    let (library, pages) = (library.clone(), pages.clone());
    let found = tauri::async_runtime::spawn_blocking(move || job(&library, &pages))
        .await
        .map_err(|error| CommandError::Unreadable(error.to_string()))?;
    if let Err(CommandError::Unreadable(_)) = &found {
        repair(downloads, company).await;
    }
    found
}

fn find_part(
    pages: &Pages,
    library: &Library,
    company: &str,
    accession: &str,
    document: &str,
    anchor: Option<&str>,
) -> Result<Position, CommandError> {
    let page = pages.find(library, company, accession, document)?;
    let part = anchor.map_or(Some(0), |anchor| page.part_of(anchor));
    // Without the place, the page can still be read and helps the user.
    Ok(Position {
        part: part.unwrap_or_default() + 1,
        lost: part.is_none(),
    })
}

fn read_filings(library: &Library, company: &str) -> Result<Vec<Filing>, CommandError> {
    Ok(library.read(company, |company| {
        company.filings().into_iter().cloned().collect()
    })?)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use std::fs;
    use std::path::Path;

    use fg_core::calendar::Calendar;
    use fg_core::fact::{Fact, Line, PlaceKind};
    use fg_core::forecast::{self, newest_quarters};
    use fg_core::market::{Market, Quote};
    use fg_core::ratios::{RATIOS, Statements, Table};
    use fg_core::reported::reported_statements;
    use fg_core::standard::{Column, Standardizer};
    use fg_data::company::Company;
    use fg_data::index::REVENUE;
    use fg_data::rules::Rules;
    use fg_updates::downloads::{CompanyProfile, Step};
    use fg_updates::updates::ListSummary;

    use super::*;

    /// Set it to write the answers again after a wanted change.
    const UPDATE_VARIABLE: &str = "UPDATE_FIXTURES";
    /// Compression level of the large answers. It is slow, and only a wanted change needs it.
    const LEVEL: i32 = 19;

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
            (Problem::Damaged, "damaged"),
        ];
        for (problem, name) in problems {
            let written = serde_json::to_value(problem).expect("JSON");
            assert_eq!(written, name);
        }
    }

    /// The answer has a company in each step. `types.test.ts` reads it with the types of the interface.
    fn companies_in_every_step(library: &Library) -> Vec<CompanyStatus> {
        let ready = library.companies().expect("companies").into_iter();
        let rules = Rules::built_in().expect("valid rules");
        let status = |id: &str, ready, done, step| CompanyStatus {
            id: id.to_owned(),
            profile: CompanyProfile::find(&rules, id),
            used: if ready { 5_300_000 } else { 0 },
            revision: format!("{id} {ready}"),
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

    /// The numbers of a company as the index gives them, with each figure under its period and measure.
    #[derive(Serialize)]
    struct Numbers {
        summary: Option<Summary>,
        worth: Worth,
        /// The same with the prices of [`typed_values`], as the interface asks for them in its tests.
        typed: Typed,
        /// The statements and the ratios.
        statements: BTreeMap<String, StandardStatement>,
        valuation: Valuations,
        /// Numbers of the statements and ratios.
        figures: BTreeMap<String, BTreeMap<String, Figure>>,
        /// The statements in the words of the company, by filing and name.
        reported: BTreeMap<String, BTreeMap<&'static str, ReportedStatement>>,
    }

    /// Prices that a user types, and the answer to them.
    #[derive(Serialize)]
    struct Typed {
        day: Date,
        values: BTreeMap<String, Decimal>,
        worth: Worth,
        valuation: Valuations,
    }

    /// The ratios with one price of now.
    #[derive(Serialize)]
    struct Valuations {
        tables: BTreeMap<String, Valuation>,
        /// The figures of the column of now.
        now: BTreeMap<&'static str, Figure>,
    }

    /// Makes a price for each listed share of a company, for a day after all prices of the fixtures.
    fn typed_values(market: &Market) -> (Date, BTreeMap<String, Decimal>) {
        let values = market
            .listed()
            .map(|(_, ticker)| (ticker.to_owned(), Decimal::new(12345, 2)));
        (date(2026, 12, 23), values.collect())
    }

    /// Reads the statements from the index. The figures come from the files, because asking for thousands of
    /// them takes minutes. A test of `fg-data` proves that the index has the same ones.
    async fn numbers(library: &Library, rules: &Arc<Rules>, company: &str) -> Numbers {
        let folder = std::env::temp_dir().join(format!("fg-answers-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let index = Index::open(folder.join(company), library.clone())
            .await
            .expect("an index");
        let mut statements = BTreeMap::new();
        for periods in ALL_PERIODS {
            let kind = name_of(periods);
            for name in Statement::ALL {
                let answer = index.statement(rules, company, name, periods, None).await;
                let key = format!("{}-{kind}", name.name());
                statements.insert(key, answer.expect("a statement"));
            }
            let answer = index.ratios(rules, company, periods).await;
            statements.insert(format!("ratios-{kind}"), answer.expect("the ratios"));
        }
        let summary = index.summary(rules, company).await.expect("a summary");
        let market = index.market(rules, company).await.expect("a market");
        let (day, values) = typed_values(&market);
        // A company whose classes have no prices takes no typed price, so its typed answers are the plain ones.
        let quote = (!values.is_empty()).then(|| market.typed(day, &values, day).expect("prices"));
        let columns = columns(library, rules, company);
        let valuations = async |typed: Option<&Quote>| {
            let mut tables = BTreeMap::new();
            for periods in ALL_PERIODS {
                let answer = index
                    .valuation(rules, company, periods, typed.cloned())
                    .await;
                tables.insert(name_of(periods), answer.expect("a valuation"));
            }
            let now = with_statements(rules, &columns, &market, |statements| {
                statements.ratios_now(of_valuation(), typed.cloned())
            });
            let ids = of_valuation().map(|ratio| ratio.id);
            Valuations {
                tables,
                now: ids.zip(now.unwrap_or_default()).collect(),
            }
        };
        let valuation = valuations(None).await;
        let typed_valuation = valuations(quote.as_ref()).await;
        index.close().await;
        fs::remove_dir_all(&folder).expect("the folder is removed");
        let mut by_filing: BTreeMap<String, BTreeMap<_, _>> = BTreeMap::new();
        for (name, shown) in reported(library, company) {
            let filing = by_filing.entry(shown.filing.accession.clone());
            filing.or_default().insert(name.name(), shown);
        }
        Numbers {
            reported: by_filing,
            summary,
            worth: market.worth(None),
            typed: Typed {
                day,
                values,
                worth: market.worth(quote),
                valuation: typed_valuation,
            },
            statements,
            valuation,
            figures: figures(rules, &columns, &market),
        }
    }

    fn rows(library: &Library, company: &str) -> (Vec<Fact>, Vec<Line>) {
        let read = |company: &Company| {
            (
                company.facts().expect("facts"),
                company.lines().expect("lines"),
            )
        };
        library.read(company, read).expect("the company")
    }

    /// A test of `fg-data` proves that the index has the same statements.
    fn reported(library: &Library, company: &str) -> Vec<(Statement, ReportedStatement)> {
        let (facts, lines) = rows(library, company);
        let rules = Rules::built_in().expect("valid rules");
        reported_statements(&rules.splits, company, &facts, &lines)
    }

    const ALL_PERIODS: [Periods; 3] =
        [Periods::Quarters, Periods::Years, Periods::LastTwelveMonths];

    fn name_of(periods: Periods) -> String {
        let name = serde_json::to_value(periods).expect("JSON");
        name.as_str().expect("a name").to_owned()
    }

    fn of_valuation() -> impl Iterator<Item = &'static Ratio> {
        RATIOS
            .iter()
            .filter(|ratio| ratio.table == Table::Valuation)
    }

    fn columns(library: &Library, rules: &Rules, company: &str) -> Vec<Column> {
        let (facts, lines) = rows(library, company);
        standardizer(rules, company, &facts, &lines)
            .known_at(None)
            .columns
    }

    fn standardizer<'a>(
        rules: &'a Rules,
        company: &str,
        facts: &'a [Fact],
        lines: &'a [Line],
    ) -> Standardizer<'a> {
        let known = CompanyProfile::find(rules, company).expect("a known company");
        let calendar = Calendar {
            year_end_month: known.fiscal_year_end_month,
        };
        Standardizer::new(
            &rules.measures,
            &rules.splits,
            company,
            calendar,
            facts,
            lines,
        )
    }

    /// The forecast of a company, with the figures of its quarters by the day of the question.
    #[derive(Serialize)]
    struct Outlooks {
        outlook: Outlook,
        /// The revenue of the quarters as it is known now.
        history: BTreeMap<String, Figure>,
        forecasts: BTreeMap<Date, BTreeMap<String, Figure>>,
        revenue: BTreeMap<Date, BTreeMap<String, Figure>>,
    }

    /// Every forecast of a company with its explanation. The figures come from the files, as in [`numbers`].
    fn outlooks(library: &Library, rules: &Rules, company: &str) -> Outlooks {
        let (facts, lines) = rows(library, company);
        let standardizer = standardizer(rules, company, &facts, &lines);
        let revenue = rules.measures.position(REVENUE).expect("a measure");
        let mut found = Outlooks {
            outlook: match forecast::forecast(&forecast::known(&standardizer, revenue)) {
                Ok(made) => Outlook::Ready(made),
                Err(reason) => Outlook::None(reason),
            },
            history: BTreeMap::new(),
            forecasts: BTreeMap::new(),
            revenue: BTreeMap::new(),
        };
        let Outlook::Ready(made) = &found.outlook else {
            return found;
        };
        let known_at = |day| standardizer.known_at(day);
        let name = |quarter: Quarter| format!("{}-{}", quarter.year, quarter.quarter);
        for (quarter, figure) in newest_quarters(&known_at(None), revenue) {
            found.history.insert(name(quarter), figure.clone());
        }
        let mut days: Vec<Date> = made
            .tests
            .iter()
            .flat_map(|test| [test.day, test.published])
            .chain([made.day])
            .collect();
        days.sort_unstable();
        days.dedup();
        for day in days {
            let known = known_at(Some(day));
            let quarters = newest_quarters(&known, revenue);
            let of_day = made.tests.iter().filter(|test| test.day == day);
            let tests = of_day.map(|test| (test.quarter, test.figure(&made.unit, &quarters)));
            let ahead = made.ahead.iter().filter(|_| day == made.day);
            let ahead = ahead.map(|one| (one.quarter, made.figure(one.quarter, &quarters)));
            for (quarter, figure) in tests.chain(ahead) {
                let figures = found.forecasts.entry(day).or_default();
                figures.insert(name(quarter), figure.expect("a figure"));
            }
            for test in made.tests.iter().filter(|test| test.published == day) {
                let mut quarters = quarters.iter();
                let real = quarters.find(|(quarter, _)| *quarter == test.quarter);
                let figure = real.expect("the real number").1.clone();
                let figures = found.revenue.entry(day).or_default();
                figures.insert(name(test.quarter), figure);
            }
        }
        found
    }

    /// Netflix is here with all its income statements, because a forecast needs many years. The others have
    /// too few quarters.
    #[test]
    fn the_recorded_forecasts_are_current() {
        let rules = Rules::built_in().expect("valid rules");
        let histories = Library::new(fixtures().join("histories"));
        for company in library().companies().expect("companies") {
            let long = histories.companies().expect("companies").contains(&company);
            let library = if long { histories.clone() } else { library() };
            let answer = outlooks(&library, &rules, &company);
            assert_eq!(matches!(answer.outlook, Outlook::Ready(_)), long);
            check_large(&format!("{company}/forecast"), &answer);
        }
    }

    fn with_statements<T>(
        rules: &Rules,
        columns: &[Column],
        market: &Market,
        ask: impl FnOnce(&Statements) -> T,
    ) -> T {
        let measures = rules.measures.measures.iter();
        let measures: Vec<_> = measures.map(|measure| measure.id.clone()).collect();
        ask(&Statements {
            measures: &measures,
            columns,
            market,
        })
    }

    /// A test of `fg-data` proves that the index has the same numbers.
    fn figures(
        rules: &Rules,
        columns: &[Column],
        market: &Market,
    ) -> BTreeMap<String, BTreeMap<String, Figure>> {
        let measures = rules.measures.measures.iter();
        let ids: Vec<_> = measures
            .map(|measure| measure.id.as_str())
            .chain(RATIOS.iter().map(|ratio| ratio.id))
            .map(str::to_owned)
            .collect();
        with_statements(rules, columns, market, |statements| {
            let of_column = |column: &Column| {
                let ratios = statements
                    .ratios(RATIOS, column.year, column.span)
                    .expect("a column");
                let figures = column.figures.iter().cloned().chain(ratios);
                let period = format!("{}-{}", column.year, span_name(column.span));
                (period, ids.iter().cloned().zip(figures).collect())
            };
            columns.iter().map(of_column).collect()
        })
    }

    /// `fixtures.ts` makes the same names.
    fn span_name(span: Span) -> String {
        match span {
            Span::Quarter(quarter) => format!("quarter-{quarter}"),
            Span::LastTwelveMonths(quarter) => format!("last_twelve_months-{quarter}"),
            Span::Year => "year".to_owned(),
        }
    }

    fn is_updating() -> bool {
        std::env::var_os(UPDATE_VARIABLE).is_some()
    }

    #[test]
    fn the_recorded_numbers_are_current() {
        let library = library();
        let rules = Arc::new(Rules::built_in().expect("valid rules"));
        for company in library.companies().expect("companies") {
            let answer = numbers(&library, &rules, &company);
            let answer = tauri::async_runtime::block_on(answer);
            check_large(&format!("{company}/numbers"), &answer);
        }
    }

    /// Compares an answer with the recorded one. Large answers say the same words many times, so they are
    /// compressed.
    fn check_large(name: &str, answer: &impl Serialize) {
        let answer = serde_json::to_vec(answer).expect("JSON");
        let path = fixtures().join(format!("answers/{name}.json.zst"));
        if is_updating() {
            let small = zstd::encode_all(answer.as_slice(), LEVEL).expect("compressed");
            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(&path, small).expect("the answer is written");
        }
        let recorded = fs::File::open(&path).expect("a recorded answer");
        assert!(
            zstd::decode_all(recorded).expect("a compressed answer") == answer,
            "{name} changed. Set {UPDATE_VARIABLE}=1 to record it again."
        );
    }

    /// The parts of the pages by document. `vite.fixtures.ts` adds the style, so a change of the style does
    /// not change these files.
    #[test]
    fn the_recorded_pages_are_current() {
        let library = library();
        for company in library.companies().expect("companies") {
            let mut pages: BTreeMap<String, BTreeMap<&str, Vec<String>>> = BTreeMap::new();
            let mut sections = BTreeMap::new();
            let filings = read_filings(&library, &company).expect("filings");
            for filing in filings
                .into_iter()
                .filter(|filing| filing.source.has_pages())
            {
                for document in filing.documents {
                    let parts = Pages::default()
                        .find(&library, &company, &filing.accession, &document.name)
                        .expect("a page");
                    let name = format!("{}/{}", filing.accession, document.name);
                    let found = parts.sections();
                    for Section { place, .. } in &found {
                        assert!(parts.part_of(place).is_some(), "{name} has no {place}");
                    }
                    sections.insert(name.clone(), found);
                    let render = |language| {
                        (0..parts.count())
                            .filter_map(|part| parts.render(part, language, ""))
                            .collect()
                    };
                    pages.insert(
                        name,
                        [("en", render(Language::En)), ("es", render(Language::Es))].into(),
                    );
                }
            }
            check_large(&format!("{company}/pages"), &pages);
            check(&format!("{company}/sections"), &sections);
        }
    }

    /// The interface is tested with these answers, so they must be what the commands return.
    #[test]
    fn the_recorded_answers_are_current() {
        let library = library();
        check("companies", &companies_in_every_step(&library));
        check("list", &good_list());
        for company in library.companies().expect("companies") {
            let filings = read_filings(&library, &company).expect("filings");
            check(&format!("{company}/filings"), &filings);
        }
    }

    /// Compares a small answer with the recorded one.
    fn check(name: &str, answer: &impl Serialize) {
        let path = fixtures().join("answers").join(format!("{name}.json"));
        let answer = serde_json::to_string(answer).expect("JSON") + "\n";
        if is_updating() {
            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(&path, &answer).expect("the answer is written");
        }
        let recorded = fs::read_to_string(&path).expect("a recorded answer");
        assert!(
            recorded == answer,
            "{name} changed. Set {UPDATE_VARIABLE}=1 to record it again."
        );
    }

    #[test]
    fn a_number_that_can_be_marked_exists_in_its_page() {
        let library = library();
        let pages = Pages::default();
        let mut marked = 0;
        for (_, shown) in reported(&library, "aapl") {
            for figure in shown.rows.into_iter().flat_map(|row| row.figures) {
                let Figure::Reported { source, .. } = figure else {
                    continue;
                };
                let place = source.place;
                let page = pages
                    .find(&library, "aapl", &place.accession, &place.document)
                    .expect("a page");
                let Some(anchor) = place.anchor else {
                    assert_eq!(place.kind, PlaceKind::Statement);
                    continue;
                };
                let mark = format!("id=\"{anchor}\"");
                let part = page.part_of(&anchor).expect("a part");
                assert!(
                    page.content(part).expect("a part").contains(&mark),
                    "{anchor}"
                );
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
        let find = |document, anchor| {
            let pages = Pages::default();
            find_part(
                &pages,
                &library,
                "aapl",
                &filing.accession,
                document,
                anchor,
            )
        };
        for (anchor, lost) in [(None, false), (Some("none"), true)] {
            let position = find(main, anchor).expect("a page");
            assert_eq!(position, Position { part: 1, lost });
        }
        for document in ["none.htm", "../facts.parquet"] {
            let error = find(document, None);
            assert!(matches!(error, Err(CommandError::Unreadable(_))));
        }
    }

    /// Apple shows this line without a number. Every other empty place would be a lost number.
    #[test]
    fn only_a_line_without_numbers_is_empty() {
        let library = library();
        for (_, shown) in reported(&library, "aapl") {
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

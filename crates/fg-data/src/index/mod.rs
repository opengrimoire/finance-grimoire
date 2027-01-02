//! The local index: the statements of the companies, standardized and as they wrote them, ready to be shown.
//!
//! Reading a company from its files takes up to a second, and reading it from here takes milliseconds.
//! Everything in the index comes from the files, so it is never repaired: a damaged one, or one of another
//! version, is deleted, and the rows come back when somebody asks for them.

mod cell;
mod content;
mod forecast;
mod ratios;
mod read;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use fg_core::fact::Statement;
use fg_core::figure::Figure;
use fg_core::market::{Market, Quote};
use fg_core::ratios::Table;
use fg_core::reported::ReportedStatement;
use fg_core::standard::{Periods, Span};
use jiff::civil::Date;
use sqlx::sqlite::{
    SqliteAutoVacuum, SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions,
    SqliteSynchronous,
};
use thiserror::Error;
use tokio::sync::{Mutex, RwLock};

use crate::company::CompanyError;
use crate::library::Library;
use crate::rows::RowError;
use crate::rules::Rules;
use content::{Content, origin};
use ratios::GroundOf;
use read::{AsReported, Figures, InShort, Presence, Prices, Question, Rows};

pub use content::REVENUE;
pub use forecast::{Outlook, OutlookFigures, TestFigures};
pub use ratios::{Now, NumberKey, Valuation};
pub use read::{Heading, MeasureRow, StandardStatement, Summary};

/// Changes with the tables, with the form of what the index keeps, and with every change of the code that gives
/// other numbers for the same files.
/// `tests/periods.rs` compares it with a hash of the numbers, and `tests/index.rs` with one of a forecast.
pub const INDEX_VERSION: u32 = 15;
const SCHEMA: &str = include_str!("schema.sql");
/// Files that SQLite keeps next to a database.
const COMPANIONS: [&str; 3] = ["-wal", "-shm", "-journal"];
const CONNECTIONS: u32 = 4;
const TRIES_TO_DELETE: u32 = 20;
const WAIT_TO_DELETE: Duration = Duration::from_millis(50);

/// Why the index has no answer.
#[derive(Debug, Error)]
pub enum IndexError {
    /// The company cannot be opened.
    #[error(transparent)]
    Company(#[from] CompanyError),
    /// A file of the company is not the one that was installed.
    #[error("a file of {0} is damaged")]
    Damaged(String),
    /// The files are right, and still cannot be read.
    #[error(transparent)]
    Rows(#[from] RowError),
    /// The rules do not know the company.
    #[error("{0} is not in the list of companies")]
    Unlisted(String),
    /// The database does not work.
    #[error("the index cannot be used: {0}")]
    Database(#[from] sqlx::Error),
    /// The calculation ended early.
    #[error("the index cannot be made: {0}")]
    Broken(#[from] tokio::task::JoinError),
}

#[derive(Debug)]
struct Store {
    pool: SqlitePool,
    /// Grows with every new database, so that two jobs that fail do not replace it twice.
    turn: u32,
    /// The database is in memory, because a file does not work.
    temporary: bool,
}

/// The local index of a library.
#[derive(Debug)]
pub struct Index {
    path: PathBuf,
    library: Library,
    store: RwLock<Store>,
    /// Only one company at a time is calculated, because it needs much memory.
    building: Mutex<()>,
    /// Only one forecast at a time is made, so that two questions do not make the same one twice.
    forecasting: Mutex<()>,
}

impl Index {
    /// Opens the index of a library. A file that cannot be used is replaced. If that does not work either,
    /// the index stays in memory until the app closes.
    ///
    /// # Errors
    ///
    /// Fails only if there is no memory.
    pub async fn open(path: impl Into<PathBuf>, library: Library) -> Result<Self, IndexError> {
        let path = path.into();
        let store = match open_file(&path).await {
            Ok(pool) => Store {
                pool,
                turn: 0,
                temporary: false,
            },
            Err(error) => {
                eprintln!("the index starts again: {error}");
                fresh(&path, 0).await?
            }
        };
        Ok(Self {
            path,
            library,
            store: RwLock::new(store),
            building: Mutex::new(()),
            forecasting: Mutex::new(()),
        })
    }

    /// Returns the periods of one kind of a standardized statement. With a day, it has only what was public
    /// then, and it takes up to a second, because the index has only the numbers of now.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn statement(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        statement: Statement,
        periods: Periods,
        known_at: Option<Date>,
    ) -> Result<StandardStatement, IndexError> {
        let measures = rules
            .measures
            .measures
            .iter()
            .filter(|measure| measure.statement == statement || measure.also_in == Some(statement))
            .map(|measure| measure.id.clone())
            .collect();
        self.ask_at(rules, company, &Rows(measures, periods), known_at)
            .await
    }

    /// Returns one number of a statement with everything that it was calculated from, or nothing if there is
    /// no such period or measure. With a day, it is the number that was known then.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn figure(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        year: i16,
        span: Span,
        measure: &str,
        known_at: Option<Date>,
    ) -> Result<Option<Figure>, IndexError> {
        let Some(place) = rules
            .measures
            .measures
            .iter()
            .position(|one| one.id == measure)
        else {
            return Ok(None);
        };
        let figures = self
            .ask_at(rules, company, &Figures(year, span), known_at)
            .await?;
        Ok(figures.and_then(|figures| figures.into_iter().nth(place)))
    }

    /// Returns a statement of a filing as the company wrote it, or nothing if the filing does not have it.
    /// Without a filing, it is the newest one that has the statement.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn reported(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        statement: Statement,
        accession: Option<&str>,
    ) -> Result<Option<ReportedStatement>, IndexError> {
        self.ask(rules, company, &AsReported(statement, accession))
            .await
    }

    /// Returns what the list of companies shows of one company, or nothing if it has no periods.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn summary(
        &self,
        rules: &Arc<Rules>,
        company: &str,
    ) -> Result<Option<Summary>, IndexError> {
        self.ask(rules, company, &InShort).await
    }

    /// Returns the shares and prices of a company.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn market(&self, rules: &Arc<Rules>, company: &str) -> Result<Market, IndexError> {
        self.ask(rules, company, &Prices).await
    }

    /// Returns the ratios of the statements in the periods of one kind.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn ratios(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        periods: Periods,
    ) -> Result<StandardStatement, IndexError> {
        self.ask(rules, company, &ratios::rows(Table::Ratios, periods))
            .await
    }

    /// Returns the ratios with the price of the shares: each period with the price of its time, and the
    /// newest 12 months with the price that counts now. See [`Market::current`] for the typed prices.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn valuation(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        periods: Periods,
        typed: Option<Quote>,
    ) -> Result<Valuation, IndexError> {
        let rows = ratios::rows(Table::Valuation, periods);
        let statement = self.ask(rules, company, &rows).await?;
        let ground = self.ask(rules, company, &GroundOf(vec![])).await?;
        Ok(ground.valuation(rules, statement, typed))
    }

    /// Returns one ratio of a period with its formula and inputs, or nothing if there is no such period or
    /// ratio.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn ratio(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        year: i16,
        span: Span,
        ratio: &str,
    ) -> Result<Option<Figure>, IndexError> {
        let measure = ratio.to_owned();
        let key = NumberKey {
            year,
            span,
            measure,
        };
        let found = self.figures(rules, company, &[key]).await?;
        Ok(found.into_iter().next().flatten())
    }

    /// Returns one ratio of the newest 12 months with the price that counts now.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn ratio_now(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        ratio: &str,
        typed: Option<Quote>,
    ) -> Result<Option<Figure>, IndexError> {
        let ratios = [ratio.to_owned()];
        let found = self.figures_now(rules, company, &ratios, typed).await?;
        Ok(found.into_iter().next().flatten())
    }

    /// Returns many numbers of the statements and many ratios at once, in the order of the keys. A key without
    /// such a period or measure has none.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn figures(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        keys: &[NumberKey],
    ) -> Result<Vec<Option<Figure>>, IndexError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let columns = keys.iter().map(|key| (key.year, key.span)).collect();
        let ground = self.ask(rules, company, &GroundOf(columns)).await?;
        Ok(ground.figures(rules, keys))
    }

    /// Returns ratios of the newest 12 months with the price that counts now, in the order of their names.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn figures_now(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        ratios: &[String],
        typed: Option<Quote>,
    ) -> Result<Vec<Option<Figure>>, IndexError> {
        let ground = self.ask(rules, company, &GroundOf(vec![])).await?;
        Ok(ground.figures_now(rules, ratios, typed.as_ref()))
    }

    /// Calculates every company that is new or out of date, and forgets the ones that are gone. A company
    /// that does not work does not stop the others.
    ///
    /// Returns the companies with a damaged file.
    ///
    /// # Errors
    ///
    /// Fails if the companies on the device cannot be listed or the index does not work.
    pub async fn follow(&self, rules: &Arc<Rules>) -> Result<Vec<String>, IndexError> {
        let library = self.library.clone();
        let there = tokio::task::spawn_blocking(move || library.companies())
            .await?
            .map_err(CompanyError::File)?;
        self.keep_only(&there).await?;
        let mut damaged = Vec::new();
        for company in there {
            match self.ask(rules, &company, &Presence).await {
                Ok(()) => {}
                Err(IndexError::Damaged(company)) => damaged.push(company),
                Err(error) => eprintln!("{company} is not in the index: {error}"),
            }
        }
        Ok(damaged)
    }

    /// Removes the rows of all companies that are not on the device.
    async fn keep_only(&self, there: &[String]) -> Result<(), IndexError> {
        let store = self.store.read().await;
        // A company that is calculated now can be gone, so its rows must not come after this.
        let _building = self.building.lock().await;
        sqlx::query("DELETE FROM companies WHERE id NOT IN (SELECT value FROM json_each(?1))")
            .bind(serde_json::json!(there).to_string())
            .execute(&store.pool)
            .await?;
        Ok(())
    }

    /// Answers from the index, or from the files for a day in the past.
    async fn ask_at<Q: Question>(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        question: &Q,
        known_at: Option<Date>,
    ) -> Result<Q::Answer, IndexError> {
        if known_at.is_none() {
            return self.ask(rules, company, question).await;
        }
        let _building = self.building.lock().await;
        let (library, rules, id) = (self.library.clone(), Arc::clone(rules), company.to_owned());
        let job = move || Content::calculate(&library, &rules, &id, known_at);
        Ok(question.pick(&tokio::task::spawn_blocking(job).await??))
    }

    /// Asks for rows of a company, and calculates them before when they are not there or out of date.
    async fn ask<Q: Question>(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        question: &Q,
    ) -> Result<Q::Answer, IndexError> {
        loop {
            let store = self.store.read().await;
            let (turn, temporary) = (store.turn, store.temporary);
            let result = self.try_to_ask(&store.pool, rules, company, question).await;
            drop(store);
            match result {
                Err(IndexError::Database(error)) if !temporary => {
                    eprintln!("the index starts again: {error}");
                    self.replace(turn).await?;
                }
                result => return result,
            }
        }
    }

    async fn try_to_ask<Q: Question>(
        &self,
        pool: &SqlitePool,
        rules: &Arc<Rules>,
        company: &str,
        question: &Q,
    ) -> Result<Q::Answer, IndexError> {
        let mut wanted = self.origin(rules, company).await?;
        if let Some(answer) = answer(pool, company, &wanted, question).await? {
            return Ok(answer);
        }
        let _building = self.building.lock().await;
        loop {
            // Another job can have done the same while this one waited.
            if let Some(answer) = answer(pool, company, &wanted, question).await? {
                return Ok(answer);
            }
            let (library, rules, id) =
                (self.library.clone(), Arc::clone(rules), company.to_owned());
            let job = move || -> Result<_, IndexError> {
                let content = Content::calculate(&library, &rules, &id, None)?;
                let packed = content.pack().map_err(CompanyError::File)?;
                Ok((content, packed))
            };
            let (content, packed) = tokio::task::spawn_blocking(job).await??;
            content.store(pool, company, &packed).await?;
            wanted = content.origin;
        }
    }

    async fn origin(&self, rules: &Arc<Rules>, company: &str) -> Result<String, IndexError> {
        let (library, rules, id) = (self.library.clone(), Arc::clone(rules), company.to_owned());
        let found = tokio::task::spawn_blocking(move || {
            library.read(&id, |company| origin(company, &rules))
        });
        Ok(found.await??)
    }

    /// Starts with a new database, unless another job already did.
    async fn replace(&self, turn: u32) -> Result<(), IndexError> {
        let mut store = self.store.write().await;
        if store.turn == turn {
            store.pool.close().await;
            *store = fresh(&self.path, turn + 1).await?;
        }
        Ok(())
    }

    /// Closes the database, so that everything is in one file.
    pub async fn close(&self) {
        self.store.read().await.pool.close().await;
    }
}

/// Makes an empty database. The first time is a file, and after that memory: a new file that fails again has
/// a reason that another one does not solve, for example a full disk.
async fn fresh(path: &Path, turn: u32) -> Result<Store, IndexError> {
    if turn <= 1 {
        match delete(path).await {
            Err(error) => eprintln!("the index cannot be deleted: {error}"),
            Ok(()) => match open_file(path).await {
                Err(error) => eprintln!("the index cannot be made: {error}"),
                Ok(pool) => {
                    return Ok(Store {
                        pool,
                        turn,
                        temporary: false,
                    });
                }
            },
        }
    }
    // Each connection would have its own database, so there is only one, and it never closes.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_with(SqliteConnectOptions::new().in_memory(true))
        .await?;
    prepare(&pool).await?;
    Ok(Store {
        pool,
        turn,
        temporary: true,
    })
}

/// Deletes the database. Windows does not delete a file that is still open, and SQLite closes a file that it
/// could not read a moment after its error.
async fn delete(path: &Path) -> io::Result<()> {
    for _ in 0..TRIES_TO_DELETE {
        if delete_now(path).is_ok() {
            return Ok(());
        }
        tokio::time::sleep(WAIT_TO_DELETE).await;
    }
    delete_now(path)
}

fn delete_now(path: &Path) -> io::Result<()> {
    for companion in ["", COMPANIONS[0], COMPANIONS[1], COMPANIONS[2]] {
        let mut name = path.as_os_str().to_owned();
        name.push(companion);
        match fs::remove_file(PathBuf::from(name)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

async fn open_file(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .auto_vacuum(SqliteAutoVacuum::Full)
        .journal_mode(SqliteJournalMode::Wal)
        // A power cut can lose the last rows, and they come back from the files.
        .synchronous(SqliteSynchronous::Normal);
    let pool = SqlitePoolOptions::new()
        .max_connections(CONNECTIONS)
        .connect_with(options)
        .await?;
    match prepare(&pool).await {
        Ok(()) => Ok(pool),
        Err(error) => {
            pool.close().await;
            Err(error)
        }
    }
}

/// Makes the tables of an empty database, and refuses one of another version.
async fn prepare(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
    let version: u32 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&mut *transaction)
        .await?;
    match version {
        INDEX_VERSION => return Ok(()),
        0 => {}
        other => {
            let message = format!("the index has version {other}");
            return Err(sqlx::Error::Configuration(message.into()));
        }
    }
    sqlx::raw_sql(SCHEMA).execute(&mut *transaction).await?;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "PRAGMA user_version = {INDEX_VERSION}"
    )))
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// Answers a question if the rows of the company come from the wanted files and rules.
async fn answer<Q: Question>(
    pool: &SqlitePool,
    company: &str,
    wanted: &str,
    question: &Q,
) -> Result<Option<Q::Answer>, sqlx::Error> {
    // The transaction sees one state, also when another job replaces the rows.
    let mut transaction = pool.begin().await?;
    let found: Option<String> = sqlx::query_scalar("SELECT origin FROM companies WHERE id = ?1")
        .bind(company)
        .fetch_optional(&mut *transaction)
        .await?;
    if found.as_deref() != Some(wanted) {
        return Ok(None);
    }
    question.read(&mut transaction, company).await.map(Some)
}

/// Reports rows that this code cannot have written. They are handled like a damaged database.
fn damaged(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> sqlx::Error {
    sqlx::Error::Decode(error.into())
}

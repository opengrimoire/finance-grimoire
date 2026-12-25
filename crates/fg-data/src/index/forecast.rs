//! The forecast of the revenue. It takes a second or two, so it is made when somebody asks for it for the first
//! time, and the index keeps it until the files or the rules change.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use fg_core::figure::Figure;
use fg_core::forecast::{Forecast, NoForecast, Quarter, forecast, known, newest_quarters};
use fg_core::standard::Standardized;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteConnection;

use super::content::{Content, Files, REVENUE, pack, unpack};
use super::read::Question;
use super::{Index, IndexError, damaged};
use crate::company::CompanyError;
use crate::rules::Rules;

/// The forecast of a company, or why it has none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Outlook {
    /// There is a forecast.
    Ready(Forecast),
    /// There is none.
    None(NoForecast),
}

/// Every number of a forecast with everything that it was made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlookFigures {
    /// The next quarters, in the order of [`Forecast::ahead`].
    pub ahead: Vec<Figure>,
    /// The forecasts of the past, in the order of [`Forecast::tests`].
    pub tests: Vec<TestFigures>,
}

/// A forecast of the past and what happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestFigures {
    /// The forecast.
    pub forecast: Figure,
    /// The number as it first became public.
    pub actual: Figure,
}

/// Asks for the stored forecast.
struct Stored;

impl Question for Stored {
    type Answer = Option<Outlook>;

    async fn read(
        &self,
        connection: &mut SqliteConnection,
        company: &str,
    ) -> sqlx::Result<Option<Outlook>> {
        let content: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT content FROM forecasts WHERE company = ?1")
                .bind(company)
                .fetch_optional(connection)
                .await?;
        content
            .map(|content| unpack(&content).map_err(damaged))
            .transpose()
    }

    fn pick(&self, _: &Content) -> Option<Outlook> {
        None
    }
}

impl Index {
    /// Returns the forecast of the revenue. The first time takes a second or two.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn forecast(&self, rules: &Arc<Rules>, company: &str) -> Result<Outlook, IndexError> {
        if let Some(outlook) = self.ask(rules, company, &Stored).await? {
            return Ok(outlook);
        }
        let _forecasting = self.forecasting.lock().await;
        // Another job can have done the same while this one waited.
        if let Some(outlook) = self.ask(rules, company, &Stored).await? {
            return Ok(outlook);
        }
        let job = |files: &Files<'_>, measure: usize| -> Result<_, IndexError> {
            let made = forecast(&known(&files.standardizer(), measure));
            let outlook = made.map_or_else(Outlook::None, Outlook::Ready);
            let packed = pack(&outlook).map_err(CompanyError::File)?;
            Ok((outlook, packed, files.origin.clone()))
        };
        let (outlook, packed, origin) = self.with_files(rules, company, job).await??;
        self.keep_forecast(company, &origin, &packed).await;
        Ok(outlook)
    }

    /// Returns a forecast with everything that explains it, or nothing if there is no such forecast.
    ///
    /// `day` is the day of the forecast: the one of [`Forecast`] for a quarter that is still ahead, or the one
    /// of a test.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn forecast_figure(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        quarter: Quarter,
        day: Date,
    ) -> Result<Option<Figure>, IndexError> {
        let Outlook::Ready(made) = self.forecast(rules, company).await? else {
            return Ok(None);
        };
        let explain = move |files: &Files<'_>, measure: usize| {
            let statements = files.standardizer().known_at(Some(day));
            let quarters = newest_quarters(&statements, measure);
            if day == made.day {
                return made.figure(quarter, &quarters);
            }
            let mut tests = made.tests.iter();
            tests
                .find(|test| (test.day, test.quarter) == (day, quarter))?
                .figure(&made.unit, &quarters)
        };
        self.with_files(rules, company, explain).await
    }

    /// Returns all numbers of a forecast with everything that explains them, or nothing without a forecast. It
    /// takes a second or two, because every past day needs the numbers that were known then.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn outlook_figures(
        &self,
        rules: &Arc<Rules>,
        company: &str,
    ) -> Result<Option<OutlookFigures>, IndexError> {
        let Outlook::Ready(made) = self.forecast(rules, company).await? else {
            return Ok(None);
        };
        let explain = move |files: &Files<'_>, measure: usize| figures_of(&made, files, measure);
        self.with_files(rules, company, explain).await
    }

    /// Returns the revenue of a quarter as it was known on a day, or nothing if it was not public.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its files are damaged.
    pub async fn revenue_on(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        quarter: Quarter,
        day: Date,
    ) -> Result<Option<Figure>, IndexError> {
        let find = move |files: &Files<'_>, measure: usize| {
            let Standardized { columns } = files.standardizer().known_at(Some(day));
            let mut columns = columns.into_iter();
            let column = columns.find(|column| Quarter::of(column) == Some(quarter))?;
            column.figures.into_iter().nth(measure)
        };
        self.with_files(rules, company, find).await
    }

    /// Reads the files of a company for a job that also needs the place of the revenue in the measures.
    async fn with_files<T: Send + 'static>(
        &self,
        rules: &Arc<Rules>,
        company: &str,
        job: impl FnOnce(&Files<'_>, usize) -> T + Send + 'static,
    ) -> Result<T, IndexError> {
        let _building = self.building.lock().await;
        let (library, rules, id) = (self.library.clone(), Arc::clone(rules), company.to_owned());
        let work = move || {
            // Rules without the measure know no quarter of it, so there is no forecast.
            let measure = rules.measures.position(REVENUE).unwrap_or(usize::MAX);
            Ok(job(&Files::read(&library, &rules, &id)?, measure))
        };
        tokio::task::spawn_blocking(work).await?
    }

    /// Keeps a forecast next to the rows that were made from the same files. Without a place for it, the next
    /// question makes it again.
    async fn keep_forecast(&self, company: &str, origin: &str, packed: &[u8]) {
        let store = self.store.read().await;
        let kept = sqlx::query(
            "INSERT OR REPLACE INTO forecasts (company, content) \
             SELECT id, ?3 FROM companies WHERE id = ?1 AND origin = ?2",
        )
        .bind(company)
        .bind(origin)
        .bind(packed)
        .execute(&store.pool)
        .await;
        if let Err(error) = kept {
            eprintln!("the forecast of {company} is not in the index: {error}");
        }
    }
}

/// Goes through the days of a forecast once, because the numbers of a day take most of the time.
fn figures_of(made: &Forecast, files: &Files<'_>, measure: usize) -> Option<OutlookFigures> {
    let standardizer = files.standardizer();
    let days: BTreeSet<Date> = made
        .tests
        .iter()
        .flat_map(|test| [test.day, test.published])
        .chain([made.day])
        .collect();
    let mut ahead = Vec::new();
    let mut forecasts = HashMap::new();
    let mut actuals = HashMap::new();
    for day in days {
        let statements = standardizer.known_at(Some(day));
        let quarters = newest_quarters(&statements, measure);
        if day == made.day {
            let figures = made.ahead.iter();
            ahead = figures
                .map(|one| made.figure(one.quarter, &quarters))
                .collect::<Option<_>>()?;
        }
        for (place, test) in made.tests.iter().enumerate() {
            if test.day == day {
                forecasts.insert(place, test.figure(&made.unit, &quarters)?);
            }
            if test.published == day {
                let mut quarters = quarters.iter();
                let (_, actual) = quarters.find(|(quarter, _)| *quarter == test.quarter)?;
                actuals.insert(place, (*actual).clone());
            }
        }
    }
    let tests = (0..made.tests.len()).map(|place| {
        Some(TestFigures {
            forecast: forecasts.remove(&place)?,
            actual: actuals.remove(&place)?,
        })
    });
    let tests = tests.collect::<Option<_>>()?;
    Some(OutlookFigures { ahead, tests })
}

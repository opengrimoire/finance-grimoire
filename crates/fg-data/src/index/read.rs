//! Questions that the index answers with the rows of one company.

use std::collections::BTreeMap;

use fg_core::figure::{Figure, Shown};
use fg_core::period::Period;
use fg_core::standard::Span;
use jiff::civil::Date;
use serde::Serialize;
use sqlx::sqlite::SqliteConnection;

use super::cell::CellRow;
use super::content::unpack;
use super::damaged;

/// A period of the standardized statements.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Heading {
    /// Fiscal year, named after the calendar year in which it ends.
    pub year: i16,
    /// What part of the year it is.
    pub span: Span,
    /// The days that it covers.
    pub period: Period,
    /// Day on which the first report of the period became public, if that report is here.
    pub published: Option<Date>,
}

/// One measure in all periods.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MeasureRow {
    /// Its identifier.
    pub measure: String,
    /// One cell for each period.
    pub cells: Vec<Shown>,
}

/// A calculation with numbers of two filings, when no period proves that they have the same basis.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AssumedBasis {
    /// Identifier of the measure.
    pub measure: String,
    /// Fiscal year.
    pub year: i16,
    /// Quarter in which the period ends.
    pub quarter: u8,
    /// The period covers the 12 months until the end of the quarter, and not only the quarter.
    pub twelve_months: bool,
    /// Accession numbers of the two filings.
    pub filings: [String; 2],
}

/// A standardized statement of a company in all periods.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StandardStatement {
    /// The periods, from the oldest to the newest.
    pub columns: Vec<Heading>,
    /// The measures, in the order of the rules.
    pub rows: Vec<MeasureRow>,
    /// Calculations of these measures that no other number proves.
    pub assumptions: Vec<AssumedBasis>,
}

/// Reads something from the rows of one company.
pub(super) trait Question: Sync {
    type Answer: Send;

    fn read(
        &self,
        connection: &mut SqliteConnection,
        company: &str,
    ) -> impl Future<Output = sqlx::Result<Self::Answer>> + Send;
}

/// Asks for the rows of some measures.
pub(super) struct Rows(pub Vec<String>);

impl Question for Rows {
    type Answer = StandardStatement;

    async fn read(
        &self,
        connection: &mut SqliteConnection,
        company: &str,
    ) -> sqlx::Result<StandardStatement> {
        read_statement(connection, company, &self.0).await
    }
}

/// Asks for the complete figures of a period.
pub(super) struct Figures(pub i16, pub Span);

impl Question for Figures {
    type Answer = Option<Vec<Figure>>;

    async fn read(
        &self,
        connection: &mut SqliteConnection,
        company: &str,
    ) -> sqlx::Result<Option<Vec<Figure>>> {
        read_figures(connection, company, self.0, self.1).await
    }
}

/// Asks for nothing, so only the rows must be there.
pub(super) struct Presence;

impl Question for Presence {
    type Answer = ();

    async fn read(&self, _: &mut SqliteConnection, _: &str) -> sqlx::Result<()> {
        Ok(())
    }
}

/// A row of the table `columns`.
#[derive(sqlx::FromRow)]
struct ColumnRow {
    year: i16,
    span: String,
    period_start: Option<String>,
    period_end: String,
    published: Option<String>,
}

impl ColumnRow {
    fn read(self) -> sqlx::Result<Heading> {
        let day = |text: String| text.parse::<Date>().map_err(damaged);
        Ok(Heading {
            year: self.year,
            span: serde_json::from_str(&self.span).map_err(damaged)?,
            period: Period {
                start: self.period_start.map(day).transpose()?,
                end: day(self.period_end)?,
            },
            published: self.published.map(day).transpose()?,
        })
    }
}

async fn read_statement(
    connection: &mut SqliteConnection,
    company: &str,
    measures: &[String],
) -> sqlx::Result<StandardStatement> {
    let names = serde_json::json!(measures).to_string();
    let columns: Vec<ColumnRow> = sqlx::query_as(
        "SELECT year, span, period_start, period_end, published FROM columns \
         WHERE company = ?1 ORDER BY position",
    )
    .bind(company)
    .fetch_all(&mut *connection)
    .await?;
    let columns = columns
        .into_iter()
        .map(ColumnRow::read)
        .collect::<sqlx::Result<Vec<_>>>()?;
    let cells: Vec<CellRow> = sqlx::query_as(
        "SELECT measure, position, state, reason, value, scale, long_value, unit FROM cells \
         WHERE company = ?1 AND measure IN (SELECT value FROM json_each(?2)) \
         ORDER BY measure, position",
    )
    .bind(company)
    .bind(&names)
    .fetch_all(&mut *connection)
    .await?;
    let mut rows: BTreeMap<String, Vec<Shown>> = BTreeMap::new();
    for cell in cells {
        let (measure, shown) = cell.read()?;
        rows.entry(measure).or_default().push(shown);
    }
    let rows = measures
        .iter()
        .map(|measure| {
            let cells = rows.remove(measure).unwrap_or_default();
            if cells.len() == columns.len() {
                Ok(MeasureRow {
                    measure: measure.clone(),
                    cells,
                })
            } else {
                Err(damaged(format!("{measure} has {} cells", cells.len())))
            }
        })
        .collect::<sqlx::Result<Vec<_>>>()?;
    let assumptions: Vec<(String, i16, u8, bool, String, String)> = sqlx::query_as(
        "SELECT measure, year, quarter, twelve_months, one, other FROM assumptions \
         WHERE company = ?1 AND measure IN (SELECT value FROM json_each(?2)) \
         ORDER BY measure, year, quarter, twelve_months",
    )
    .bind(company)
    .bind(&names)
    .fetch_all(&mut *connection)
    .await?;
    let assumptions = assumptions
        .into_iter()
        .map(
            |(measure, year, quarter, twelve_months, one, other)| AssumedBasis {
                measure,
                year,
                quarter,
                twelve_months,
                filings: [one, other],
            },
        )
        .collect();
    Ok(StandardStatement {
        columns,
        rows,
        assumptions,
    })
}

async fn read_figures(
    connection: &mut SqliteConnection,
    company: &str,
    year: i16,
    span: Span,
) -> sqlx::Result<Option<Vec<Figure>>> {
    let content: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT content FROM columns JOIN figures USING (company, position) \
         WHERE company = ?1 AND year = ?2 AND span = ?3",
    )
    .bind(company)
    .bind(year)
    .bind(serde_json::to_string(&span).map_err(damaged)?)
    .fetch_optional(connection)
    .await?;
    content
        .map(|content| unpack(&content).map_err(damaged))
        .transpose()
}

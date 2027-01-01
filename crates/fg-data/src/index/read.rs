//! Questions that the index answers with the rows of one company.

use std::collections::BTreeMap;

use fg_core::fact::Statement;
use fg_core::figure::{Figure, Shown};
use fg_core::market::Market;
use fg_core::period::Period;
use fg_core::reported::ReportedStatement;
use fg_core::standard::{Column, Periods, Span};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteConnection;

use super::cell::CellRow;
use super::content::{Content, unpack};
use super::damaged;

/// A period of the standardized statements.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

impl Heading {
    pub(super) fn of(column: &Column) -> Self {
        Self {
            year: column.year,
            span: column.span,
            period: column.period,
            published: column.published,
        }
    }
}

/// One measure or ratio in all periods.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MeasureRow {
    /// Its identifier.
    pub measure: String,
    /// One cell for each period.
    pub cells: Vec<Shown>,
}

/// A standardized statement of a company in all periods of one kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StandardStatement {
    /// The periods, from the oldest to the newest.
    pub columns: Vec<Heading>,
    /// The measures or ratios, in the order of the rules.
    pub rows: Vec<MeasureRow>,
}

/// What the list of companies shows of one company.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// The newest quarter.
    pub last: Heading,
    /// Accounting standard of the newest filing, for example `ifrs`. Numbers of two standards are not
    /// directly comparable.
    pub standard: String,
    /// Revenue of the newest 12 months.
    pub revenue: Figure,
    /// Its change since the 12 months of a year before, if the company has them.
    pub change: Option<Figure>,
}

/// Something to know about one company. The index and a new calculation have the same answer.
pub(super) trait Question: Sync {
    type Answer: Send;

    fn read(
        &self,
        connection: &mut SqliteConnection,
        company: &str,
    ) -> impl Future<Output = sqlx::Result<Self::Answer>> + Send;

    /// Answers without the index.
    fn pick(&self, content: &Content) -> Self::Answer;
}

/// Asks for the rows of some measures or ratios.
pub(super) struct Rows(pub Vec<String>, pub Periods);

impl Question for Rows {
    type Answer = StandardStatement;

    async fn read(
        &self,
        connection: &mut SqliteConnection,
        company: &str,
    ) -> sqlx::Result<StandardStatement> {
        read_statement(connection, company, &self.0, self.1).await
    }

    fn pick(&self, content: &Content) -> StandardStatement {
        let chosen: Vec<(usize, &Column)> = content
            .columns
            .iter()
            .enumerate()
            .filter(|(_, column)| self.1.has(column.span))
            .collect();
        let rows = self.0.iter().map(|id| MeasureRow {
            measure: id.clone(),
            cells: chosen
                .iter()
                .filter_map(|(place, _)| content.shown(id, *place))
                .collect(),
        });
        StandardStatement {
            rows: rows.collect(),
            columns: chosen
                .iter()
                .map(|(_, column)| Heading::of(column))
                .collect(),
        }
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

    fn pick(&self, content: &Content) -> Option<Vec<Figure>> {
        let mut columns = content.columns.iter();
        columns
            .find(|column| (column.year, column.span) == (self.0, self.1))
            .map(|column| column.figures.clone())
    }
}

/// Asks for a statement of a filing in the words of the company. Without a filing, it is the newest one that
/// has the statement.
pub(super) struct AsReported<'a>(pub Statement, pub Option<&'a str>);

impl Question for AsReported<'_> {
    type Answer = Option<ReportedStatement>;

    async fn read(
        &self,
        connection: &mut SqliteConnection,
        company: &str,
    ) -> sqlx::Result<Option<ReportedStatement>> {
        let content: Option<Vec<u8>> = sqlx::query_scalar(
            "SELECT content FROM reported \
             WHERE company = ?1 AND statement = ?2 AND accession = coalesce(?3, accession) \
             ORDER BY filed DESC, accession DESC LIMIT 1",
        )
        .bind(company)
        .bind(self.0.name())
        .bind(self.1)
        .fetch_optional(connection)
        .await?;
        content
            .map(|content| unpack(&content).map_err(damaged))
            .transpose()
    }

    fn pick(&self, content: &Content) -> Option<ReportedStatement> {
        content
            .reported
            .iter()
            .filter(|(name, _)| *name == self.0)
            .map(|(_, statement)| statement)
            .find(|statement| {
                self.1
                    .is_none_or(|wanted| statement.filing.accession == wanted)
            })
            .cloned()
    }
}

/// Asks for the summary of the company.
pub(super) struct InShort;

impl Question for InShort {
    type Answer = Option<Summary>;

    async fn read(
        &self,
        connection: &mut SqliteConnection,
        company: &str,
    ) -> sqlx::Result<Option<Summary>> {
        let summary: Option<String> =
            sqlx::query_scalar("SELECT summary FROM companies WHERE id = ?1")
                .bind(company)
                .fetch_one(connection)
                .await?;
        summary
            .map(|text| serde_json::from_str(&text).map_err(damaged))
            .transpose()
    }

    fn pick(&self, content: &Content) -> Option<Summary> {
        content.summary()
    }
}

/// Asks for the shares and prices of the company.
pub(super) struct Prices;

impl Question for Prices {
    type Answer = Market;

    async fn read(&self, connection: &mut SqliteConnection, company: &str) -> sqlx::Result<Market> {
        read_market(connection, company).await
    }

    fn pick(&self, content: &Content) -> Market {
        content.market.clone()
    }
}

/// Asks for nothing, so only the rows must be there.
pub(super) struct Presence;

impl Question for Presence {
    type Answer = ();

    async fn read(&self, _: &mut SqliteConnection, _: &str) -> sqlx::Result<()> {
        Ok(())
    }

    fn pick(&self, _: &Content) {}
}

/// A row of the table `columns`.
#[derive(sqlx::FromRow)]
struct ColumnRow {
    position: i64,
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

/// Reads the shares and prices of a company.
pub(super) async fn read_market(
    connection: &mut SqliteConnection,
    company: &str,
) -> sqlx::Result<Market> {
    let content: Vec<u8> = sqlx::query_scalar("SELECT market FROM companies WHERE id = ?1")
        .bind(company)
        .fetch_one(connection)
        .await?;
    unpack(&content).map_err(damaged)
}

/// Reads all periods of a company with their positions, from the oldest to the newest.
pub(super) async fn read_columns(
    connection: &mut SqliteConnection,
    company: &str,
) -> sqlx::Result<Vec<(i64, Heading)>> {
    let columns: Vec<ColumnRow> = sqlx::query_as(
        "SELECT position, year, span, period_start, period_end, published FROM columns \
         WHERE company = ?1 ORDER BY position",
    )
    .bind(company)
    .fetch_all(connection)
    .await?;
    columns
        .into_iter()
        .map(|row| Ok((row.position, row.read()?)))
        .collect()
}

async fn read_statement(
    connection: &mut SqliteConnection,
    company: &str,
    measures: &[String],
    periods: Periods,
) -> sqlx::Result<StandardStatement> {
    let names = serde_json::json!(measures).to_string();
    let (positions, columns): (Vec<i64>, Vec<Heading>) = read_columns(connection, company)
        .await?
        .into_iter()
        .filter(|(_, heading)| periods.has(heading.span))
        .unzip();
    let cells: Vec<CellRow> = sqlx::query_as(
        "SELECT measure, position, state, reason, value, scale, long_value, unit, restated FROM cells \
         WHERE company = ?1 AND measure IN (SELECT value FROM json_each(?2)) \
         AND position IN (SELECT value FROM json_each(?3)) ORDER BY measure, position",
    )
    .bind(company)
    .bind(&names)
    .bind(serde_json::json!(positions).to_string())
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
    Ok(StandardStatement { columns, rows })
}

/// Reads the complete figures of a period.
pub(super) async fn read_figures(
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

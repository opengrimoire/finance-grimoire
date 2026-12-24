//! Everything that the index stores of one company.

use std::io;

use fg_core::calendar::Calendar;
use fg_core::figure::{Figure, Shown};
use fg_core::standard::{Column, Standardized, Standardizer};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

use super::cell::CellRow;
use super::{INDEX_VERSION, IndexError, damaged};
use crate::batch::FileKind;
use crate::company::{Company, CompanyError};
use crate::hash::sha256;
use crate::library::Library;
use crate::rules::Rules;

/// Level of zstd. A higher one takes much longer and saves little.
const COMPRESSION: i32 = 3;
/// Rows of one statement of SQL. SQLite accepts 32,766 values, and a cell has nine.
const ROWS_AT_ONCE: usize = 2_000;

/// Says what the rows of a company are made from. Other files, rules or code give another text.
pub fn origin(company: &Company, rules: &Rules) -> String {
    let files: Vec<&str> = company
        .batches()
        .iter()
        .flat_map(|batch| &batch.files)
        .map(|file| file.sha256.as_str())
        .collect();
    let app = env!("CARGO_PKG_VERSION");
    sha256(format!("{INDEX_VERSION} {app} {} {}", rules.hash, files.join(" ")).as_bytes())
}

/// The standardized statements of a company, ready to be stored.
#[derive(Debug)]
pub struct Content {
    /// What they are made from.
    pub origin: String,
    measures: Vec<String>,
    result: Standardized,
    figures: Vec<Vec<u8>>,
}

impl Content {
    /// Reads the files of a company and applies the rules. It takes up to a second.
    pub fn calculate(library: &Library, rules: &Rules, id: &str) -> Result<Self, IndexError> {
        let calendar = rules
            .companies
            .companies
            .iter()
            .find(|company| company.id == id)
            .map(|company| Calendar {
                year_end_month: company.fiscal_year_end_month,
            })
            .ok_or_else(|| IndexError::Unlisted(id.to_owned()))?;
        let (origin, facts, lines) = library.read(id, |company| {
            for kind in [FileKind::Facts, FileKind::Lines] {
                if !company.is_right(kind).map_err(CompanyError::File)? {
                    return Err(IndexError::Damaged(id.to_owned()));
                }
            }
            Ok((origin(company, rules), company.facts()?, company.lines()?))
        })??;
        let result =
            Standardizer::new(&rules.measures, &rules.splits, id, calendar, &facts, &lines)
                .known_at(None);
        let figures = result
            .columns
            .iter()
            .map(|column| pack(&column.figures))
            .collect::<io::Result<_>>()
            .map_err(CompanyError::File)?;
        let measures = rules.measures.measures.iter();
        Ok(Self {
            origin,
            measures: measures.map(|measure| measure.id.clone()).collect(),
            result,
            figures,
        })
    }

    /// Replaces the rows of the company in one step.
    pub async fn store(&self, pool: &SqlitePool, company: &str) -> sqlx::Result<()> {
        let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("DELETE FROM companies WHERE id = ?1")
            .bind(company)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("INSERT INTO companies (id, origin) VALUES (?1, ?2)")
            .bind(company)
            .bind(&self.origin)
            .execute(&mut *transaction)
            .await?;
        for mut insert in self.inserts(company)? {
            insert.build().execute(&mut *transaction).await?;
        }
        transaction.commit().await
    }

    fn inserts(&self, company: &str) -> sqlx::Result<Vec<QueryBuilder<Sqlite>>> {
        let columns: Vec<(i64, &Column)> = (0..).zip(&self.result.columns).collect();
        let mut inserts = Vec::new();

        let spans = columns
            .iter()
            .map(|(_, column)| serde_json::to_string(&column.span).map_err(damaged))
            .collect::<sqlx::Result<Vec<_>>>()?;
        let headings: Vec<_> = columns.iter().zip(spans).collect();
        inserts.extend(rows_of(
            "INSERT INTO columns \
             (company, position, year, span, period_start, period_end, published) ",
            &headings,
            |mut row, ((position, column), span)| {
                row.push_bind(company.to_owned())
                    .push_bind(*position)
                    .push_bind(column.year)
                    .push_bind(span.clone())
                    .push_bind(column.period.start.map(|day| day.to_string()))
                    .push_bind(column.period.end.to_string())
                    .push_bind(column.published.map(|day| day.to_string()));
            },
        ));

        let mut cells = Vec::new();
        for (position, column) in &columns {
            for (measure, figure) in self.measures.iter().zip(&column.figures) {
                cells.push(CellRow::new(measure, *position, &Shown::from(figure))?);
            }
        }
        // The order of the key makes a smaller table in less time.
        cells.sort_by(|a, b| (&a.measure, a.position).cmp(&(&b.measure, b.position)));
        inserts.extend(rows_of(
            "INSERT INTO cells \
             (company, measure, position, state, reason, value, scale, long_value, unit) ",
            &cells,
            |mut row, cell| {
                row.push_bind(company.to_owned())
                    .push_bind(cell.measure.clone())
                    .push_bind(cell.position)
                    .push_bind(cell.state.clone())
                    .push_bind(cell.reason.clone())
                    .push_bind(cell.number.value)
                    .push_bind(cell.number.scale)
                    .push_bind(cell.number.long_value.clone())
                    .push_bind(cell.unit.clone());
            },
        ));

        let figures: Vec<_> = (0_i64..).zip(&self.figures).collect();
        inserts.extend(rows_of(
            "INSERT INTO figures (company, position, content) ",
            &figures,
            |mut row, (position, content)| {
                row.push_bind(company.to_owned())
                    .push_bind(*position)
                    .push_bind((*content).clone());
            },
        ));

        let assumptions: Vec<_> = self.result.assumptions.iter().collect();
        inserts.extend(rows_of(
            "INSERT INTO assumptions \
             (company, measure, year, quarter, twelve_months, one, other) ",
            &assumptions,
            |mut row, assumption| {
                let [one, other] = assumption.filings.clone();
                row.push_bind(company.to_owned())
                    .push_bind(self.measures[assumption.measure].clone())
                    .push_bind(assumption.year)
                    .push_bind(assumption.quarter)
                    .push_bind(assumption.twelve_months)
                    .push_bind(one)
                    .push_bind(other);
            },
        ));
        Ok(inserts)
    }
}

/// Makes as few statements of SQL as possible, because each one has its cost.
fn rows_of<T>(
    start: &'static str,
    rows: &[T],
    mut bind: impl FnMut(sqlx::query_builder::Separated<'_, Sqlite, &'static str>, &T),
) -> Vec<QueryBuilder<Sqlite>> {
    rows.chunks(ROWS_AT_ONCE)
        .map(|rows| {
            let mut insert = QueryBuilder::new(start);
            insert.push_values(rows, &mut bind);
            insert
        })
        .collect()
}

fn pack(figures: &[Figure]) -> io::Result<Vec<u8>> {
    zstd::encode_all(serde_json::to_vec(figures)?.as_slice(), COMPRESSION)
}

/// Reads the figures of one period again.
pub fn unpack(content: &[u8]) -> io::Result<Vec<Figure>> {
    Ok(serde_json::from_reader(io::BufReader::new(
        zstd::Decoder::new(content)?,
    ))?)
}

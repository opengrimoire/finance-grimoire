//! Everything that the index stores of one company.

use std::io;

use fg_core::calculate::change;
use fg_core::calendar::Calendar;
use fg_core::fact::{Fact, Line, Statement};
use fg_core::figure::Shown;
use fg_core::market::{Market, Price};
use fg_core::ratios::{RATIOS, Statements};
use fg_core::reported::{ReportedStatement, reported_statements};
use fg_core::standard::{Column, Periods, Standardized, Standardizer};
use jiff::civil::Date;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

use super::cell::CellRow;
use super::read::{Heading, Summary};
use super::{INDEX_VERSION, IndexError, damaged};
use crate::batch::FileKind;
use crate::company::{Company, CompanyError};
use crate::hash::sha256;
use crate::library::Library;
use crate::rules::{Company as ListedCompany, Rules};

/// Level of zstd. A higher one takes much longer and saves little.
const COMPRESSION: i32 = 3;
/// Rows of one statement of SQL. SQLite accepts 32,766 values, and a cell has ten.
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

/// Measure that the list of companies and the forecast show.
pub const REVENUE: &str = "revenue";

/// The statements of a company, ready to be stored.
#[derive(Debug)]
pub struct Content {
    /// What they are made from.
    pub origin: String,
    /// Accounting standard of the newest filing, for example `ifrs`. A company without filings has none.
    pub standard: Option<String>,
    pub measures: Vec<String>,
    pub columns: Vec<Column>,
    /// What a table shows of the ratios in each column.
    ratios: Vec<Vec<Shown>>,
    /// The statements of each filing in the words of the company, with the newest filing first.
    pub reported: Vec<(Statement, ReportedStatement)>,
    /// Its shares and prices.
    pub market: Market,
}

/// The files of a company with what the rules say about it.
pub struct Files<'r> {
    pub origin: String,
    rules: &'r Rules,
    company: &'r ListedCompany,
    facts: Vec<Fact>,
    lines: Vec<Line>,
    prices: Vec<Price>,
}

impl<'r> Files<'r> {
    /// Reads the files of a company after a check that they are the installed ones.
    pub fn read(library: &Library, rules: &'r Rules, id: &str) -> Result<Self, IndexError> {
        let mut listed = rules.companies.companies.iter();
        let listed = listed
            .find(|company| company.id == id)
            .ok_or_else(|| IndexError::Unlisted(id.to_owned()))?;
        library.read(id, |company| {
            for kind in [FileKind::Facts, FileKind::Lines, FileKind::Prices] {
                if !company.is_right(kind).map_err(CompanyError::File)? {
                    return Err(IndexError::Damaged(id.to_owned()));
                }
            }
            Ok(Self {
                origin: origin(company, rules),
                rules,
                company: listed,
                facts: company.facts()?,
                lines: company.lines()?,
                prices: company.prices()?,
            })
        })?
    }

    pub fn standardizer(&self) -> Standardizer<'_> {
        let calendar = Calendar {
            year_end_month: self.company.fiscal_year_end_month,
        };
        Standardizer::new(
            &self.rules.measures,
            &self.rules.splits,
            &self.company.id,
            calendar,
            &self.facts,
            &self.lines,
        )
    }
}

/// The compressed parts of a content.
#[derive(Debug)]
pub struct Packed {
    /// The figures of each period.
    figures: Vec<Vec<u8>>,
    /// Each statement of each filing.
    reported: Vec<Vec<u8>>,
    market: Vec<u8>,
}

impl Content {
    /// Reads the files of a company and applies the rules. It takes up to a second. With a day, it uses only
    /// what was public then.
    pub fn calculate(
        library: &Library,
        rules: &Rules,
        id: &str,
        day: Option<Date>,
    ) -> Result<Self, IndexError> {
        let files = Files::read(library, rules, id)?;
        let Standardized { columns } = files.standardizer().known_at(day);
        let Files {
            origin,
            company,
            facts,
            lines,
            prices,
            ..
        } = files;
        let measures: Vec<String> = rules
            .measures
            .measures
            .iter()
            .map(|measure| measure.id.clone())
            .collect();
        let standard = facts
            .iter()
            .filter(|fact| day.is_none_or(|day| fact.filing.filed <= day))
            .max_by_key(|fact| fact.filing.filed)
            .map(|fact| fact.standard.clone());
        let market = Market::new(&rules.splits, id, &company.shares, &facts, &prices);
        let statements = Statements {
            measures: &measures,
            columns: &columns,
            market: &market,
        };
        let ratios = columns.iter().map(|column| {
            let figures = statements.ratios(RATIOS, column.year, column.span);
            let figures = figures.unwrap_or_default();
            figures.iter().map(Shown::from).collect()
        });
        Ok(Self {
            origin,
            standard,
            ratios: ratios.collect(),
            measures,
            columns,
            reported: reported_statements(&rules.splits, id, &facts, &lines),
            market,
        })
    }

    /// Returns what a table shows for a measure or a ratio in a column.
    pub fn shown(&self, id: &str, column: usize) -> Option<Shown> {
        if let Some(place) = self.measures.iter().position(|one| one == id) {
            let figure = self.columns.get(column)?.figures.get(place)?;
            return Some(Shown::from(figure));
        }
        let place = RATIOS.iter().position(|ratio| ratio.id == id)?;
        self.ratios.get(column)?.get(place).cloned()
    }

    /// Returns what the list of companies shows: the newest quarter, and the revenue of the newest 12 months
    /// with its change in a year.
    pub fn summary(&self) -> Option<Summary> {
        let of = |periods: Periods| {
            self.columns
                .iter()
                .rev()
                .find(move |one| periods.has(one.span))
        };
        let place = self.measures.iter().position(|id| id == REVENUE)?;
        let year = of(Periods::LastTwelveMonths)?;
        let before = self
            .columns
            .iter()
            .find(|one| (one.year, one.span) == (year.year - 1, year.span));
        let revenue = year.figures[place].clone();
        Some(Summary {
            last: Heading::of(of(Periods::Quarters)?),
            standard: self.standard.clone()?,
            change: before.map(|before| change(revenue.clone(), before.figures[place].clone())),
            revenue,
        })
    }

    /// Compresses the large parts, as the index stores them. It takes a part of a second.
    pub fn pack(&self) -> io::Result<Packed> {
        let figures = self.columns.iter().map(|column| pack(&column.figures));
        let reported = self.reported.iter().map(|(_, statement)| pack(statement));
        Ok(Packed {
            figures: figures.collect::<io::Result<_>>()?,
            reported: reported.collect::<io::Result<_>>()?,
            market: pack(&self.market)?,
        })
    }

    /// Replaces the rows of the company in one step.
    pub async fn store(
        &self,
        pool: &SqlitePool,
        company: &str,
        packed: &Packed,
    ) -> sqlx::Result<()> {
        let summary = self
            .summary()
            .map(|summary| serde_json::to_string(&summary));
        let summary = summary.transpose().map_err(damaged)?;
        let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("DELETE FROM companies WHERE id = ?1")
            .bind(company)
            .execute(&mut *transaction)
            .await?;
        sqlx::query("INSERT INTO companies (id, origin, summary, market) VALUES (?1, ?2, ?3, ?4)")
            .bind(company)
            .bind(&self.origin)
            .bind(summary)
            .bind(&packed.market)
            .execute(&mut *transaction)
            .await?;
        for mut insert in self.inserts(company, packed)? {
            insert.build().execute(&mut *transaction).await?;
        }
        transaction.commit().await
    }

    fn inserts(&self, company: &str, packed: &Packed) -> sqlx::Result<Vec<QueryBuilder<Sqlite>>> {
        let columns: Vec<(i64, &Column)> = (0..).zip(&self.columns).collect();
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
        for ((position, _), cells_of_column) in columns.iter().zip(&self.ratios) {
            for (ratio, shown) in RATIOS.iter().zip(cells_of_column) {
                cells.push(CellRow::new(ratio.id, *position, shown)?);
            }
        }
        // The order of the key makes a smaller table in less time.
        cells.sort_by(|a, b| (&a.measure, a.position).cmp(&(&b.measure, b.position)));
        inserts.extend(rows_of(
            "INSERT INTO cells \
             (company, measure, position, state, reason, value, scale, long_value, unit, restated) ",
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
                    .push_bind(cell.unit.clone())
                    .push_bind(cell.restated);
            },
        ));

        let figures: Vec<_> = (0_i64..).zip(&packed.figures).collect();
        inserts.extend(rows_of(
            "INSERT INTO figures (company, position, content) ",
            &figures,
            |mut row, (position, content)| {
                row.push_bind(company.to_owned())
                    .push_bind(*position)
                    .push_bind((*content).clone());
            },
        ));

        let reported: Vec<_> = self.reported.iter().zip(&packed.reported).collect();
        inserts.extend(rows_of(
            "INSERT INTO reported (company, accession, statement, filed, content) ",
            &reported,
            |mut row, ((name, statement), content)| {
                row.push_bind(company.to_owned())
                    .push_bind(statement.filing.accession.clone())
                    .push_bind(name.name())
                    .push_bind(statement.filing.filed.to_string())
                    .push_bind((*content).clone());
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

/// Compresses a part.
pub fn pack(part: &impl Serialize) -> io::Result<Vec<u8>> {
    zstd::encode_all(serde_json::to_vec(part)?.as_slice(), COMPRESSION)
}

/// Reads a compressed part again.
pub fn unpack<T: DeserializeOwned>(content: &[u8]) -> io::Result<T> {
    Ok(serde_json::from_reader(io::BufReader::new(
        zstd::Decoder::new(content)?,
    ))?)
}

//! The ratios of a company. The index has what a table shows, and a figure with its inputs is calculated from
//! the few periods that it needs.

use fg_core::figure::{Figure, Shown};
use fg_core::market::{Market, Quote};
use fg_core::ratios::{RATIOS, Ratio, Statements, Table, columns_of};
use fg_core::standard::{Column, Periods, Span};
use jiff::civil::Date;
use serde::Serialize;
use sqlx::sqlite::SqliteConnection;

use super::content::Content;
use super::read::{
    Heading, Question, Rows, StandardStatement, read_columns, read_figures, read_market,
};
use crate::rules::Rules;

/// Lists the ratios of a table.
pub(super) fn of_table(table: Table) -> impl Iterator<Item = &'static Ratio> {
    RATIOS.iter().filter(move |ratio| ratio.table == table)
}

/// The ratios with the price of the shares.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Valuation {
    /// One column for each period, with the price of its time.
    pub statement: StandardStatement,
    /// Day of the price of each column. A column without a price has none.
    pub days: Vec<Option<Date>>,
    /// The newest 12 months with the price that counts now. A company without 12 months has none.
    pub now: Option<Now>,
}

/// The column with the price that counts now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Now {
    /// The 12 months of its amounts.
    pub heading: Heading,
    /// Day of its price, if there is one.
    pub day: Option<Date>,
    /// The user typed the price.
    pub typed: bool,
    /// One cell for each row of the statement.
    pub cells: Vec<Shown>,
}

/// The periods and prices that the ratios of one column need.
#[derive(Debug)]
pub(super) struct Ground {
    columns: Vec<Column>,
    market: Market,
}

impl Ground {
    /// Calculates a ratio of a column with the price of its time.
    pub fn figure(&self, rules: &Rules, ratio: &Ratio, year: i16, span: Span) -> Option<Figure> {
        let measures = names(rules);
        let figures = self.statements(&measures).ratios([ratio], year, span)?;
        figures.into_iter().next()
    }

    /// Calculates a ratio with the price that counts now.
    pub fn figure_now(&self, rules: &Rules, ratio: &Ratio, typed: Option<Quote>) -> Option<Figure> {
        let measures = names(rules);
        let figures = self.statements(&measures).ratios_now([ratio], typed)?;
        figures.into_iter().next()
    }

    /// Adds the days of the prices and the column of now to a table.
    pub fn valuation(
        &self,
        rules: &Rules,
        statement: StandardStatement,
        typed: Option<Quote>,
    ) -> Valuation {
        let measures = names(rules);
        let quote = self.market.current(typed.clone());
        let figures = self
            .statements(&measures)
            .ratios_now(of_table(Table::Valuation), typed.clone());
        let now = figures
            .zip(self.columns.last())
            .map(|(figures, newest)| Now {
                heading: Heading::of(newest),
                day: quote.as_ref().map(Quote::day),
                typed: quote.is_some() && quote == typed,
                cells: figures.iter().map(Shown::from).collect(),
            });
        let day = |heading: &Heading| Some(self.market.quote_since(heading.published?)?.day());
        Valuation {
            days: statement.columns.iter().map(day).collect(),
            statement,
            now,
        }
    }

    fn statements<'a>(&'a self, measures: &'a [String]) -> Statements<'a> {
        Statements {
            measures,
            columns: &self.columns,
            market: &self.market,
        }
    }
}

fn names(rules: &Rules) -> Vec<String> {
    let measures = rules.measures.measures.iter();
    measures.map(|measure| measure.id.clone()).collect()
}

/// Asks for what the ratios of a column need. Without a column, it is the one with the newest 12 months. The
/// columns are in the order of time.
pub(super) struct GroundOf(pub Option<(i16, Span)>);

impl GroundOf {
    /// Names the columns, with the oldest first.
    fn wanted(&self, mut all: impl DoubleEndedIterator<Item = (i16, Span)>) -> Vec<(i16, Span)> {
        let chosen = self
            .0
            .or_else(|| all.rfind(|(_, span)| span.whole_year() == *span));
        let mut wanted = chosen.map_or(Vec::new(), |(year, span)| columns_of(year, span).to_vec());
        wanted.reverse();
        // A year is its own 12 months.
        wanted.dedup();
        wanted
    }
}

impl Question for GroundOf {
    type Answer = Ground;

    async fn read(&self, connection: &mut SqliteConnection, company: &str) -> sqlx::Result<Ground> {
        let headings = read_columns(connection, company).await?;
        let all = headings.iter().map(|(_, one)| (one.year, one.span));
        let mut columns = Vec::new();
        for (year, span) in self.wanted(all) {
            let heading = headings
                .iter()
                .map(|(_, heading)| heading)
                .find(|one| (one.year, one.span) == (year, span));
            let figures = read_figures(connection, company, year, span).await?;
            if let (Some(heading), Some(figures)) = (heading, figures) {
                columns.push(Column {
                    year,
                    span,
                    period: heading.period,
                    published: heading.published,
                    figures,
                });
            }
        }
        Ok(Ground {
            columns,
            market: read_market(connection, company).await?,
        })
    }

    fn pick(&self, content: &Content) -> Ground {
        let all = content.columns.iter().map(|one| (one.year, one.span));
        let wanted = self.wanted(all);
        let columns = content.columns.iter();
        Ground {
            columns: columns
                .filter(|one| wanted.contains(&(one.year, one.span)))
                .cloned()
                .collect(),
            market: content.market.clone(),
        }
    }
}

/// Asks for the cells of a table of ratios.
pub(super) fn rows(table: Table, periods: Periods) -> Rows {
    Rows(
        of_table(table).map(|ratio| ratio.id.to_owned()).collect(),
        periods,
    )
}

//! The ratios of a company. The index has what a table shows, and a figure with its inputs is calculated from
//! the few periods that it needs.

use std::collections::HashSet;

use fg_core::figure::{Figure, Shown};
use fg_core::market::{Market, Quote};
use fg_core::ratios::{RATIOS, Ratio, Statements, Table, columns_of};
use fg_core::standard::{Column, Periods, Span};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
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

/// Leads to one number of the statements or the ratios.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize)]
pub struct NumberKey {
    /// Fiscal year.
    pub year: i16,
    /// The part of the year, or 12 months.
    pub span: Span,
    /// The measure or the ratio.
    pub measure: String,
}

/// The periods and prices that the ratios of some columns need.
#[derive(Debug)]
pub(super) struct Ground {
    columns: Vec<Column>,
    market: Market,
}

impl Ground {
    /// Finds numbers of the columns, and calculates the ratios with the price of the time of their column.
    pub fn figures(&self, rules: &Rules, wanted: &[NumberKey]) -> Vec<Option<Figure>> {
        let measures = names(rules);
        let statements = self.statements(&measures);
        let find = |NumberKey {
                        year,
                        span,
                        measure,
                    }: &NumberKey| {
            if let Some(ratio) = Ratio::find(measure) {
                let figures = statements.ratios([ratio], *year, *span)?;
                return figures.into_iter().next();
            }
            let place = measures.iter().position(|one| one == measure)?;
            let mut columns = self.columns.iter();
            let column = columns.find(|one| (one.year, one.span) == (*year, *span))?;
            column.figures.get(place).cloned()
        };
        wanted.iter().map(find).collect()
    }

    /// Calculates ratios with the price that counts now.
    pub fn figures_now(
        &self,
        rules: &Rules,
        ratios: &[String],
        typed: Option<&Quote>,
    ) -> Vec<Option<Figure>> {
        let measures = names(rules);
        let statements = self.statements(&measures);
        let find = |ratio: &String| {
            let figures = statements.ratios_now([Ratio::find(ratio)?], typed.cloned())?;
            figures.into_iter().next()
        };
        ratios.iter().map(find).collect()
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

/// Asks for what the ratios of some columns need. Without a column, it is the one with the newest 12 months.
pub(super) struct GroundOf(pub Vec<(i16, Span)>);

impl GroundOf {
    /// Names the columns that are needed, of all columns in the order of time.
    fn wanted(
        &self,
        mut all: impl DoubleEndedIterator<Item = (i16, Span)>,
    ) -> HashSet<(i16, Span)> {
        let chosen = if self.0.is_empty() {
            all.rfind(|(_, span)| span.whole_year() == *span)
                .into_iter()
                .collect()
        } else {
            self.0.clone()
        };
        let chosen = chosen.into_iter();
        chosen
            .flat_map(|(year, span)| columns_of(year, span))
            .collect()
    }
}

impl Question for GroundOf {
    type Answer = Ground;

    async fn read(&self, connection: &mut SqliteConnection, company: &str) -> sqlx::Result<Ground> {
        let headings = read_columns(connection, company).await?;
        let all = headings.iter().map(|(_, one)| (one.year, one.span));
        let mut columns = Vec::new();
        let wanted = self.wanted(all);
        // The columns stay in the order of time.
        for (_, heading) in headings {
            let Heading { year, span, .. } = heading;
            if !wanted.contains(&(year, span)) {
                continue;
            }
            if let Some(figures) = read_figures(connection, company, year, span).await? {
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

//! Prints standardized statements, to check the rules of the measures against real filings.

use std::fmt::Write as _;
use std::path::Path;

use fg_core::fact::Statement;
use fg_core::figure::{Cause, Figure, Missing};
use fg_core::market::Market;
use fg_core::measures::{Kind, Measures, Quantity};
use fg_core::ratios::{self, RATIOS, Ratio, Statements};
use fg_core::standard::{Column, Span, Standardized};
use rust_decimal::Decimal;

use crate::source::{Source, SourceError};

/// Money and shares are shown in millions.
const MILLION: Decimal = Decimal::from_parts(1_000_000, 0, 0, false, 0);

/// A number of shares that changes by at least this factor from one year to the next is listed, because it can
/// be a split that the rules do not have.
const LARGE_CHANGE_OF_SHARES: Decimal = Decimal::from_parts(14, 0, 0, false, 1);

/// The standardized statements of a company, with the rules that made them.
#[derive(Debug)]
pub struct Table {
    /// The rules.
    pub measures: Measures,
    /// The result, with all filings.
    pub standardized: Standardized,
    market: Market,
    first_fiscal_year: i16,
}

impl Table {
    /// Applies the rules in a folder to one company of the pipeline.
    ///
    /// # Errors
    ///
    /// Fails if a file is missing or not valid, or if the company is unknown.
    pub fn read(rules: &Path, companies: &Path, id: &str) -> Result<Self, SourceError> {
        let source = Source::read(rules, companies, id)?;
        let standardized = source.standardizer().known_at(None);
        Ok(Self {
            measures: source.measures,
            standardized,
            market: source.market,
            first_fiscal_year: source.first_fiscal_year,
        })
    }

    /// Shows the measures of a statement, with one column for each period of the wanted kind.
    #[must_use]
    pub fn statement(&self, statement: Statement, wanted: fn(Span) -> bool) -> String {
        let columns: Vec<&Column> = self
            .standardized
            .columns
            .iter()
            .filter(|column| wanted(column.span))
            .collect();
        let mut text = format!("{:36}", "");
        for column in &columns {
            let _ = write!(text, "{:>11}", name(column));
        }
        text.push('\n');
        for (position, measure) in self.measures.measures.iter().enumerate() {
            if measure.statement != statement {
                continue;
            }
            let _ = write!(text, "{:36}", measure.id);
            for column in &columns {
                let figure = &column.figures[position];
                let _ = write!(text, "{:>11}", cell(figure, measure.quantity));
            }
            text.push('\n');
        }
        text
    }

    /// Shows the ratios of the statements or the ones with prices, with one column for each period of the wanted
    /// kind. The second kind has one column more, with the newest price.
    #[must_use]
    pub fn ratios(&self, wanted_table: ratios::Table, wanted: fn(Span) -> bool) -> String {
        let names = self.names();
        let statements = self.statements(&names);
        let ratios: Vec<&Ratio> = RATIOS
            .iter()
            .filter(|one| one.table == wanted_table)
            .collect();
        let columns = self
            .standardized
            .columns
            .iter()
            .filter(|one| wanted(one.span));
        let mut columns: Vec<(String, Vec<Figure>)> = columns
            .filter_map(|one| {
                let figures = statements.ratios(ratios.iter().copied(), one.year, one.span)?;
                Some((name(one), figures))
            })
            .collect();
        if wanted_table == ratios::Table::Valuation {
            let now = statements.ratios_now(ratios.iter().copied(), None);
            columns.extend(now.map(|figures| ("now".to_owned(), figures)));
        }
        let mut text = format!("{:36}", "");
        for (name, _) in &columns {
            let _ = write!(text, "{name:>11}");
        }
        text.push('\n');
        for (position, ratio) in ratios.iter().enumerate() {
            let _ = write!(text, "{:36}", ratio.id);
            for (_, figures) in &columns {
                let figure = &figures[position];
                let quantity = match figure.number() {
                    Some((_, unit)) if Quantity::Money.has_unit(unit) => Quantity::Money,
                    _ => Quantity::PerShare,
                };
                let _ = write!(text, "{:>11}", cell(figure, quantity));
            }
            text.push('\n');
        }
        text
    }

    fn names(&self) -> Vec<String> {
        let measures = self.measures.measures.iter();
        measures.map(|measure| measure.id.clone()).collect()
    }

    fn statements<'a>(&'a self, measures: &'a [String]) -> Statements<'a> {
        Statements {
            measures,
            columns: &self.standardized.columns,
            market: &self.market,
        }
    }

    /// Shows how a measure was made in the columns of a fiscal year, down to the numbers of the filings.
    #[must_use]
    pub fn trace(&self, id: &str, year: i16) -> String {
        let mut text = String::new();
        let position = self.measures.measures.iter().position(|one| one.id == id);
        let names = self.names();
        let ratio = Ratio::find(id);
        for column in self
            .standardized
            .columns
            .iter()
            .filter(|one| one.year == year)
        {
            let ratios = self
                .statements(&names)
                .ratios(ratio, column.year, column.span);
            let ratio = ratios.as_deref().and_then(<[_]>::first);
            if let Some(figure) = position.map(|position| &column.figures[position]).or(ratio) {
                let _ = writeln!(text, "{}", name(column));
                describe(figure, 1, &mut text);
            }
        }
        text
    }

    /// Lists the periods without a number, by measure, from the first fiscal year on.
    ///
    /// It leaves out the quarters and the 12 months that averages never have. It also lists a number of shares
    /// that changes by a large factor from one year to the next.
    #[must_use]
    pub fn gaps(&self) -> String {
        let mut text = String::new();
        for (position, measure) in self.measures.measures.iter().enumerate() {
            let mut runs = Vec::new();
            let mut numbers = 0;
            for wanted in [
                (|span| span == Span::Year) as fn(Span) -> bool,
                |span| matches!(span, Span::Quarter(_)),
                |span| matches!(span, Span::LastTwelveMonths(_)),
            ] {
                let columns = self.standardized.columns.iter().filter(|column| {
                    column.year >= self.first_fiscal_year
                        && wanted(column.span)
                        && (measure.kind != Kind::Average
                            || !matches!(column.span, Span::Quarter(4) | Span::LastTwelveMonths(_)))
                });
                let mut open: Option<(String, String, &str)> = None;
                for column in columns {
                    let state = state(&column.figures[position]);
                    numbers += usize::from(state.is_none());
                    match (&mut open, state) {
                        (Some((_, last, reason)), Some(state)) if *reason == state => {
                            *last = name(column);
                        }
                        (_, state) => {
                            runs.extend(open.take());
                            open = state.map(|state| (name(column), name(column), state));
                        }
                    }
                }
                runs.extend(open);
            }
            if numbers == 0 {
                let _ = writeln!(text, "  {:36} never", measure.id);
            } else if !runs.is_empty() {
                let _ = write!(text, "  {:36}", measure.id);
                for (first, last, state) in runs {
                    let _ = if first == last {
                        write!(text, " {first}{state}")
                    } else {
                        write!(text, " {first}-{last}{state}")
                    };
                }
                text.push('\n');
            }
        }
        for (position, measure) in self.measures.measures.iter().enumerate() {
            if measure.quantity != Quantity::Shares {
                continue;
            }
            let years: Vec<(String, Decimal)> = self
                .standardized
                .columns
                .iter()
                .filter(|column| column.span == Span::Year && column.year >= self.first_fiscal_year)
                .filter_map(|column| Some((name(column), column.figures[position].number()?.0)))
                .collect();
            for (first, last, factor) in large_changes(&years) {
                let factor = factor.round_dp(2).normalize();
                let _ = writeln!(
                    text,
                    "  {:36} {first}-{last} x{factor} (split?)",
                    measure.id
                );
            }
        }
        text
    }
}

/// Finds the neighbors of a series that differ by a large factor. Returns the names of both and the factor from
/// the first to the second.
fn large_changes(series: &[(String, Decimal)]) -> Vec<(&str, &str, Decimal)> {
    series
        .windows(2)
        .filter_map(|pair| {
            let [(first, before), (last, after)] = pair else {
                return None;
            };
            if *before <= Decimal::ZERO || *after <= Decimal::ZERO {
                return None;
            }
            let factor = after / before;
            let is_large =
                factor >= LARGE_CHANGE_OF_SHARES || factor * LARGE_CHANGE_OF_SHARES <= Decimal::ONE;
            is_large.then_some((first.as_str(), last.as_str(), factor))
        })
        .collect()
}

/// Names a column, for example `2024`, `2024Q3` or `2024T3` for the 12 months until that quarter.
pub(crate) fn name(column: &Column) -> String {
    match column.span {
        Span::Quarter(quarter) => format!("{}Q{quarter}", column.year),
        Span::LastTwelveMonths(quarter) => format!("{}T{quarter}", column.year),
        Span::Year => column.year.to_string(),
    }
}

fn describe(figure: &Figure, depth: usize, text: &mut String) {
    let indent = "  ".repeat(depth);
    let period = figure.period();
    let start = period
        .start
        .map_or_else(String::new, |start| format!("{start} to "));
    let days = format!("{start}{}", period.end);
    let _ = match figure {
        Figure::Reported { value, source, .. } => writeln!(
            text,
            "{indent}{value} {} {days}, {} of {} ({})",
            source.tag, source.filing.form, source.filing.filed, source.filing.accession
        ),
        Figure::Calculated {
            value,
            formula,
            measure,
            ..
        } => writeln!(
            text,
            "{indent}{value} {formula:?} {} {days}",
            measure.as_deref().unwrap_or_default()
        ),
        Figure::Given { value, origin, .. } => writeln!(text, "{indent}{value} {origin:?}"),
        Figure::Forecast { value, method, .. } => writeln!(text, "{indent}{value} {method:?}"),
        Figure::Price {
            value,
            period,
            ticker,
            ..
        } => writeln!(text, "{indent}{value} {ticker} {}", period.end),
        Figure::NoResult { measure, .. } => writeln!(
            text,
            "{indent}no number {} {}",
            measure.as_deref().unwrap_or_default(),
            state(figure).unwrap_or_default()
        ),
        other => writeln!(text, "{indent}{}", state(other).unwrap_or_default()),
    };
    if let Figure::Calculated { inputs, .. } | Figure::NoResult { inputs, .. } = figure {
        for input in inputs {
            describe(input, depth + 1, text);
        }
    }
}

fn state(figure: &Figure) -> Option<&'static str> {
    Some(match figure.cause()? {
        Cause::Meaningless { .. } => "(n/m)",
        Cause::NotApplicable { .. } => "(n/a)",
        Cause::Missing { reason } => match reason {
            Missing::NotReported => "",
            Missing::Incomplete => "(part)",
            Missing::BasisChanged => "(basis)",
            Missing::CurrencyChanged => "(currency)",
            Missing::NotDerivable => "(average)",
            Missing::NoPrice => "(price)",
        },
    })
}

fn cell(figure: &Figure, quantity: Quantity) -> String {
    let mark = if matches!(figure, Figure::Calculated { .. }) {
        "="
    } else {
        ""
    };
    match (figure.number(), quantity) {
        (Some((value, _)), Quantity::PerShare) => format!("{mark}{}", value.round_dp(3)),
        (Some((value, _)), _) => {
            format!("{mark}{}", (value / MILLION).round_dp(1).normalize())
        }
        (None, _) => match state(figure) {
            Some("") | None => "-".to_owned(),
            Some(state) => state.to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_of_shares_that_jumps_is_listed() {
        let series: Vec<(String, Decimal)> = [
            (2016, 2_073),
            (2017, 2_101),
            (2018, 16_807),
            (2019, 16_807),
            (2020, 0),
            (2021, 8_000),
        ]
        .into_iter()
        .map(|(year, shares)| (year.to_string(), Decimal::from(shares)))
        .collect();
        let found = large_changes(&series);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].0, found[0].1), ("2017", "2018"));
        assert_eq!(found[0].2.round_dp(0), Decimal::from(8));
        let back: Vec<(String, Decimal)> = series[1..3].iter().rev().cloned().collect();
        assert_eq!(large_changes(&back).len(), 1);
    }
}

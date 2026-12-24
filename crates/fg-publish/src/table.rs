//! Prints standardized statements, to check the rules of the measures against real filings.

use std::fmt::Write as _;
use std::path::Path;

use fg_core::fact::Statement;
use fg_core::figure::{Figure, Missing};
use fg_core::measures::{Kind, Measures, Quantity};
use fg_core::standard::{Column, Span, Standardized};
use rust_decimal::Decimal;

use crate::source::{Source, SourceError};

/// Money and shares are shown in millions.
const MILLION: Decimal = Decimal::from_parts(1_000_000, 0, 0, false, 0);

/// The standardized statements of a company, with the rules that made them.
#[derive(Debug)]
pub struct Table {
    /// The rules.
    pub measures: Measures,
    /// The result, with all filings.
    pub standardized: Standardized,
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

    /// Shows how a measure was made in the columns of a fiscal year, down to the numbers of the filings.
    #[must_use]
    pub fn trace(&self, id: &str, year: i16) -> String {
        let mut text = String::new();
        let position = self.measures.measures.iter().position(|one| one.id == id);
        for column in self
            .standardized
            .columns
            .iter()
            .filter(|one| one.year == year)
        {
            if let Some(position) = position {
                let _ = writeln!(text, "{}", name(column));
                describe(&column.figures[position], 1, &mut text);
            }
        }
        text
    }

    /// Lists the periods without a number, by measure, from the first fiscal year on.
    ///
    /// It leaves out the quarters and the 12 months that averages never have.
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
        text
    }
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
        Figure::Price {
            value,
            period,
            ticker,
            ..
        } => writeln!(text, "{indent}{value} {ticker} {}", period.end),
        other => writeln!(text, "{indent}{}", state(other).unwrap_or_default()),
    };
    if let Figure::Calculated { inputs, .. } = figure {
        for input in inputs {
            describe(input, depth + 1, text);
        }
    }
}

fn state(figure: &Figure) -> Option<&'static str> {
    match figure {
        Figure::Reported { .. }
        | Figure::Calculated { .. }
        | Figure::Given { .. }
        | Figure::Price { .. } => None,
        Figure::Meaningless { .. } => Some("(n/m)"),
        Figure::NotApplicable { .. } => Some("(n/a)"),
        Figure::Missing { reason, .. } => Some(match reason {
            Missing::NotReported => "",
            Missing::Incomplete => "(part)",
            Missing::BasisChanged => "(basis)",
            Missing::NotDerivable => "(average)",
        }),
    }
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

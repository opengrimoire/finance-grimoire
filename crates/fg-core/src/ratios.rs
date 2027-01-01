//! Ratios: one table of formulas and one way to calculate them.
//!
//! A result keeps its formula, its inputs and their periods, so the source panel and an export show the same.
//! Nothing is rounded before the last step. `docs/measures.md` explains each definition and has its source.

use rust_decimal::Decimal;

use crate::calculate::{PERCENT, QUOTIENT_DECIMALS, apply, product_unit, reason_of_units};
use crate::figure::{Cause, Figure, Formula, Given, Meaningless, Missing, Note};
use crate::market::{MARKET_VALUE, Market, Quote};
use crate::period::Period;
use crate::reading::rounding;
use crate::standard::{Column, Span};

/// Unit of a quotient of two amounts.
const RATIO: &str = "ratio";
/// Unit of a number of days.
const DAYS: &str = "days";
/// Name of the part of the income that is left after tax.
const PART_AFTER_TAX: &str = "part_after_tax";

/// A divisor needs at least this many steps of its reported precision. The last digit of a number can be wrong
/// by half a step, so with fewer steps the rounding alone can change the result by more than 5%.
const LEAST_STEPS: Decimal = Decimal::TEN;
/// The smallest change that can divide another one: 1%. Below it, each point of the other change becomes a
/// hundred or more in the result, so small accidents of one year decide it.
const LEAST_CHANGE: Decimal = Decimal::from_parts(1, 0, 0, false, 2);
/// The largest part of a number that a restatement can change, so that its average with a number from before
/// the restatement still counts: 1%. The average is then wrong by half of it at most.
const SMALL_RESTATEMENT: Decimal = Decimal::from_parts(1, 0, 0, false, 2);

/// Where the interface shows a ratio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    /// Ratios of the statements.
    Ratios,
    /// Ratios with the price of the shares.
    Valuation,
}

/// Which flows a ratio uses in a column of one quarter. Balances are always the ones at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flows {
    /// The flows of the column itself.
    Own,
    /// The flows of the 12 months until its end, so that quarters are comparable.
    Year,
}

/// A part of a formula.
#[derive(Clone, Copy, Debug)]
enum Part {
    /// An amount over time.
    Flow(&'static str),
    /// A balance at the end of the period.
    Closing(&'static str),
    /// An amount or a balance that a company can lack. It is left out then.
    IfAny(&'static str),
    /// The average of a balance at the end of the 12 months and at their start.
    Mean(&'static str),
    /// The change of an amount since the 12 months of a year before.
    Change(&'static str),
    /// Days of the 12 months.
    Days,
    /// The value of all shares.
    MarketValue,
    /// A calculation.
    Of(Formula, &'static [Part]),
    /// A calculation that has a name of its own.
    Named(&'static str, &'static Part),
}

use Formula::{Difference, Product, Quotient, Sum};
use Part::{Change, Closing, Days, Flow, IfAny, MarketValue, Mean, Named, Of};

/// A ratio and how to calculate it.
#[derive(Clone, Copy, Debug)]
pub struct Ratio {
    /// Its identifier.
    pub id: &'static str,
    /// Where it is shown.
    pub table: Table,
    /// Unit of the result. An amount keeps its own.
    unit: Option<&'static str>,
    flows: Flows,
    part: Part,
}

const DAYS_OF_INVENTORY: Part = Of(
    Quotient,
    &[
        Mean("inventories"),
        Named(
            "cost_per_day",
            &Of(Quotient, &[Flow("cost_of_revenue"), Days]),
        ),
    ],
);
const DAYS_OF_RECEIVABLES: Part = Of(
    Quotient,
    &[
        Mean("receivables"),
        Named("revenue_per_day", &Of(Quotient, &[Flow("revenue"), Days])),
    ],
);
const DAYS_OF_PAYABLES: Part = Of(
    Quotient,
    &[
        Mean("payables"),
        Named(
            "cost_per_day",
            &Of(Quotient, &[Flow("cost_of_revenue"), Days]),
        ),
    ],
);
const EBIT_AFTER_TAX: Part = Of(
    Product,
    &[
        Flow("ebit"),
        Named(
            PART_AFTER_TAX,
            &Of(
                Quotient,
                &[
                    Named(
                        "income_after_tax",
                        &Of(Difference, &[Flow("income_before_tax"), Flow("income_tax")]),
                    ),
                    Flow("income_before_tax"),
                ],
            ),
        ),
    ],
);
const ENTERPRISE_VALUE: Part = Of(
    Sum,
    &[
        MarketValue,
        Closing("net_debt"),
        IfAny("equity_of_minority_owners"),
        IfAny("temporary_equity"),
        IfAny("preferred_equity"),
    ],
);

const fn ratio(id: &'static str, unit: &'static str, flows: Flows, part: Part) -> Ratio {
    Ratio {
        id,
        table: Table::Ratios,
        unit: Some(unit),
        flows,
        part,
    }
}

const fn valuation(id: &'static str, unit: Option<&'static str>, part: Part) -> Ratio {
    Ratio {
        id,
        table: Table::Valuation,
        unit,
        flows: Flows::Year,
        part,
    }
}

/// All ratios, in the order of the interface.
pub static RATIOS: &[Ratio] = &[
    // Liquidity.
    ratio(
        "current_ratio",
        RATIO,
        Flows::Own,
        Of(
            Quotient,
            &[Closing("current_assets"), Closing("current_liabilities")],
        ),
    ),
    ratio(
        "quick_ratio",
        RATIO,
        Flows::Own,
        Of(
            Quotient,
            &[
                Named(
                    "quick_assets",
                    &Of(
                        Sum,
                        &[
                            Closing("cash"),
                            IfAny("short_term_investments"),
                            Closing("receivables"),
                        ],
                    ),
                ),
                Closing("current_liabilities"),
            ],
        ),
    ),
    ratio(
        "cash_ratio",
        RATIO,
        Flows::Own,
        Of(
            Quotient,
            &[
                Named(
                    "cash_and_investments",
                    &Of(Sum, &[Closing("cash"), IfAny("short_term_investments")]),
                ),
                Closing("current_liabilities"),
            ],
        ),
    ),
    // Activity.
    ratio("days_of_inventory", DAYS, Flows::Year, DAYS_OF_INVENTORY),
    ratio(
        "days_of_receivables",
        DAYS,
        Flows::Year,
        DAYS_OF_RECEIVABLES,
    ),
    ratio("days_of_payables", DAYS, Flows::Year, DAYS_OF_PAYABLES),
    ratio(
        "cash_conversion_cycle",
        DAYS,
        Flows::Year,
        Of(
            Difference,
            &[
                Named(
                    "days_of_inventory_and_receivables",
                    &Of(
                        Sum,
                        &[
                            Named("days_of_inventory", &DAYS_OF_INVENTORY),
                            Named("days_of_receivables", &DAYS_OF_RECEIVABLES),
                        ],
                    ),
                ),
                Named("days_of_payables", &DAYS_OF_PAYABLES),
            ],
        ),
    ),
    ratio(
        "asset_turnover",
        RATIO,
        Flows::Year,
        Of(Quotient, &[Flow("revenue"), Mean("assets")]),
    ),
    // Profitability.
    ratio(
        "gross_margin",
        PERCENT,
        Flows::Own,
        Of(Quotient, &[Flow("gross_profit"), Flow("revenue")]),
    ),
    ratio(
        "operating_margin",
        PERCENT,
        Flows::Own,
        Of(Quotient, &[Flow("operating_income"), Flow("revenue")]),
    ),
    ratio(
        "net_margin",
        PERCENT,
        Flows::Own,
        Of(Quotient, &[Flow("net_income"), Flow("revenue")]),
    ),
    ratio(
        "return_on_assets",
        PERCENT,
        Flows::Year,
        Of(Quotient, &[Flow("net_income"), Mean("assets")]),
    ),
    ratio(
        "return_on_equity",
        PERCENT,
        Flows::Year,
        Of(
            Quotient,
            &[Flow("net_income_to_parent"), Mean("equity_of_parent")],
        ),
    ),
    ratio(
        "return_on_invested_capital",
        PERCENT,
        Flows::Year,
        Of(
            Quotient,
            &[
                Named("ebit_after_tax", &EBIT_AFTER_TAX),
                Mean("invested_capital"),
            ],
        ),
    ),
    // Debt.
    ratio(
        "debt_to_equity",
        RATIO,
        Flows::Own,
        Of(Quotient, &[Closing("total_debt"), Closing("total_equity")]),
    ),
    ratio(
        "debt_to_assets",
        RATIO,
        Flows::Own,
        Of(Quotient, &[Closing("total_debt"), Closing("assets")]),
    ),
    ratio(
        "net_debt_to_ebitda",
        RATIO,
        Flows::Year,
        Of(Quotient, &[Closing("net_debt"), Flow("ebitda")]),
    ),
    ratio(
        "interest_coverage",
        RATIO,
        Flows::Year,
        Of(Quotient, &[Flow("ebit"), Flow("interest_expense")]),
    ),
    // Leverage. All three use the same amount in the middle, so the third is the product of the others.
    ratio(
        "operating_leverage",
        RATIO,
        Flows::Year,
        Of(Quotient, &[Change("ebit"), Change("revenue")]),
    ),
    ratio(
        "financial_leverage",
        RATIO,
        Flows::Year,
        Of(Quotient, &[Change("net_income_to_common"), Change("ebit")]),
    ),
    ratio(
        "total_leverage",
        RATIO,
        Flows::Year,
        Of(
            Quotient,
            &[Change("net_income_to_common"), Change("revenue")],
        ),
    ),
    // Valuation.
    valuation(MARKET_VALUE, None, MarketValue),
    valuation("enterprise_value", None, ENTERPRISE_VALUE),
    valuation(
        "price_to_earnings",
        Some(RATIO),
        Of(Quotient, &[MarketValue, Flow("net_income_to_common")]),
    ),
    valuation(
        "price_to_sales",
        Some(RATIO),
        Of(Quotient, &[MarketValue, Flow("revenue")]),
    ),
    valuation(
        "price_to_book",
        Some(RATIO),
        Of(
            Quotient,
            &[
                MarketValue,
                Named(
                    "equity_of_common",
                    &Of(
                        Difference,
                        &[Closing("equity_of_parent"), IfAny("preferred_equity")],
                    ),
                ),
            ],
        ),
    ),
    valuation(
        "enterprise_value_to_ebitda",
        Some(RATIO),
        Of(
            Quotient,
            &[Named("enterprise_value", &ENTERPRISE_VALUE), Flow("ebitda")],
        ),
    ),
    valuation(
        "free_cash_flow_yield",
        Some(PERCENT),
        Of(Quotient, &[Flow("free_cash_flow"), MarketValue]),
    ),
    valuation(
        "dividend_yield",
        Some(PERCENT),
        Of(
            Quotient,
            &[
                Named(
                    "dividends_to_common",
                    &Of(
                        Difference,
                        &[Flow("dividends_paid"), IfAny("preferred_dividends_paid")],
                    ),
                ),
                MarketValue,
            ],
        ),
    ),
];

/// The measures of one period, in the order of the measures.
#[derive(Clone, Copy, Debug)]
pub struct Numbers<'a> {
    /// The days that it covers.
    pub period: Period,
    /// One figure for each measure.
    pub figures: &'a [Figure],
}

/// Everything that the ratios of one column need.
#[derive(Clone, Debug)]
pub struct Inputs<'a> {
    /// Identifiers of the measures.
    pub measures: &'a [String],
    /// The column itself.
    pub own: Numbers<'a>,
    /// The 12 months that end with the column. It is the same for a year.
    pub year: Option<Numbers<'a>>,
    /// The 12 months of a year before.
    pub before: Option<Numbers<'a>>,
    /// Value of all shares on the day that counts for the column, if there is a price.
    pub market: Option<Figure>,
}

impl Ratio {
    /// Finds a ratio.
    #[must_use]
    pub fn find(id: &str) -> Option<&'static Self> {
        RATIOS.iter().find(|ratio| ratio.id == id)
    }

    /// Calculates the ratio for one column.
    #[must_use]
    pub fn figure(&self, inputs: &Inputs<'_>) -> Figure {
        let work = Work {
            inputs,
            flows: self.flows,
        };
        let mut figure = with_unit(work.part(&self.part, Some(self.id)), self.unit);
        round(&mut figure);
        figure
    }
}

/// The columns of a company with its prices: everything that its ratios need.
#[derive(Clone, Copy, Debug)]
pub struct Statements<'a> {
    /// Identifiers of the measures.
    pub measures: &'a [String],
    /// The columns, from the oldest to the newest. For one ratio of one column, the three that
    /// [`columns_of`] names are enough.
    pub columns: &'a [Column],
    /// Its shares and prices.
    pub market: &'a Market,
}

/// Names the columns that the ratios of a column use: itself, the 12 months until its end and the 12 months of
/// a year before.
#[must_use]
pub fn columns_of(year: i16, span: Span) -> [(i16, Span); 3] {
    let whole = span.whole_year();
    [(year, span), (year, whole), (year - 1, whole)]
}

impl Statements<'_> {
    /// Calculates ratios for a column with the price of its time, or returns none if there is no such column.
    #[must_use]
    pub fn ratios<'r>(
        &self,
        ratios: impl IntoIterator<Item = &'r Ratio>,
        year: i16,
        span: Span,
    ) -> Option<Vec<Figure>> {
        let published = self.column(year, span)?.published;
        let quote = published.and_then(|day| self.market.quote_since(day));
        let inputs = self.inputs(year, span, quote.map(|quote| self.market.value(quote)))?;
        let ratios = ratios.into_iter();
        Some(ratios.map(|ratio| ratio.figure(&inputs)).collect())
    }

    /// Calculates ratios with the newest 12 months and the prices that count now, or returns none if there are
    /// no 12 months. See [`Market::current`] for the typed prices.
    #[must_use]
    pub fn ratios_now<'r>(
        &self,
        ratios: impl IntoIterator<Item = &'r Ratio>,
        typed: Option<Quote>,
    ) -> Option<Vec<Figure>> {
        let is_whole = |column: &&Column| column.span.whole_year() == column.span;
        let newest = self.columns.iter().rfind(is_whole)?;
        let inputs = self.inputs(newest.year, newest.span, self.market.worth(typed).value)?;
        let ratios = ratios.into_iter();
        Some(ratios.map(|ratio| ratio.figure(&inputs)).collect())
    }

    fn column(&self, year: i16, span: Span) -> Option<&Column> {
        let mut columns = self.columns.iter();
        columns.find(|column| (column.year, column.span) == (year, span))
    }

    fn inputs(&self, year: i16, span: Span, market: Option<Figure>) -> Option<Inputs<'_>> {
        let [own, year, before] = columns_of(year, span).map(|(year, span)| {
            self.column(year, span).map(|column| Numbers {
                period: column.period,
                figures: &column.figures,
            })
        });
        Some(Inputs {
            measures: self.measures,
            own: own?,
            year,
            before,
            market,
        })
    }
}

/// Calculates one ratio.
struct Work<'a> {
    inputs: &'a Inputs<'a>,
    flows: Flows,
}

impl Work<'_> {
    /// Period of the result.
    fn period(&self) -> Period {
        match self.flows {
            Flows::Own => self.inputs.own.period,
            Flows::Year => self
                .inputs
                .year
                .map_or(self.inputs.own.period, |year| year.period),
        }
    }

    fn part(&self, part: &Part, name: Option<&str>) -> Figure {
        let inputs = self.inputs;
        let year = inputs.year.as_ref();
        match *part {
            Flow(id) | Closing(id) | IfAny(id) => match self.flows {
                Flows::Own => self.find(id, Some(&inputs.own)),
                Flows::Year => self.find(id, year),
            },
            Mean(id) => {
                let ends = [year, inputs.before.as_ref()].map(|numbers| self.find(id, numbers));
                let period = ends[0].period();
                combine(Formula::Average, ends.into(), period, Some(id))
            }
            Change(id) => {
                let years = [year, inputs.before.as_ref()].map(|numbers| self.find(id, numbers));
                let period = years[0].period();
                combine(Formula::Change, years.into(), period, Some(id))
            }
            Days => {
                let period = self.period();
                match days(period) {
                    Some(value) => Figure::Given {
                        value,
                        unit: DAYS.to_owned(),
                        period,
                        origin: Given::Days,
                        address: None,
                    },
                    None => nothing(
                        DAYS,
                        period,
                        Cause::Missing {
                            reason: Missing::Incomplete,
                        },
                    ),
                }
            }
            MarketValue => match &inputs.market {
                Some(value) => named(value, MARKET_VALUE),
                None => nothing(
                    MARKET_VALUE,
                    self.period(),
                    Cause::Missing {
                        reason: Missing::NoPrice,
                    },
                ),
            },
            Named(id, part) => with_unit(self.part(part, Some(name.unwrap_or(id))), unit_of(id)),
            Of(formula, parts) => self.combined(formula, parts, name),
        }
    }

    fn combined(&self, formula: Formula, parts: &[Part], name: Option<&str>) -> Figure {
        let mut left_out = Vec::new();
        let mut figures = Vec::new();
        for part in parts {
            let figure = self.part(part, None);
            match (part, figure.cause()) {
                (
                    IfAny(id),
                    Some(
                        Cause::NotApplicable { .. }
                        | Cause::Missing {
                            reason: Missing::NotReported,
                        },
                    ),
                ) => left_out.push((*id).to_owned()),
                _ => figures.push(figure),
            }
        }
        let figure = combine(formula, figures, self.period(), name);
        if left_out.is_empty() {
            figure
        } else {
            figure.with_note(Note::LeftOut { measures: left_out })
        }
    }

    /// Returns a measure of a period. Without a number it keeps its name.
    fn find(&self, id: &str, numbers: Option<&Numbers<'_>>) -> Figure {
        let Some(numbers) = numbers else {
            return nothing(
                id,
                self.period(),
                Cause::Missing {
                    reason: Missing::Incomplete,
                },
            );
        };
        let place = self.inputs.measures.iter().position(|one| one == id);
        match place.and_then(|place| numbers.figures.get(place)) {
            Some(figure) => named(figure, id),
            None => nothing(
                id,
                numbers.period,
                Cause::Missing {
                    reason: Missing::NotReported,
                },
            ),
        }
    }
}

/// Unit of a part with a name, if it is not the one that its formula gives.
fn unit_of(part: &str) -> Option<&'static str> {
    if part == PART_AFTER_TAX {
        return Some(PERCENT);
    }
    Ratio::find(part).and_then(|ratio| ratio.unit)
}

/// Says what the number of a calculation measures.
fn with_unit(mut figure: Figure, wanted: Option<&str>) -> Figure {
    if let (Figure::Calculated { unit, .. }, Some(wanted)) = (&mut figure, wanted) {
        wanted.clone_into(unit);
    }
    figure
}

/// Returns a figure, or its name and reason if it has no number.
fn named(figure: &Figure, id: &str) -> Figure {
    match figure.cause() {
        Some(cause) => nothing(id, figure.period(), cause),
        None => figure.clone(),
    }
}

/// Returns a named number that is not there.
fn nothing(id: &str, period: Period, cause: Cause) -> Figure {
    Figure::NoResult {
        period,
        cause,
        formula: None,
        measure: Some(id.to_owned()),
        inputs: Vec::new(),
    }
}

/// Calculates a figure from others without rounding, or says why there is no result.
fn combine(formula: Formula, inputs: Vec<Figure>, period: Period, name: Option<&str>) -> Figure {
    let measure = name.map(str::to_owned);
    let result = reason(formula, &inputs).map_or_else(|| calculated(formula, &inputs), Err);
    match result {
        Ok((value, unit)) => Figure::Calculated {
            value,
            unit,
            period,
            formula,
            measure,
            inputs,
            notes: Vec::new(),
            versions: Vec::new(),
        },
        Err(cause) => Figure::NoResult {
            period,
            cause,
            formula: Some(formula),
            measure,
            inputs,
        },
    }
}

/// Says why a formula has no result with these inputs. What does not apply goes first, because no other number
/// would change that. A missing number goes before a result without meaning, because it can hide one.
fn reason(formula: Formula, inputs: &[Figure]) -> Option<Cause> {
    let causes = || inputs.iter().filter_map(Figure::cause);
    causes()
        .find(|cause| matches!(cause, Cause::NotApplicable { .. }))
        .or_else(|| causes().find(|cause| matches!(cause, Cause::Missing { .. })))
        .or_else(|| causes().next())
        .or_else(|| {
            let newer = inputs.first()?;
            let by = newer.year_before_differs()?;
            let mixes = match formula {
                Formula::Change => true,
                Formula::Average => !is_small(by, newer),
                _ => false,
            };
            mixes.then_some(Cause::Missing {
                reason: Missing::BasisChanged,
            })
        })
        .or_else(|| {
            let bases = match formula {
                Formula::Quotient | Formula::Change => inputs.get(1..)?,
                _ => return None,
            };
            let reason = bases.iter().find_map(weakness)?;
            Some(Cause::Meaningless { reason })
        })
}

/// Tells whether a restatement changed a number so little that it can still make an average with an older one.
fn is_small(by: Option<Decimal>, figure: &Figure) -> bool {
    let value = figure.number().map(|(value, _)| value.abs());
    by.zip(value)
        .is_some_and(|(by, value)| by <= value * SMALL_RESTATEMENT)
}

/// Says why a number cannot divide another one.
fn weakness(base: &Figure) -> Option<Meaningless> {
    let (value, _) = base.number()?;
    if let Figure::Calculated {
        formula: Formula::Change,
        ..
    } = base
    {
        return (value.abs() < LEAST_CHANGE).then_some(Meaningless::SmallChange);
    }
    let is_firm = match base {
        Figure::Calculated {
            formula: Formula::Product | Formula::Quotient,
            inputs,
            ..
        } => value > Decimal::ZERO && inputs.iter().all(|input| weakness(input).is_none()),
        // The average of a loss and a gain says nothing about either.
        Figure::Calculated {
            formula: Formula::Average,
            inputs,
            ..
        } => inputs.iter().all(|input| weakness(input).is_none()),
        _ => value > Decimal::ZERO && value >= LEAST_STEPS * step(base),
    };
    (!is_firm).then_some(Meaningless::NegativeBase)
}

/// Adds the steps of the reported precision of all numbers behind a sum or a difference.
fn step(figure: &Figure) -> Decimal {
    match figure {
        Figure::Reported { decimals, .. } => rounding(*decimals),
        Figure::Calculated { inputs, .. } => inputs.iter().map(step).sum(),
        _ => Decimal::ZERO,
    }
}

/// Returns the exact result and its unit.
fn calculated(formula: Formula, inputs: &[Figure]) -> Result<(Decimal, String), Cause> {
    let refused = Cause::Missing {
        reason: Missing::NotReported,
    };
    let numbers: Vec<(Decimal, &str)> = inputs.iter().filter_map(Figure::number).collect();
    let [(_, unit), others @ ..] = numbers.as_slice() else {
        return Err(refused);
    };
    let unit = match formula {
        Formula::Product => product_unit(unit, others),
        Formula::Quotient if others.iter().any(|(_, other)| *other == DAYS) => unit,
        // Two currencies never make a ratio.
        _ if others.iter().any(|(_, other)| other != unit) => {
            return Err(Cause::Missing {
                reason: reason_of_units(unit, others),
            });
        }
        Formula::Quotient => RATIO,
        Formula::Change => PERCENT,
        Formula::Sum | Formula::Difference | Formula::Average => unit,
    };
    let values: Vec<Decimal> = numbers.iter().map(|(value, _)| *value).collect();
    let value = apply(formula, &values).ok_or(refused)?;
    Ok((value, unit.to_owned()))
}

/// Rounds every calculated number, after the last one was calculated from the exact ones.
fn round(figure: &mut Figure) {
    match figure {
        Figure::Calculated { value, inputs, .. } => {
            *value = value.round_dp(QUOTIENT_DECIMALS).normalize();
            inputs.iter_mut().for_each(round);
        }
        Figure::NoResult { inputs, .. } => inputs.iter_mut().for_each(round),
        _ => {}
    }
}

/// Counts the days of a period, with the first and the last one.
fn days(period: Period) -> Option<Decimal> {
    let days = (period.end - period.start?).get_days() + 1;
    (days > 0).then(|| days.into())
}

#[cfg(test)]
mod tests;

//! A value that the interface can show. It always says where it comes from, or why it is missing.

use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::fact::{Fact, FilingKey, Place};
use crate::forecast::{Method, Parameter, Quarter, Range};
use crate::market::PriceOrigin;
use crate::period::Period;

/// Where a reported number can be checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// Filing that reported the number.
    pub filing: FilingKey,
    /// Taxonomy of the tag.
    pub namespace: String,
    /// Name of the number in the filing.
    pub tag: String,
    /// Where a document shows it.
    pub place: Place,
    /// Words of the company for the number, if a line of its statements has it.
    pub label: Option<String>,
    /// Power of ten that the document leaves out, for example 6 for millions.
    pub scale: i32,
    /// The value has the opposite sign of the one that the filing gives for the tag.
    pub negated: bool,
}

/// Why a number is missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Missing {
    /// The filing has no number for this line and period.
    NotReported,
    /// Only some of the periods that the result adds or subtracts have the number.
    Incomplete,
    /// A restatement lies between the filings that the result needs.
    BasisChanged,
    /// The number does not add up over time, for example earnings per share, and no filing gives it.
    NotDerivable,
    /// The numbers that the result needs are in different currencies, and the app converts no money.
    CurrencyChanged,
    /// No price is known from the month after the report became public.
    NoPrice,
}

/// Why a result has no meaning, although its inputs exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meaningless {
    /// The divisor is negative or almost zero.
    NegativeBase,
    /// The divisor is a change that is almost zero, so the result says more about chance than about the company.
    SmallChange,
}

/// Why a number does not apply to a company.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotApplicable {
    /// The company has no such item, for example no inventory.
    NoSuchItem,
}

/// How a number was calculated from its inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Formula {
    /// The first input minus the others.
    Difference,
    /// All inputs together.
    Sum,
    /// All inputs multiplied.
    Product,
    /// The first input divided by the others.
    Quotient,
    /// The part by which the first input is above the second one: the quotient minus one.
    Change,
    /// The sum of the inputs divided by how many they are.
    Average,
}

/// What a user must know about a number to judge it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "name", rename_all = "snake_case")]
pub enum Note {
    /// The numbers come from two filings, and no period proves that they have the same basis.
    Unproven {
        /// Accession numbers of the two filings, with the newer one first.
        filings: [String; 2],
    },
    /// Statements of these periods do not have the line, so it counts as nothing there.
    WithoutLine {
        /// The periods, from the oldest to the newest.
        periods: Vec<Period>,
    },
    /// The statements do not have these lines, so the result does not have them either.
    LeftOut {
        /// Identifiers of the measures.
        measures: Vec<String>,
    },
    /// The company restated this number, but not the one of the same period a year before. The two do not have
    /// the same basis.
    YearBeforeDiffers {
        /// Accession numbers of the two filings, with the newer one first.
        filings: [String; 2],
        /// How much the restatement changed the number, if the older filing gives this period too.
        by: Option<Decimal>,
    },
    /// The four quarters of the year do not add up to this number. They come from other filings.
    QuartersDiffer,
    /// The number is only about one class of shares.
    OfClass {
        /// Name of the class.
        class: String,
        /// The class is not listed, so the price is the one of this class.
        listed: Option<String>,
    },
}

/// Where a number comes from that no line of a statement has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Given {
    /// New shares for each old share.
    Split,
    /// Corrects a number that the filing gives in another unit than it says.
    MistakenUnit,
    /// Days that the period covers.
    Days,
    /// Shares in one unit of trade, for a class that is only traded as a unit of several shares.
    SharesPerUnit,
}

/// Why there is no number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Cause {
    /// The result has no meaning.
    Meaningless {
        /// Why it has no meaning.
        reason: Meaningless,
    },
    /// The number does not exist for this company.
    NotApplicable {
        /// Why it does not apply.
        reason: NotApplicable,
    },
    /// There is no number.
    Missing {
        /// Why it is missing.
        reason: Missing,
    },
}

/// A number that can be shown and checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Figure {
    /// The company reported this number.
    Reported {
        /// The exact number.
        value: Decimal,
        /// For example `USD` or `USD/shares`.
        unit: String,
        /// Time that the number covers.
        period: Period,
        /// Reported precision: `-6` means millions, and none means exact.
        decimals: Option<i32>,
        /// Where to check it.
        source: Box<Source>,
        /// What to know about the number.
        #[serde(default)]
        notes: Vec<Note>,
        /// Other values that filings gave for the same number, see [`Figure::versions`].
        #[serde(default)]
        versions: Vec<Self>,
    },
    /// The number was calculated.
    Calculated {
        /// The exact result.
        value: Decimal,
        /// For example `USD` or `percent`.
        unit: String,
        /// Time that the number covers.
        period: Period,
        /// How it was calculated.
        formula: Formula,
        /// Standardized measure that it is, if any.
        measure: Option<String>,
        /// Numbers that it was calculated from. Each one can be checked too.
        inputs: Vec<Self>,
        /// What to know about the number.
        #[serde(default)]
        notes: Vec<Note>,
        /// Other values that filings gave for the same number, see [`Figure::versions`].
        #[serde(default)]
        versions: Vec<Self>,
    },
    /// The number is known from outside the statements.
    Given {
        /// The exact number.
        value: Decimal,
        /// For example `ratio`.
        unit: String,
        /// Time that the number belongs to.
        period: Period,
        /// What it is.
        origin: Given,
        /// Page where it can be checked. A number that follows from the period or from the rules of the app has
        /// none, and neither has the correction of a report whose source keeps no page for it.
        address: Option<String>,
    },
    /// The price of a share on one day. It is never adjusted.
    Price {
        /// The exact price.
        value: Decimal,
        /// The currency for each share, for example `USD/shares`.
        unit: String,
        /// The trading day.
        period: Period,
        /// Symbol at the exchange.
        ticker: String,
        /// Where it comes from.
        origin: PriceOrigin,
    },
    /// What a method expects for a quarter. The quarter is not over yet, or it was not on the day of the forecast.
    Forecast {
        /// The forecast.
        value: Decimal,
        /// Currency.
        unit: String,
        /// About the time of the quarter: one year after the same quarter of the year before.
        period: Period,
        /// The quarter.
        quarter: Quarter,
        /// Day of the newest filing that it uses.
        day: Date,
        /// The method.
        method: Method,
        /// The numbers that the method found.
        parameters: Vec<(Parameter, Decimal)>,
        /// Where 8 of 10 real numbers should be, if there are enough past errors.
        range: Option<Range>,
        /// Past errors that the range uses. Without a range, all that there are.
        errors: usize,
        /// The quarters that the method used, from the oldest to the newest.
        inputs: Vec<Self>,
    },
    /// A named number, or a calculation, without a result. It keeps the inputs, because they show the cause.
    NoResult {
        /// Time that the number would cover.
        period: Period,
        /// Why there is no number.
        cause: Cause,
        /// How it would be calculated, if it is a calculation.
        formula: Option<Formula>,
        /// What it would be, if it has a name.
        measure: Option<String>,
        /// The inputs, with and without a number.
        inputs: Vec<Self>,
    },
    /// The result has no meaning.
    Meaningless {
        /// Time that the number would cover.
        period: Period,
        /// Why it has no meaning.
        reason: Meaningless,
    },
    /// The number does not exist for this company.
    NotApplicable {
        /// Time that the number would cover.
        period: Period,
        /// Why it does not apply.
        reason: NotApplicable,
    },
    /// There is no number.
    Missing {
        /// Time that the number would cover.
        period: Period,
        /// Why it is missing.
        reason: Missing,
    },
}

impl Figure {
    /// Returns the number and its unit, if there is a number.
    #[must_use]
    pub fn number(&self) -> Option<(Decimal, &str)> {
        match self {
            Self::Reported { value, unit, .. }
            | Self::Calculated { value, unit, .. }
            | Self::Given { value, unit, .. }
            | Self::Price { value, unit, .. }
            | Self::Forecast { value, unit, .. } => Some((*value, unit)),
            Self::NoResult { .. }
            | Self::Meaningless { .. }
            | Self::NotApplicable { .. }
            | Self::Missing { .. } => None,
        }
    }

    /// Returns the time that the number covers, or would cover.
    #[must_use]
    pub fn period(&self) -> Period {
        match self {
            Self::Reported { period, .. }
            | Self::Calculated { period, .. }
            | Self::Given { period, .. }
            | Self::Price { period, .. }
            | Self::Forecast { period, .. }
            | Self::NoResult { period, .. }
            | Self::Meaningless { period, .. }
            | Self::NotApplicable { period, .. }
            | Self::Missing { period, .. } => *period,
        }
    }

    /// Returns why there is no number, if there is none.
    #[must_use]
    pub fn cause(&self) -> Option<Cause> {
        match *self {
            Self::NoResult { cause, .. } => Some(cause),
            Self::Meaningless { reason, .. } => Some(Cause::Meaningless { reason }),
            Self::NotApplicable { reason, .. } => Some(Cause::NotApplicable { reason }),
            Self::Missing { reason, .. } => Some(Cause::Missing { reason }),
            _ => None,
        }
    }

    /// Lists the other values that filings gave for the same number, from the oldest to the newest. Each
    /// value is there once, from the first filing that gave it. A difference that rounding or a split
    /// explains is not another value.
    #[must_use]
    pub fn versions(&self) -> &[Self] {
        match self {
            Self::Reported { versions, .. } | Self::Calculated { versions, .. } => versions,
            _ => &[],
        }
    }

    /// Lists what to know about the number.
    #[must_use]
    pub fn notes(&self) -> &[Note] {
        match self {
            Self::Reported { notes, .. } | Self::Calculated { notes, .. } => notes,
            _ => &[],
        }
    }

    /// Tells whether the same number a year before has another basis, and how much the restatement changed
    /// this one, if that is known.
    pub(crate) fn year_before_differs(&self) -> Option<Option<Decimal>> {
        self.notes().iter().find_map(|note| match note {
            Note::YearBeforeDiffers { by, .. } => Some(*by),
            _ => None,
        })
    }

    pub(crate) fn with_note(mut self, note: Note) -> Self {
        if let Self::Reported { notes, .. } | Self::Calculated { notes, .. } = &mut self {
            notes.push(note);
        }
        self
    }

    pub(crate) fn with_versions(mut self, others: Vec<Self>) -> Self {
        if let Self::Reported { versions, .. } | Self::Calculated { versions, .. } = &mut self {
            *versions = others;
        }
        self
    }

    /// Shows a fact as its document does, with the words that the document has for it. Returns none for a
    /// text or a number reported as nil.
    #[must_use]
    pub fn reported(fact: &Fact, negated: bool, label: Option<String>) -> Option<Self> {
        let value = fact.value?;
        let shown = if negated && !value.is_zero() {
            -value
        } else {
            value
        };
        Some(Self::Reported {
            value: shown.normalize(),
            unit: fact.unit.clone()?,
            period: Period::of(fact),
            decimals: fact.decimals,
            source: Box::new(Source {
                filing: fact.filing.clone(),
                namespace: fact.namespace.clone(),
                tag: fact.tag.clone(),
                place: fact.place.clone(),
                label,
                scale: fact.scale,
                negated,
            }),
            notes: Vec::new(),
            versions: Vec::new(),
        })
    }
}

/// What a table shows of a [`Figure`]: the number or the reason, without the way to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Shown {
    /// The company reported this number.
    Reported {
        /// The exact number.
        value: Decimal,
        /// For example `USD` or `USD/shares`.
        unit: String,
        /// Another filing gave another number for it.
        restated: bool,
    },
    /// The number was calculated.
    Calculated {
        /// The exact result.
        value: Decimal,
        /// For example `USD` or `percent`.
        unit: String,
        /// Another filing gave another number for it.
        restated: bool,
    },
    /// The number is known from outside the statements.
    Given {
        /// The exact number.
        value: Decimal,
        /// For example `ratio`.
        unit: String,
    },
    /// What a method expects for a quarter.
    Forecast {
        /// The forecast.
        value: Decimal,
        /// Currency.
        unit: String,
    },
    /// The result has no meaning.
    Meaningless {
        /// Why it has no meaning.
        reason: Meaningless,
    },
    /// The number does not exist for this company.
    NotApplicable {
        /// Why it does not apply.
        reason: NotApplicable,
    },
    /// There is no number.
    Missing {
        /// Why it is missing.
        reason: Missing,
    },
}

impl From<&Figure> for Shown {
    fn from(figure: &Figure) -> Self {
        match figure {
            Figure::Reported {
                value,
                unit,
                versions,
                ..
            } => Self::Reported {
                value: *value,
                unit: unit.clone(),
                restated: !versions.is_empty(),
            },
            Figure::Calculated {
                value,
                unit,
                versions,
                ..
            } => Self::Calculated {
                value: *value,
                unit: unit.clone(),
                restated: !versions.is_empty(),
            },
            Figure::Given { value, unit, .. } | Figure::Price { value, unit, .. } => Self::Given {
                value: *value,
                unit: unit.clone(),
            },
            Figure::Forecast { value, unit, .. } => Self::Forecast {
                value: *value,
                unit: unit.clone(),
            },
            Figure::NoResult { cause, .. } => match *cause {
                Cause::Meaningless { reason } => Self::Meaningless { reason },
                Cause::NotApplicable { reason } => Self::NotApplicable { reason },
                Cause::Missing { reason } => Self::Missing { reason },
            },
            Figure::Meaningless { reason, .. } => Self::Meaningless { reason: *reason },
            Figure::NotApplicable { reason, .. } => Self::NotApplicable { reason: *reason },
            Figure::Missing { reason, .. } => Self::Missing { reason: *reason },
        }
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;
    use serde_json::json;

    use super::Shown;
    use super::{Cause, Figure, Formula, Given, Meaningless, Missing, NotApplicable, Note};
    use crate::forecast::{Method, Parameter, Quarter, Range};
    use crate::market::PriceOrigin;
    use crate::period::Period;

    /// The interface reads exactly this shape. Its own test has the same example.
    #[test]
    fn calculated_numbers_and_states_have_the_shape_of_the_interface() {
        let period = Period {
            end: "2026-09-26".parse().expect("a date"),
            start: None,
        };
        let day = period.end;
        let price = |origin| Figure::Price {
            value: Decimal::new(125, 1),
            unit: "USD/shares".to_owned(),
            period,
            ticker: "ACME".to_owned(),
            origin,
        };
        let shown = Figure::Calculated {
            value: Decimal::new(-125, 1),
            unit: "USD".to_owned(),
            period,
            formula: Formula::Sum,
            measure: Some("other_assets".to_owned()),
            inputs: vec![
                Figure::Given {
                    value: Decimal::from(4),
                    unit: "ratio".to_owned(),
                    period,
                    origin: Given::Split,
                    address: Some("https://www.sec.gov/".to_owned()),
                },
                Figure::Missing {
                    period,
                    reason: Missing::NotReported,
                },
                Figure::Meaningless {
                    period,
                    reason: Meaningless::NegativeBase,
                },
                Figure::NotApplicable {
                    period,
                    reason: NotApplicable::NoSuchItem,
                },
                Figure::Given {
                    value: Decimal::from(365),
                    unit: "days".to_owned(),
                    period,
                    origin: Given::Days,
                    address: None,
                },
                Figure::NoResult {
                    period,
                    cause: Cause::Meaningless {
                        reason: Meaningless::SmallChange,
                    },
                    formula: Some(Formula::Quotient),
                    measure: Some("operating_leverage".to_owned()),
                    inputs: vec![Figure::NoResult {
                        period,
                        cause: Cause::Missing {
                            reason: Missing::NoPrice,
                        },
                        formula: None,
                        measure: None,
                        inputs: Vec::new(),
                    }],
                },
                price(PriceOrigin::Fails {
                    address: "https://www.sec.gov/a.zip".to_owned(),
                    reported: day,
                }),
                price(PriceOrigin::Holdings {
                    address: "https://www.sec.gov/b.zip".to_owned(),
                    reported: day,
                    reports: 3,
                }),
                price(PriceOrigin::Typed),
            ],
            notes: vec![
                Note::Unproven {
                    filings: ["b".to_owned(), "a".to_owned()],
                },
                Note::WithoutLine {
                    periods: vec![period],
                },
                Note::LeftOut {
                    measures: vec!["leases".to_owned()],
                },
                Note::YearBeforeDiffers {
                    filings: ["b".to_owned(), "a".to_owned()],
                    by: Some(Decimal::from(100)),
                },
                Note::QuartersDiffer,
                Note::OfClass {
                    class: "B".to_owned(),
                    listed: Some("A".to_owned()),
                },
            ],
            versions: vec![Figure::Missing {
                period,
                reason: Missing::Incomplete,
            }],
        };
        let period = json!({ "end": "2026-09-26", "start": null });
        let price = |origin| {
            json!({
                "state": "price",
                "value": "12.5",
                "unit": "USD/shares",
                "period": period,
                "ticker": "ACME",
                "origin": origin,
            })
        };
        assert_eq!(
            serde_json::to_value(shown).expect("a figure is always valid JSON"),
            json!({
                "state": "calculated",
                "value": "-12.5",
                "unit": "USD",
                "period": period,
                "formula": "sum",
                "measure": "other_assets",
                "inputs": [
                    {
                        "state": "given",
                        "value": "4",
                        "unit": "ratio",
                        "period": period,
                        "origin": "split",
                        "address": "https://www.sec.gov/",
                    },
                    { "state": "missing", "period": period, "reason": "not_reported" },
                    { "state": "meaningless", "period": period, "reason": "negative_base" },
                    { "state": "not_applicable", "period": period, "reason": "no_such_item" },
                    {
                        "state": "given",
                        "value": "365",
                        "unit": "days",
                        "period": period,
                        "origin": "days",
                        "address": null,
                    },
                    {
                        "state": "no_result",
                        "period": period,
                        "cause": { "state": "meaningless", "reason": "small_change" },
                        "formula": "quotient",
                        "measure": "operating_leverage",
                        "inputs": [{
                            "state": "no_result",
                            "period": period,
                            "cause": { "state": "missing", "reason": "no_price" },
                            "formula": null,
                            "measure": null,
                            "inputs": [],
                        }],
                    },
                    price(json!({
                        "name": "fails",
                        "address": "https://www.sec.gov/a.zip",
                        "reported": "2026-09-26",
                    })),
                    price(json!({
                        "name": "holdings",
                        "address": "https://www.sec.gov/b.zip",
                        "reported": "2026-09-26",
                        "reports": 3,
                    })),
                    price(json!({ "name": "typed" })),
                ],
                "notes": [
                    { "name": "unproven", "filings": ["b", "a"] },
                    { "name": "without_line", "periods": [period] },
                    { "name": "left_out", "measures": ["leases"] },
                    { "name": "year_before_differs", "filings": ["b", "a"], "by": "100" },
                    { "name": "quarters_differ" },
                    { "name": "of_class", "class": "B", "listed": "A" },
                ],
                "versions": [
                    { "state": "missing", "period": period, "reason": "incomplete" },
                ],
            })
        );
    }

    /// The test of the interface has the same example.
    #[test]
    fn a_forecast_has_the_shape_of_the_interface() {
        let period = Period {
            end: "2027-12-27".parse().expect("a date"),
            start: Some("2027-09-28".parse().expect("a date")),
        };
        let mut shown = Figure::Forecast {
            value: Decimal::from(1250),
            unit: "USD".to_owned(),
            period,
            quarter: Quarter {
                year: 2028,
                quarter: 1,
            },
            day: "2026-10-30".parse().expect("a date"),
            method: Method::HoltWinters,
            parameters: vec![
                (Parameter::Level, Decimal::new(25, 2)),
                (Parameter::Damping, Decimal::new(98, 2)),
            ],
            range: Some(Range {
                low: Decimal::from(1000),
                high: Decimal::from(1500),
            }),
            errors: 14,
            inputs: vec![Figure::Missing {
                period,
                reason: Missing::NotReported,
            }],
        };
        let mut expected = json!({
            "state": "forecast",
            "value": "1250",
            "unit": "USD",
            "period": period,
            "quarter": { "year": 2028, "quarter": 1 },
            "day": "2026-10-30",
            "method": "holt_winters",
            "parameters": [["level", "0.25"], ["damping", "0.98"]],
            "range": { "low": "1000", "high": "1500" },
            "errors": 14,
            "inputs": [{ "state": "missing", "period": period, "reason": "not_reported" }],
        });
        assert_eq!(
            serde_json::to_value(Shown::from(&shown)).expect("valid JSON"),
            json!({ "state": "forecast", "value": "1250", "unit": "USD" })
        );
        assert_eq!(serde_json::to_value(&shown).expect("valid JSON"), expected);
        if let Figure::Forecast { range, .. } = &mut shown {
            *range = None;
        }
        expected["range"] = serde_json::Value::Null;
        assert_eq!(serde_json::to_value(&shown).expect("valid JSON"), expected);
    }
}

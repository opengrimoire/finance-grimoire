//! A value that the interface can show. It always says where it comes from, or why it is missing.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::fact::{Fact, FilingKey, Place};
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
}

/// Why a result has no meaning, although its inputs exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meaningless {
    /// The divisor is negative or almost zero.
    NegativeBase,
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
}

/// Where a number comes from that no line of a statement has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Given {
    /// New shares for each old share.
    Split,
    /// Corrects a number that the filing gives in another unit than it says.
    MistakenUnit,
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
        /// Page where it can be checked.
        address: String,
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
            | Self::Given { value, unit, .. } => Some((*value, unit)),
            Self::Meaningless { .. } | Self::NotApplicable { .. } | Self::Missing { .. } => None,
        }
    }

    /// Returns the time that the number covers, or would cover.
    #[must_use]
    pub fn period(&self) -> Period {
        match self {
            Self::Reported { period, .. }
            | Self::Calculated { period, .. }
            | Self::Given { period, .. }
            | Self::Meaningless { period, .. }
            | Self::NotApplicable { period, .. }
            | Self::Missing { period, .. } => *period,
        }
    }

    /// Shows a fact as its document does. Returns none for a text or a number reported as nil.
    #[must_use]
    pub fn reported(fact: &Fact, negated: bool) -> Option<Self> {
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
            }),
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
    },
    /// The number was calculated.
    Calculated {
        /// The exact result.
        value: Decimal,
        /// For example `USD` or `percent`.
        unit: String,
    },
    /// The number is known from outside the statements.
    Given {
        /// The exact number.
        value: Decimal,
        /// For example `ratio`.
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
            Figure::Reported { value, unit, .. } => Self::Reported {
                value: *value,
                unit: unit.clone(),
            },
            Figure::Calculated { value, unit, .. } => Self::Calculated {
                value: *value,
                unit: unit.clone(),
            },
            Figure::Given { value, unit, .. } => Self::Given {
                value: *value,
                unit: unit.clone(),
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

    use super::{Figure, Formula, Given, Meaningless, Missing, NotApplicable};
    use crate::period::Period;

    /// The interface reads exactly this shape. Its own test has the same example.
    #[test]
    fn calculated_numbers_and_states_have_the_shape_of_the_interface() {
        let period = Period {
            end: "2026-09-26".parse().expect("a date"),
            start: None,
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
                    address: "https://www.sec.gov/".to_owned(),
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
            ],
        };
        let period = json!({ "end": "2026-09-26", "start": null });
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
                ],
            })
        );
    }
}

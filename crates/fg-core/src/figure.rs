//! A value that the interface can show. It always says where it comes from, or why it is missing.

use rust_decimal::Decimal;
use serde::Serialize;

use crate::fact::{Fact, FilingKey, Place};
use crate::period::Period;

/// Where a reported number can be checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Missing {
    /// The filing has no number for this line and period.
    NotReported,
}

/// Why a result has no meaning, although its inputs exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Meaningless {
    /// The divisor is negative or almost zero.
    NegativeBase,
}

/// Why a number does not apply to a company.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NotApplicable {
    /// The company has no such item, for example no inventory.
    NoSuchItem,
}

/// How a number was calculated from its inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Formula {
    /// The first input minus the others.
    Difference,
    /// All inputs together.
    Sum,
}

/// A number that can be shown and checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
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
        /// Numbers that it was calculated from. Each one can be checked too.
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

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;
    use serde_json::json;

    use super::{Figure, Formula, Meaningless, Missing, NotApplicable};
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
            inputs: vec![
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
                "inputs": [
                    { "state": "missing", "period": period, "reason": "not_reported" },
                    { "state": "meaningless", "period": period, "reason": "negative_base" },
                    { "state": "not_applicable", "period": period, "reason": "no_such_item" },
                ],
            })
        );
    }
}

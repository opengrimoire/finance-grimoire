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

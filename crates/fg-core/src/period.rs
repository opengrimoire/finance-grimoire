//! The time that a number covers.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::fact::Fact;

/// A range of days, or one moment when it has no start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Period {
    /// Last day, or the moment itself.
    pub end: Date,
    /// First day. A value at one moment has none.
    pub start: Option<Date>,
}

impl Period {
    /// Returns the period of a fact.
    #[must_use]
    pub fn of(fact: &Fact) -> Self {
        Self {
            end: fact.period_end,
            start: fact.period_start,
        }
    }

    /// Returns the moment just before the first day, which is the close of the previous day.
    #[must_use]
    pub fn opening(self) -> Option<Self> {
        let end = self.start?.checked_sub(1.day()).ok()?;
        Some(Self { end, start: None })
    }

    /// Returns the moment of the end.
    #[must_use]
    pub fn closing(self) -> Self {
        Self {
            end: self.end,
            start: None,
        }
    }
}

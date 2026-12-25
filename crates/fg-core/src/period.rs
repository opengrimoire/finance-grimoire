//! The time that a number covers.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::fact::Fact;

/// Days that two periods of the same length can differ.
const SPARE_DAYS: u32 = 10;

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

    /// Tells whether two periods have the same length, apart from the week that some companies add to
    /// a quarter or a year.
    #[must_use]
    pub fn is_as_long_as(self, other: Self) -> bool {
        match (self.days(), other.days()) {
            (Some(days), Some(others)) => days.abs_diff(others) <= SPARE_DAYS,
            (None, None) => true,
            _ => false,
        }
    }

    fn days(self) -> Option<i32> {
        Some((self.end - self.start?).get_days())
    }

    /// Returns about the same time one year later. Fiscal years can end a few days earlier or later.
    #[must_use]
    pub fn a_year_later(self) -> Self {
        let later = |day: Date| day.saturating_add(1.year());
        Self {
            end: later(self.end),
            start: self.start.map(later),
        }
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

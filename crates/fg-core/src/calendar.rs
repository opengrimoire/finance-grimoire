//! Fiscal years and quarters, worked out from dates. The fiscal labels of filings have errors.

use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::period::Period;

/// Days that a period may end before or after the last day of its month. Some companies close on a
/// weekday near the end of the month.
const DRIFT: i32 = 10;

/// One or more quarters in a row of one fiscal year.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct Slot {
    /// Fiscal year, named after the calendar year in which it ends.
    pub year: i16,
    /// Last quarter, from 1 to 4.
    pub last: u8,
    /// First quarter, from 1 to 4.
    pub first: u8,
}

impl Slot {
    /// Returns a single quarter.
    #[must_use]
    pub fn quarter(year: i16, quarter: u8) -> Self {
        Self {
            year,
            last: quarter,
            first: quarter,
        }
    }

    /// Returns the quarters from the start of the year to `last`.
    #[must_use]
    pub fn to_date(year: i16, last: u8) -> Self {
        Self {
            year,
            last,
            first: 1,
        }
    }

    /// Tells whether this is the whole year.
    #[must_use]
    pub fn is_year(self) -> bool {
        self.first == 1 && self.last == 4
    }
}

/// Tells whether a range has the length of this number of quarters. Years can have 52 or 53 weeks.
#[must_use]
pub fn has_length(period: Period, quarters: u8) -> bool {
    let Some(days) = days(period) else {
        return false;
    };
    match quarters {
        1 => (80..=100).contains(&days),
        2 => (170..=192).contains(&days),
        3 => (260..=286).contains(&days),
        4 => (350..=380).contains(&days),
        _ => false,
    }
}

fn days(period: Period) -> Option<i32> {
    let start = period.start?;
    Some((period.end - start).get_days() + 1)
}

/// The fiscal calendar of one company.
#[derive(Clone, Copy, Debug)]
pub struct Calendar {
    /// Month near whose end the fiscal year ends, from 1 to 12.
    pub year_end_month: i8,
}

impl Calendar {
    /// Finds the quarters that a period covers. Returns none if it is not made of whole quarters from
    /// the start of the year, nor one quarter. For a moment, it returns the quarter that ends there.
    #[must_use]
    pub fn slot(self, period: Period) -> Option<Slot> {
        let (year, quarter) = self.quarter_end(period.end)?;
        if period.start.is_none() || has_length(period, 1) {
            return Some(Slot::quarter(year, quarter));
        }
        (quarter > 1 && has_length(period, quarter)).then(|| Slot::to_date(year, quarter))
    }

    /// Finds the fiscal year and the quarter that end near a day.
    fn quarter_end(self, day: Date) -> Option<(i16, u8)> {
        let before = day.checked_sub(DRIFT.days()).ok()?;
        [before, day].into_iter().find_map(|near| {
            let close = near.last_of_month();
            if (close - day).get_days().abs() > DRIFT {
                return None;
            }
            let months = (close.month() - self.year_end_month).rem_euclid(12);
            let year = close.year() + i16::from(close.month() > self.year_end_month);
            match months {
                3 => Some((year, 1)),
                6 => Some((year, 2)),
                9 => Some((year, 3)),
                0 => Some((year, 4)),
                _ => None,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(month: i8, start: &str, end: &str) -> Option<Slot> {
        let date = |text: &str| text.parse::<Date>().expect("a date");
        Calendar {
            year_end_month: month,
        }
        .slot(Period {
            end: date(end),
            start: (!start.is_empty()).then(|| date(start)),
        })
    }

    #[test]
    fn years_that_end_in_other_months_have_their_own_quarters() {
        // Nike ends its year in May, Microsoft in June and Walmart in January.
        for (month, start, end, expected) in [
            (5, "2016-06-01", "2016-08-31", Slot::quarter(2017, 1)),
            (5, "2016-12-01", "2017-02-28", Slot::quarter(2017, 3)),
            (5, "2016-06-01", "2017-05-31", Slot::to_date(2017, 4)),
            (6, "2025-07-01", "2026-03-31", Slot::to_date(2026, 3)),
            (1, "2025-02-01", "2025-07-31", Slot::to_date(2026, 2)),
            (1, "", "2026-01-31", Slot::quarter(2026, 4)),
        ] {
            assert_eq!(slot(month, start, end), Some(expected), "{start} {end}");
        }
    }

    #[test]
    fn weeks_do_not_move_a_period_to_another_year() {
        for (month, start, end, expected) in [
            // Johnson & Johnson closes on the Sunday nearest to the end of the month.
            (12, "2019-12-30", "2021-01-03", Slot::to_date(2020, 4)),
            (12, "2021-01-04", "2021-04-04", Slot::quarter(2021, 1)),
            // Apple had 53 weeks in fiscal 2023, and Nvidia in fiscal 2023 too.
            (9, "2022-09-25", "2022-12-31", Slot::quarter(2023, 1)),
            (9, "2022-09-25", "2023-09-30", Slot::to_date(2023, 4)),
            (1, "2016-02-01", "2016-05-01", Slot::quarter(2017, 1)),
            (1, "2022-01-31", "2023-01-29", Slot::to_date(2023, 4)),
        ] {
            assert_eq!(slot(month, start, end), Some(expected), "{start} {end}");
        }
    }

    #[test]
    fn other_lengths_and_dates_are_not_quarters() {
        // Twelve months to June in a year that ends in December, one month, and a middle date.
        assert_eq!(slot(12, "2015-07-01", "2016-06-30"), None);
        assert_eq!(slot(12, "2016-06-01", "2016-06-30"), None);
        assert_eq!(slot(12, "", "2016-05-15"), None);
        assert_eq!(slot(12, "", "2016-05-31"), None);
    }
}

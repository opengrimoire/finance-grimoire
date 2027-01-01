//! How a cell of a table is stored: small columns that SQLite can read quickly, and never a rounded number.

use fg_core::figure::Shown;
use rust_decimal::Decimal;
use serde_json::{Value, json};

use super::damaged;

const REPORTED: &str = "reported";
const CALCULATED: &str = "calculated";
const GIVEN: &str = "given";
const FORECAST: &str = "forecast";

/// A number as it is stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Number {
    pub value: Option<i64>,
    pub scale: Option<u32>,
    /// The number, if its digits do not fit in the value.
    pub long_value: Option<String>,
}

impl Number {
    pub fn new(number: Decimal) -> Self {
        match i64::try_from(number.mantissa()) {
            Ok(value) => Self {
                value: Some(value),
                scale: Some(number.scale()),
                long_value: None,
            },
            Err(_) => Self {
                long_value: Some(number.to_string()),
                ..Self::default()
            },
        }
    }

    pub fn read(&self) -> sqlx::Result<Decimal> {
        match (self.value, self.scale, &self.long_value) {
            (Some(value), Some(scale), None) => {
                Decimal::try_from_i128_with_scale(value.into(), scale).map_err(damaged)
            }
            (None, None, Some(text)) => text.parse().map_err(damaged),
            _ => Err(damaged("a cell has no number")),
        }
    }
}

/// A row of the table `cells`, without the company.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct CellRow {
    pub measure: String,
    pub position: i64,
    pub state: String,
    pub reason: Option<String>,
    #[sqlx(flatten)]
    pub number: Number,
    pub unit: Option<String>,
    pub restated: bool,
}

impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for Number {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> sqlx::Result<Self> {
        use sqlx::Row;
        Ok(Self {
            value: row.try_get("value")?,
            scale: row.try_get("scale")?,
            long_value: row.try_get("long_value")?,
        })
    }
}

impl CellRow {
    pub fn new(measure: &str, position: i64, shown: &Shown) -> sqlx::Result<Self> {
        let row = |state: &str| Self {
            measure: measure.to_owned(),
            position,
            state: state.to_owned(),
            reason: None,
            number: Number::default(),
            unit: None,
            restated: false,
        };
        let number = |state: &str, value: Decimal, unit: &str, restated: bool| Self {
            number: Number::new(value),
            unit: Some(unit.to_owned()),
            restated,
            ..row(state)
        };
        Ok(match shown {
            Shown::Reported {
                value,
                unit,
                restated,
            } => number(REPORTED, *value, unit, *restated),
            Shown::Calculated {
                value,
                unit,
                restated,
            } => number(CALCULATED, *value, unit, *restated),
            Shown::Given { value, unit } => number(GIVEN, *value, unit, false),
            Shown::Forecast { value, unit } => number(FORECAST, *value, unit, false),
            other => match serde_json::to_value(other).map_err(damaged)? {
                Value::Object(names) => Self {
                    reason: names
                        .get("reason")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    ..row(names
                        .get("state")
                        .and_then(Value::as_str)
                        .unwrap_or_default())
                },
                _ => return Err(damaged("a state has another shape")),
            },
        })
    }

    /// Returns the measure and what its cell shows.
    pub fn read(self) -> sqlx::Result<(String, Shown)> {
        let unit = || {
            self.unit
                .clone()
                .ok_or_else(|| damaged("a number has no unit"))
        };
        let shown = match self.state.as_str() {
            REPORTED => Shown::Reported {
                value: self.number.read()?,
                unit: unit()?,
                restated: self.restated,
            },
            CALCULATED => Shown::Calculated {
                value: self.number.read()?,
                unit: unit()?,
                restated: self.restated,
            },
            GIVEN => Shown::Given {
                value: self.number.read()?,
                unit: unit()?,
            },
            FORECAST => Shown::Forecast {
                value: self.number.read()?,
                unit: unit()?,
            },
            state => serde_json::from_value(json!({ "state": state, "reason": self.reason }))
                .map_err(damaged)?,
        };
        Ok((self.measure, shown))
    }
}

#[cfg(test)]
mod tests {
    use fg_core::figure::{Meaningless, Missing, NotApplicable};

    use super::*;

    #[test]
    fn every_cell_comes_back_as_it_was() {
        let numbers = [
            "0",
            "-0.31",
            "416161000000",
            "9223372036854775807",
            "9223372036854775808",
            "-79228162514264337593543950335",
            "0.0000000000000000000000000001",
        ];
        let numbers = numbers.map(|number| number.parse::<Decimal>().expect("a number"));
        let unit = || "USD/shares".to_owned();
        let mut cells = vec![
            Shown::Meaningless {
                reason: Meaningless::NegativeBase,
            },
            Shown::Meaningless {
                reason: Meaningless::SmallChange,
            },
            Shown::NotApplicable {
                reason: NotApplicable::NoSuchItem,
            },
        ];
        cells.extend(
            [
                Missing::NotReported,
                Missing::Incomplete,
                Missing::BasisChanged,
                Missing::CurrencyChanged,
                Missing::NotDerivable,
                Missing::NoPrice,
            ]
            .map(|reason| Shown::Missing { reason }),
        );
        for value in numbers {
            cells.push(Shown::Reported {
                value,
                unit: unit(),
                restated: true,
            });
            cells.push(Shown::Calculated {
                value,
                unit: unit(),
                restated: false,
            });
            cells.push(Shown::Given {
                value,
                unit: unit(),
            });
            cells.push(Shown::Forecast {
                value,
                unit: unit(),
            });
        }
        for shown in cells {
            let row = CellRow::new("revenue", 3, &shown).expect("a row");
            assert_eq!(row.read().expect("a cell"), ("revenue".to_owned(), shown));
        }
    }

    #[test]
    fn a_cell_that_makes_no_sense_is_an_error() {
        let shown = Shown::Missing {
            reason: Missing::Incomplete,
        };
        let row = CellRow::new("revenue", 0, &shown).expect("a row");
        for (state, reason) in [
            ("reported", None),
            ("missing", None),
            ("lost", Some("fire")),
        ] {
            let row = CellRow {
                state: state.to_owned(),
                reason: reason.map(str::to_owned),
                ..row.clone()
            };
            row.read().expect_err("not a cell");
        }
    }
}

//! Forecast of the revenue of the next quarters, and an honest test of it in the past.
//!
//! The test goes back in time. On each day that a new quarter became public it sees only what was public then,
//! chooses a method by the errors that were known on that day, and forecasts the next quarters. The error of
//! this whole process is the one that counts, so the choice of a method does not flatter itself.

mod methods;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use jiff::civil::Date;
use rust_decimal::Decimal;
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use serde::{Deserialize, Serialize};

pub use methods::{Fit, Method, Parameter};
use methods::{distance, factor};

use crate::figure::Figure;
use crate::period::Period;
use crate::standard::{Column, Span, Standardized, Standardizer};

/// Quarters in a year.
const SEASONS: usize = 4;
/// Quarters that a forecast looks ahead.
pub const STEPS: usize = 4;
/// Quarters without a gap that a forecast needs: five years. The seasons need several years, and a method with
/// four weights needs many more numbers than weights.
pub const LEAST_QUARTERS: usize = 20;
/// Past errors that each step needs before a method other than "same as last year" can be chosen.
const LEAST_KNOWN: usize = 1;
/// Past errors that each step needs for a range. With fewer, the range would be the largest error or close to it.
pub const LEAST_ERRORS: usize = 12;
/// Part of the real numbers that the range should hold, as a fraction: 8 of 10.
const HELD: (usize, usize) = (8, 10);
/// Past errors that a range uses at most: the newest ones of its step. Fourteen errors and the next one are 15
/// places, so 12 of 14 is exactly 8 of 10. Older errors stay out, because a method can miss by much more in one
/// year than in all later ones. In 2020 the usual error of the 20 companies was four times the one of 2024.
const NEWEST_ERRORS: usize = 14;
/// Decimals of an error, which is a part of the revenue. Smaller differences do not make a method better.
const ERROR_DECIMALS: u32 = 6;
/// Digits of a forecast. More digits would look exact.
const DIGITS: u32 = 4;

/// A fiscal quarter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Quarter {
    /// Fiscal year.
    pub year: i16,
    /// From 1 to 4.
    pub quarter: u8,
}

impl Quarter {
    /// Returns the quarter of a column, if it is one.
    #[must_use]
    pub fn of(column: &Column) -> Option<Self> {
        match column.span {
            Span::Quarter(quarter) => Some(Self {
                year: column.year,
                quarter,
            }),
            _ => None,
        }
    }

    /// Returns the quarter some steps later.
    #[must_use]
    pub fn after(self, steps: usize) -> Self {
        (0..steps).fold(self, |at, _| match at.quarter {
            4.. => Self {
                year: at.year + 1,
                quarter: 1,
            },
            quarter => Self {
                year: at.year,
                quarter: quarter + 1,
            },
        })
    }
}

/// The newest quarters without a gap, as they were known on one day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    /// The day.
    pub day: Date,
    /// Currency of the amounts, or nothing without any quarter.
    pub unit: String,
    /// The quarters and their amounts, from the oldest to the newest. All amounts are above zero.
    pub quarters: Vec<(Quarter, Decimal)>,
}

impl Known {
    /// Takes the quarters of one measure from the statements of a day, see [`newest_quarters`].
    #[must_use]
    pub fn new(day: Date, statements: &Standardized, measure: usize) -> Self {
        let mut quarters = Vec::new();
        let mut unit = String::new();
        for (quarter, figure) in newest_quarters(statements, measure) {
            if let Some((value, currency)) = figure.number() {
                currency.clone_into(&mut unit);
                quarters.push((quarter, value));
            }
        }
        Self {
            day,
            unit,
            quarters,
        }
    }

    fn newest(&self) -> Option<Quarter> {
        self.quarters.last().map(|(quarter, _)| *quarter)
    }

    fn numbers(&self) -> Vec<f64> {
        let number = |(_, value): &(Quarter, Decimal)| value.to_f64().unwrap_or(f64::NAN);
        self.quarters.iter().map(number).collect()
    }
}

/// Returns the newest quarters without a gap with everything behind their amounts, from the oldest to the newest.
///
/// A missing quarter or another currency ends the list, because nothing may fill or convert it silently.
#[must_use]
pub fn newest_quarters(statements: &Standardized, measure: usize) -> Vec<(Quarter, &Figure)> {
    let mut quarters: Vec<(Quarter, &Figure)> = Vec::new();
    let mut currency = "";
    for column in &statements.columns {
        let Some(at) = Quarter::of(column) else {
            continue;
        };
        let figure = column.figures.get(measure);
        let Some((figure, unit)) = figure.and_then(|figure| match figure.number() {
            Some((value, unit)) if value > Decimal::ZERO => Some((figure, unit)),
            _ => None,
        }) else {
            quarters.clear();
            continue;
        };
        let follows = quarters.last().is_some_and(|(last, _)| last.after(1) == at);
        if !follows || unit != currency {
            quarters.clear();
            currency = unit;
        }
        quarters.push((at, figure));
    }
    quarters
}

/// Returns what was known of one measure on each day with a filing, from the oldest day to the newest one.
#[must_use]
pub fn known(standardizer: &Standardizer<'_>, measure: usize) -> Vec<Known> {
    let days = standardizer.dates();
    days.into_iter()
        .map(|day| Known::new(day, &standardizer.known_at(Some(day)), measure))
        .collect()
}

/// One forecast of the past next to the real number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Test {
    /// Day of the forecast.
    pub day: Date,
    /// The quarter that it forecasts.
    pub quarter: Quarter,
    /// Quarters ahead, from 1.
    pub step: usize,
    /// The method that was chosen on that day.
    pub method: Method,
    /// Its forecast.
    pub forecast: Decimal,
    /// The number as it first became public.
    pub actual: Decimal,
    /// Day on which it became public.
    pub published: Date,
    /// Distance between them as a part of the real number.
    pub error: Decimal,
    /// The same distance for each method, in the order of [`Method::ALL`].
    pub errors: [Decimal; Method::ALL.len()],
    /// The range that was known on that day, if there were enough errors.
    pub range: Option<Range>,
    /// Newest past errors of the step that were known on that day. The range uses them, if there is one.
    pub known_errors: usize,
}

/// Where 8 of 10 real numbers should be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    /// The lower end.
    pub low: Decimal,
    /// The upper end.
    pub high: Decimal,
}

impl Range {
    /// Tells whether a number is inside.
    #[must_use]
    pub fn holds(&self, value: Decimal) -> bool {
        self.low <= value && value <= self.high
    }
}

/// The forecast of one quarter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ahead {
    /// The quarter.
    pub quarter: Quarter,
    /// The forecast.
    pub value: Decimal,
    /// Its range. It is missing for all quarters when one of them has too few past errors.
    pub range: Option<Range>,
    /// Newest past errors of this step. The range uses them, if there is one.
    pub errors: usize,
}

/// How a method did in the past.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    /// The method.
    pub method: Method,
    /// Its average error as a part of the revenue, over the same tests as all others.
    pub error: Option<Decimal>,
}

/// A forecast with everything that explains it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forecast {
    /// Day of the newest filing that it uses.
    pub day: Date,
    /// Currency of the amounts.
    pub unit: String,
    /// The method with the smallest error in the past.
    pub method: Method,
    /// The numbers that the method found.
    pub parameters: Vec<(Parameter, Decimal)>,
    /// The quarters that were known, from the oldest to the newest.
    pub quarters: Vec<(Quarter, Decimal)>,
    /// The next quarters.
    pub ahead: Vec<Ahead>,
    /// All methods, in the order of [`Method::ALL`].
    pub scores: Vec<Score>,
    /// Average error of the whole process: choose a method on a day, and use it.
    pub error: Option<Decimal>,
    /// All tests of the past, from the oldest to the newest.
    pub tests: Vec<Test>,
}

/// Why there is no forecast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum NoForecast {
    /// The newest quarters without a gap are too few.
    TooFewQuarters {
        /// Quarters that there are.
        found: usize,
        /// Quarters that a forecast needs.
        needed: usize,
    },
}

impl Forecast {
    /// Explains the forecast of a quarter that is still ahead.
    ///
    /// `known` has the [`newest_quarters`] of the day of the forecast. Returns nothing if a quarter that the method used is not there.
    #[must_use]
    pub fn figure(&self, quarter: Quarter, known: &[(Quarter, &Figure)]) -> Option<Figure> {
        let ahead = self.ahead.iter().find(|one| one.quarter == quarter)?;
        let (first, next) = (self.quarters.first()?.0, self.ahead.first()?.quarter);
        let used = self.method.used(first, next, quarter);
        explain(known, &used, quarter, |period, inputs| Figure::Forecast {
            value: ahead.value,
            unit: self.unit.clone(),
            period,
            quarter,
            day: self.day,
            method: self.method,
            parameters: self.parameters.clone(),
            range: ahead.range,
            errors: ahead.errors,
            inputs,
        })
    }

    /// Returns the days in the past on which a forecast was made that has a real number now.
    #[must_use]
    pub fn days(&self) -> usize {
        let mut days: Vec<Date> = self.tests.iter().map(|test| test.day).collect();
        days.dedup();
        days.len()
    }
}

impl Test {
    /// Explains a forecast of the past.
    ///
    /// `known` has the [`newest_quarters`] as they were known on the day of the test.
    /// Returns nothing if they are not the quarters of the test.
    #[must_use]
    pub fn figure(&self, unit: &str, known: &[(Quarter, &Figure)]) -> Option<Figure> {
        let (first, newest) = (known.first()?.0, known.last()?.0);
        if newest.after(self.step) != self.quarter {
            return None;
        }
        let amounts: Option<Vec<f64>> = known
            .iter()
            .map(|(_, figure)| figure.number()?.0.to_f64())
            .collect();
        let fit = self.method.fit(&amounts?);
        let used = self.method.used(first, newest.after(1), self.quarter);
        explain(known, &used, self.quarter, |period, inputs| {
            Figure::Forecast {
                value: self.forecast,
                unit: unit.to_owned(),
                period,
                quarter: self.quarter,
                day: self.day,
                method: self.method,
                parameters: parameters(&fit),
                range: self.range,
                errors: self.known_errors,
                inputs,
            }
        })
    }
}

impl Method {
    /// Lists the quarters that the forecast of a quarter uses, from the oldest to the newest. `next` is the first
    /// quarter that was still ahead.
    fn used(self, first: Quarter, next: Quarter, quarter: Quarter) -> Vec<Quarter> {
        let all = std::iter::successors(Some(first), |one| Some(one.after(1)));
        let known: Vec<Quarter> = all.take_while(|one| *one < next).collect();
        match self {
            Self::LastYear => known
                .into_iter()
                .filter(|one| one.after(SEASONS) == quarter)
                .collect(),
            Self::LastYearWithChange => known[known.len().saturating_sub(2 * SEASONS)..].to_vec(),
            Self::HoltWinters | Self::Theta => known,
        }
    }
}

/// Finds the quarters that a forecast used, and the time that it is about.
fn explain(
    known: &[(Quarter, &Figure)],
    used: &[Quarter],
    quarter: Quarter,
    show: impl FnOnce(Period, Vec<Figure>) -> Figure,
) -> Option<Figure> {
    let find = |wanted: Quarter| {
        let found = known.iter().find(|(one, _)| *one == wanted);
        found.map(|(_, figure)| *figure)
    };
    let inputs: Option<Vec<Figure>> = used.iter().map(|one| find(*one).cloned()).collect();
    let before = used.iter().find(|one| one.after(SEASONS) == quarter)?;
    Some(show(find(*before)?.period().a_year_later(), inputs?))
}

fn parameters(fit: &Fit) -> Vec<(Parameter, Decimal)> {
    let numbers = fit.parameters.iter();
    numbers
        .map(|(parameter, value)| (*parameter, digits(*value)))
        .collect()
}

/// A forecast of the past that waits for its real numbers.
struct Open {
    day: Date,
    newest: Quarter,
    method: Method,
    values: [[f64; STEPS]; Method::ALL.len()],
    ranges: Option<[(f64, f64); STEPS]>,
    known_errors: [usize; STEPS],
}

/// Tests all methods in the past and forecasts the next quarters.
///
/// `states` has what was known on each day, from the oldest day to the newest one.
///
/// # Errors
///
/// Fails if the newest state has fewer than [`LEAST_QUARTERS`] quarters without a gap.
pub fn forecast(states: &[Known]) -> Result<Forecast, NoForecast> {
    let too_few = |found| NoForecast::TooFewQuarters {
        found,
        needed: LEAST_QUARTERS,
    };
    let now = states.last().ok_or(too_few(0))?;
    if now.quarters.len() < LEAST_QUARTERS {
        return Err(too_few(now.quarters.len()));
    }
    let tests = test(states);
    let numbers = now.numbers();
    let fits = Method::ALL.map(|method| method.fit(&numbers));
    let chosen = choose(&tests, &fits.each_ref().map(|fit| fit.values));
    let fit = &fits[place(chosen)];
    let ranges = ranges(&tests, &fit.values);
    let ahead = fit.values.iter().enumerate().map(|(index, value)| Ahead {
        quarter: now.quarters[now.quarters.len() - 1].0.after(index + 1),
        value: shown(*value, chosen),
        range: ranges.map(|all| range(all[index])),
        errors: newest_errors(&tests, index + 1).len(),
    });
    Ok(Forecast {
        day: now.day,
        unit: now.unit.clone(),
        method: chosen,
        ahead: ahead.collect(),
        parameters: parameters(fit),
        quarters: now.quarters.clone(),
        scores: Method::ALL
            .iter()
            .enumerate()
            .map(|(index, method)| Score {
                method: *method,
                error: average(tests.iter().map(|test| test.errors[index])),
            })
            .collect(),
        error: average(tests.iter().map(|test| test.error)),
        tests,
    })
}

/// Goes through the days and compares each forecast with the real numbers that came later.
fn test(states: &[Known]) -> Vec<Test> {
    let mut open: Vec<Open> = Vec::new();
    let mut seen: BTreeMap<Quarter, Decimal> = BTreeMap::new();
    let mut tests: Vec<Test> = Vec::new();
    let mut last: Option<Quarter> = None;
    let mut unit = "";
    for state in states {
        // An error between two currencies means nothing, so another currency starts the test again.
        if !state.unit.is_empty() && state.unit != unit {
            unit = &state.unit;
            open.clear();
            seen.clear();
            tests.clear();
            last = None;
        }
        // The first number that became public is the real one. Later versions can be on another basis.
        for (quarter, actual) in &state.quarters {
            if seen.contains_key(quarter) {
                continue;
            }
            seen.insert(*quarter, *actual);
            tests.extend(
                open.iter()
                    .filter_map(|one| one.compare(*quarter, *actual, state.day)),
            );
        }
        let newest = state.newest();
        if newest <= last {
            continue;
        }
        last = newest;
        let Some(newest) = newest.filter(|_| state.quarters.len() >= LEAST_QUARTERS) else {
            continue;
        };
        let numbers = state.numbers();
        let values = Method::ALL.map(|method| method.fit(&numbers).values);
        let method = choose(&tests, &values);
        open.push(Open {
            day: state.day,
            newest,
            method,
            ranges: ranges(&tests, &values[place(method)]),
            known_errors: std::array::from_fn(|index| newest_errors(&tests, index + 1).len()),
            values,
        });
    }
    tests.sort_by_key(|test| (test.day, test.step));
    tests
}

impl Open {
    fn compare(&self, quarter: Quarter, actual: Decimal, published: Date) -> Option<Test> {
        let step = (1..=STEPS).find(|step| self.newest.after(*step) == quarter)?;
        let real = actual.to_f64()?;
        let error = |value: f64| rounded(libm::fabs(real - value) / real);
        let values = self.values.map(|values| values[step - 1]);
        let chosen = place(self.method);
        Some(Test {
            day: self.day,
            quarter,
            step,
            method: self.method,
            forecast: shown(values[chosen], self.method),
            actual,
            published,
            error: error(values[chosen]),
            errors: values.map(error),
            range: self.ranges.map(|all| range(all[step - 1])),
            known_errors: self.known_errors[step - 1],
        })
    }
}

fn place(method: Method) -> usize {
    Method::ALL
        .iter()
        .position(|one| *one == method)
        .unwrap_or_default()
}

fn of_step(tests: &[Test], step: usize) -> impl Iterator<Item = &Test> {
    tests.iter().filter(move |test| test.step == step)
}

/// Chooses the method with the smallest average error. "Same as last year" wins a tie, and it is the choice
/// until every step has a past error.
///
/// `values` has the next quarters of each method. A method that falls to zero or below cannot be the choice, because
/// revenue cannot. Theta can do it, because it adds a line.
fn choose(tests: &[Test], values: &[[f64; STEPS]; Method::ALL.len()]) -> Method {
    if (1..=STEPS).any(|step| of_step(tests, step).count() < LEAST_KNOWN) {
        return Method::LastYear;
    }
    let error = |method: &Method| average(tests.iter().map(|test| test.errors[place(*method)]));
    // `min_by_key` returns the first one of equal methods.
    Method::ALL
        .into_iter()
        .filter(|method| values[place(*method)].iter().all(|value| *value > 0.0))
        .min_by_key(error)
        .unwrap_or(Method::LastYear)
}

/// Returns how far the process was from the newest real numbers of a step, as logarithms.
fn newest_errors(tests: &[Test], step: usize) -> Vec<f64> {
    let all: Vec<&Test> = of_step(tests, step).collect();
    all[all.len().saturating_sub(NEWEST_ERRORS)..]
        .iter()
        .map(
            |test| match (test.forecast.to_f64(), test.actual.to_f64()) {
                (Some(forecast), Some(actual)) => distance(forecast, actual),
                _ => f64::NAN,
            },
        )
        .collect()
}

/// Finds a range for each step from the errors of the whole process.
///
/// The errors are factors, so the range is never below zero and always holds the forecast.
fn ranges(tests: &[Test], values: &[f64; STEPS]) -> Option<[(f64, f64); STEPS]> {
    let mut found = [(0.0, 0.0); STEPS];
    for (index, value) in values.iter().enumerate() {
        let mut distances = newest_errors(tests, index + 1);
        if distances.len() < LEAST_ERRORS || distances.iter().any(|distance| !distance.is_finite())
        {
            return None;
        }
        distances.sort_by(f64::total_cmp);
        // One more than the number of errors, because the next one also has a place in the order.
        let rank = ((distances.len() + 1) * HELD.0).div_ceil(HELD.1);
        let widest = factor(distances[rank.min(distances.len()) - 1]);
        found[index] = (value / widest, value * widest);
    }
    Some(found)
}

fn range((low, high): (f64, f64)) -> Range {
    Range {
        low: digits(low),
        high: digits(high),
    }
}

fn average(errors: impl Iterator<Item = Decimal>) -> Option<Decimal> {
    let (sum, count) = errors.fold((Decimal::ZERO, 0_u32), |(sum, count), error| {
        (sum + error, count + 1)
    });
    (count > 0).then(|| (sum / Decimal::from(count)).round_dp(ERROR_DECIMALS))
}

fn rounded(value: f64) -> Decimal {
    Decimal::from_f64(value)
        .unwrap_or(Decimal::MAX)
        .round_dp(ERROR_DECIMALS)
}

/// A calculated forecast has few digits. The number of last year stays as it was reported.
fn shown(value: f64, method: Method) -> Decimal {
    if method == Method::LastYear {
        return Decimal::from_f64(value).unwrap_or_default().normalize();
    }
    digits(value)
}

fn digits(value: f64) -> Decimal {
    let exact = Decimal::from_f64(value).unwrap_or_default();
    exact.round_sf(DIGITS).unwrap_or(exact).normalize()
}

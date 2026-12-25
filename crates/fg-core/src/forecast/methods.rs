//! The methods of a forecast. Each one sees only a list of numbers, from the oldest to the newest quarter.
//!
//! All of them are plain arithmetic with `libm`, so the same numbers give the same forecast on every device.

use libm::{exp, fabs, log, pow};
use serde::{Deserialize, Serialize};

use super::{SEASONS, STEPS};

/// Quarters that the starting values of the smoothing use for its line. It is the number of the reference:
/// Hyndman and others, "Forecasting with exponential smoothing" (2008), section 2.6.1.
const FIRST_LINE: usize = 10;
/// Years at most that the starting seasons use, from the same reference.
const FIRST_YEARS: usize = 5;
/// Limits of the damping of the trend. With less the trend is gone at once, and with more it never ends.
const DAMPING: (f64, f64) = (0.8, 0.98);
/// First values that the search for the weights tries.
const WEIGHTS: [f64; 6] = [0.02, 0.1, 0.3, 0.5, 0.7, 0.9];
/// First values that the search for the damping tries.
const DAMPINGS: [f64; 3] = [0.8, 0.9, 0.98];
/// The best first values from which the search goes on.
const STARTS: usize = 6;
/// Size of the first move of the search and of the last one.
const MOVES: (f64, f64) = (0.08, 1e-5);

/// A way to forecast the next quarters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// The same quarter of last year.
    LastYear,
    /// The same quarter of last year with the average change of the last four quarters.
    LastYearWithChange,
    /// Damped exponential smoothing with seasons, on the logarithm.
    HoltWinters,
    /// The Theta method of Assimakopoulos and Nikolopoulos (2000), on numbers without their seasons, in the simple
    /// form of Hyndman and Billah (2003).
    Theta,
}

/// A number that a method found or used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Parameter {
    /// Average change against the same quarter of the year before.
    Change,
    /// Weight of the newest quarter in the level.
    Level,
    /// Weight of the newest change of the level in the trend.
    Trend,
    /// Weight of the newest year in the seasons.
    Season,
    /// Part of the trend that stays after each quarter.
    Damping,
    /// Change of the long line in each quarter.
    Slope,
}

/// What a method gives for the next quarters.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    /// The next quarters.
    pub values: [f64; STEPS],
    /// The numbers that the method found.
    pub parameters: Vec<(Parameter, f64)>,
}

impl Method {
    /// All methods. On a tie, the first one wins.
    pub const ALL: [Self; 4] = [
        Self::LastYear,
        Self::LastYearWithChange,
        Self::HoltWinters,
        Self::Theta,
    ];

    /// Forecasts the quarters after a list of at least [`super::LEAST_QUARTERS`] positive numbers.
    #[must_use]
    pub fn fit(self, history: &[f64]) -> Fit {
        match self {
            Self::LastYear => Fit {
                values: last_year(history),
                parameters: Vec::new(),
            },
            Self::LastYearWithChange => {
                let change = average_change(history);
                Fit {
                    values: last_year(history).map(|value| value * change),
                    parameters: vec![(Parameter::Change, change - 1.0)],
                }
            }
            Self::HoltWinters => {
                let logarithms: Vec<f64> = history.iter().map(|value| log(*value)).collect();
                let smoothing = Smoothing::of(&logarithms);
                let weights = smoothing.search(&logarithms);
                let [level, trend, season, damping] = weights;
                Fit {
                    values: smoothing.run(&logarithms, weights).next.map(exp),
                    parameters: vec![
                        (Parameter::Level, level),
                        (Parameter::Trend, trend),
                        (Parameter::Season, season),
                        (Parameter::Damping, damping),
                    ],
                }
            }
            Self::Theta => {
                let theta = Theta::of(history);
                let weight = theta.search();
                Fit {
                    values: theta.run(weight),
                    parameters: vec![
                        (Parameter::Level, weight),
                        (Parameter::Slope, theta.slope / 2.0),
                    ],
                }
            }
        }
    }
}

fn last_year(history: &[f64]) -> [f64; STEPS] {
    let year = &history[history.len() - SEASONS..];
    std::array::from_fn(|step| year[step % SEASONS])
}

/// The average of the last four quarters, each divided by the same quarter of the year before.
fn average_change(history: &[f64]) -> f64 {
    let newest = &history[history.len() - SEASONS..];
    let older = &history[history.len() - 2 * SEASONS..];
    let changes = newest.iter().zip(older).map(|(new, old)| new / old);
    changes.sum::<f64>() / count(SEASONS)
}

/// Averages of one year around each quarter. The first and the last half year have none.
fn averages(values: &[f64]) -> Vec<f64> {
    values
        .windows(SEASONS + 1)
        .map(|part| {
            let inner: f64 = part[1..SEASONS].iter().sum();
            (inner + f64::midpoint(part[0], part[SEASONS])) / count(SEASONS)
        })
        .collect()
}

/// The average of each season of a list that starts at a given season.
fn by_season(values: impl Iterator<Item = f64>, first: usize) -> [f64; SEASONS] {
    let mut sums = [(0.0, 0_usize); SEASONS];
    for (place, value) in values.enumerate() {
        let sum = &mut sums[(place + first) % SEASONS];
        sum.0 += value;
        sum.1 += 1;
    }
    sums.map(|(sum, number)| sum / count(number))
}

/// The line that fits numbers best, as its value at place 0 and its change per place.
fn line(values: &[f64]) -> (f64, f64) {
    let middle = (count(values.len()) - 1.0) / 2.0;
    let average = values.iter().sum::<f64>() / count(values.len());
    let (mut over, mut under) = (0.0, 0.0);
    for (place, value) in values.iter().enumerate() {
        let distance = count(place) - middle;
        over += distance * (value - average);
        under += distance * distance;
    }
    let slope = over / under;
    (average - slope * middle, slope)
}

/// Turns a small number of quarters into a number for calculations.
fn count(number: usize) -> f64 {
    f64::from(u32::try_from(number).unwrap_or(u32::MAX))
}

/// Exponential smoothing with a damped trend and seasons that are added.
#[derive(Clone, Copy, Debug)]
pub(super) struct Smoothing {
    pub(super) level: f64,
    pub(super) trend: f64,
    pub(super) seasons: [f64; SEASONS],
}

/// What a smoothing gives with one set of weights.
#[derive(Clone, Copy, Debug)]
pub(super) struct Run {
    /// Sum of the squared errors of one quarter ahead.
    pub(super) error: f64,
    pub(super) next: [f64; STEPS],
}

impl Smoothing {
    /// Finds the starting values. They depend only on the first years, never on the weights.
    ///
    /// The seasons are the average distance to the averages of one year. The level and the trend are the line
    /// through the first 10 quarters without their seasons.
    pub(super) fn of(values: &[f64]) -> Self {
        let years = FIRST_YEARS.min(values.len() / SEASONS);
        let first = &values[..years * SEASONS];
        let around = averages(first);
        let half = SEASONS / 2;
        let distances = around
            .iter()
            .zip(&first[half..])
            .map(|(a, value)| value - a);
        let raw = by_season(distances, half);
        let middle = raw.iter().sum::<f64>() / count(SEASONS);
        let seasons = raw.map(|season| season - middle);
        let without: Vec<f64> = first
            .iter()
            .take(FIRST_LINE)
            .enumerate()
            .map(|(place, value)| value - seasons[place % SEASONS])
            .collect();
        let (start, trend) = line(&without);
        Self {
            // The level belongs to the quarter before the first one.
            level: start - trend,
            trend,
            seasons,
        }
    }

    /// Walks through the numbers with weights of the level, the trend, the seasons and the damping.
    pub(super) fn run(&self, values: &[f64], weights: [f64; 4]) -> Run {
        let [of_level, of_trend, of_season, damping] = weights;
        let Self {
            mut level,
            mut trend,
            mut seasons,
        } = *self;
        let mut error = 0.0;
        for (place, value) in values.iter().enumerate() {
            let season = &mut seasons[place % SEASONS];
            let before = level;
            let line = level + damping * trend;
            let miss = value - line - *season;
            error += miss * miss;
            level = of_level * (value - *season) + (1.0 - of_level) * line;
            trend = of_trend * (level - before) + (1.0 - of_trend) * damping * trend;
            *season = of_season * (value - line) + (1.0 - of_season) * *season;
        }
        let mut damped = 0.0;
        let mut part = 1.0;
        let next = std::array::from_fn(|step| {
            part *= damping;
            damped += part;
            level + damped * trend + seasons[(values.len() + step) % SEASONS]
        });
        Run { error, next }
    }

    /// Finds the weights with the smallest squared error.
    ///
    /// It tries a fixed grid, and moves from the best places in smaller and smaller steps.
    pub(super) fn search(&self, values: &[f64]) -> [f64; 4] {
        let mut starts = Vec::new();
        for level in WEIGHTS {
            for trend in WEIGHTS {
                for season in WEIGHTS {
                    for damping in DAMPINGS {
                        let weights = [level, trend, season, damping];
                        starts.push((self.run(values, weights).error, weights));
                    }
                }
            }
        }
        let limits = [(0.0, 1.0), (0.0, 1.0), (0.0, 1.0), DAMPING];
        best_of(starts, limits, |weights| self.run(values, weights).error)
    }
}

/// Goes on from the best starts and returns the best place of all.
fn best_of<const N: usize>(
    mut starts: Vec<(f64, [f64; N])>,
    limits: [(f64, f64); N],
    error: impl Fn([f64; N]) -> f64,
) -> [f64; N] {
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = starts[0];
    for start in starts.into_iter().take(STARTS) {
        let found = descend(start, limits, &error);
        if found.0 < best.0 {
            best = found;
        }
    }
    best.1
}

/// Moves one weight at a time while the error falls, and halves the move when no weight helps.
fn descend<const N: usize>(
    start: (f64, [f64; N]),
    limits: [(f64, f64); N],
    error: impl Fn([f64; N]) -> f64,
) -> (f64, [f64; N]) {
    let (mut least, mut place) = start;
    let mut size = MOVES.0;
    while size > MOVES.1 {
        let mut helped = false;
        for (index, (low, high)) in limits.into_iter().enumerate() {
            for move_by in [size, -size] {
                let mut next = place;
                next[index] = (place[index] + move_by).clamp(low, high);
                let found = error(next);
                if found < least {
                    (least, place, helped) = (found, next, true);
                }
            }
        }
        if !helped {
            size /= 2.0;
        }
    }
    (least, place)
}

/// Numbers without their seasons, for the Theta method.
#[derive(Clone, Debug)]
pub(super) struct Theta {
    /// Factors of the seasons, from the season of the first number.
    pub(super) seasons: [f64; SEASONS],
    /// The numbers divided by their seasons.
    pub(super) without: Vec<f64>,
    /// Change of the long line in each quarter.
    pub(super) slope: f64,
}

impl Theta {
    /// Removes the seasons, which are the average quotient with the average of one year around each quarter.
    pub(super) fn of(history: &[f64]) -> Self {
        let half = SEASONS / 2;
        let around = averages(history);
        let parts = around
            .iter()
            .zip(&history[half..])
            .map(|(a, value)| value / a);
        let raw = by_season(parts, half);
        let middle = raw.iter().sum::<f64>() / count(SEASONS);
        let seasons = raw.map(|season| season / middle);
        let without: Vec<f64> = history
            .iter()
            .enumerate()
            .map(|(place, value)| value / seasons[place % SEASONS])
            .collect();
        let (_, slope) = line(&without);
        Self {
            seasons,
            without,
            slope,
        }
    }

    /// Finds the weight of the level with the smallest squared error of one quarter ahead.
    pub(super) fn search(&self) -> f64 {
        let error = |[weight]: [f64; 1]| level(&self.without, weight).0;
        let starts = WEIGHTS.map(|weight| (error([weight]), [weight]));
        let [weight] = best_of(starts.to_vec(), [(LEAST_WEIGHT, 1.0)], error);
        weight
    }

    /// Smoothing of the level, plus half the slope of the long line.
    pub(super) fn run(&self, weight: f64) -> [f64; STEPS] {
        let last = level(&self.without, weight).1;
        let quarters = count(self.without.len());
        // The smoothing stays behind the line by this many quarters.
        let behind = (1.0 - pow(1.0 - weight, quarters)) / weight;
        std::array::from_fn(|step| {
            let line = self.slope / 2.0 * (count(step) + behind);
            (last + line) * self.seasons[(self.without.len() + step) % SEASONS]
        })
    }
}

/// The smallest weight of the level. With zero, the level would never move and the line has no meaning.
const LEAST_WEIGHT: f64 = 0.001;

/// Simple smoothing from the first number: the squared error, and the level after the last number.
pub(super) fn level(values: &[f64], weight: f64) -> (f64, f64) {
    let mut level = values[0];
    let mut error = 0.0;
    for value in values {
        let miss = value - level;
        error += miss * miss;
        level += weight * miss;
    }
    (error, level)
}

/// Distance between a forecast and the real number, on the logarithm. It is the same up and down.
pub(super) fn distance(forecast: f64, actual: f64) -> f64 {
    fabs(log(actual / forecast))
}

/// Turns a distance into the factor that it means.
pub(super) fn factor(distance: f64) -> f64 {
    exp(distance)
}

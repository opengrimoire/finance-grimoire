use jiff::ToSpan;
use jiff::civil::{Date, date};
use rust_decimal::Decimal;
use serde::Deserialize;

use super::methods::{Smoothing, Theta, level};
use super::{
    Forecast, Known, LEAST_ERRORS, LEAST_QUARTERS, Method, NEWEST_ERRORS, NoForecast, Parameter,
    Quarter, STEPS, Test, choose, forecast, place, ranges,
};
use crate::figure::{Figure, Given};
use crate::period::Period;

/// Results of `statsmodels`, made by `pipeline/forecast_references.py`.
const REFERENCES: &str = include_str!("../../tests/fixtures/forecast_references.json");
/// A fitted error may be this much above the one of the reference.
const WORST_FIT: f64 = 1.01;

#[derive(Deserialize)]
struct References {
    series: Vec<Reference>,
}

#[derive(Deserialize)]
struct Reference {
    company: String,
    history: Vec<f64>,
    holt_winters: Smoothed,
    theta: ThetaResult,
}

#[derive(Deserialize)]
struct Smoothed {
    fixed: Weighted,
    best: Weighted,
}

#[derive(Deserialize)]
struct Weighted {
    weights: [f64; 4],
    error: f64,
    next: [f64; STEPS],
}

#[derive(Deserialize)]
struct ThetaResult {
    weight: f64,
    next: [f64; STEPS],
}

fn references() -> Vec<Reference> {
    let references: References = serde_json::from_str(REFERENCES).unwrap();
    assert_eq!(references.series.len(), 5);
    references.series
}

/// Tells whether two numbers differ by less than a part of the second one.
fn near(found: f64, expected: f64, part: f64) -> bool {
    (found - expected).abs() <= expected.abs() * part
}

fn all_near(found: [f64; STEPS], expected: [f64; STEPS], part: f64) -> bool {
    found.iter().zip(expected).all(|(a, b)| near(*a, b, part))
}

fn logarithms(history: &[f64]) -> Vec<f64> {
    history.iter().map(|value| libm::log(*value)).collect()
}

/// Deterministic amounts with growth, seasons and something that no method can know.
fn amounts(number: usize) -> Vec<Decimal> {
    let seasons = [90, 100, 95, 130];
    (0..number)
        .map(|place| {
            let growth = i64::try_from(place).unwrap() * 3 + 100;
            let surprise = i64::try_from(place * place * 7 % 11).unwrap();
            Decimal::from(growth * (seasons[place % 4] + surprise))
        })
        .collect()
}

fn day(place: usize) -> Date {
    let days = i64::try_from(place * 91).unwrap();
    date(2010, 1, 15).checked_add(days.days()).unwrap()
}

/// What is known when each quarter becomes public, from the first one on.
fn states(amounts: &[Decimal]) -> Vec<Known> {
    let first = Quarter {
        year: 2010,
        quarter: 1,
    };
    let all: Vec<(Quarter, Decimal)> = amounts
        .iter()
        .enumerate()
        .map(|(place, amount)| (first.after(place), *amount))
        .collect();
    (1..=all.len())
        .map(|known| Known {
            day: day(known),
            unit: "USD".to_owned(),
            quarters: all[..known].to_vec(),
        })
        .collect()
}

fn made(amounts: &[Decimal]) -> Forecast {
    forecast(&states(amounts)).unwrap()
}

#[test]
fn smoothing_with_fixed_weights_gives_the_results_of_the_reference() {
    for one in references() {
        let history = logarithms(&one.history);
        let expected = one.holt_winters.fixed;
        let run = Smoothing::of(&history).run(&history, expected.weights);
        assert!(near(run.error, expected.error, 1e-6), "{}", one.company);
        assert!(
            all_near(run.next.map(libm::exp), expected.next, 1e-6),
            "{}",
            one.company
        );
    }
}

#[test]
fn smoothing_with_the_weights_of_the_reference_gives_its_forecast() {
    for one in references() {
        let history = logarithms(&one.history);
        let expected = one.holt_winters.best;
        let run = Smoothing::of(&history).run(&history, expected.weights);
        assert!(near(run.error, expected.error, 1e-6), "{}", one.company);
        assert!(
            all_near(run.next.map(libm::exp), expected.next, 1e-6),
            "{}",
            one.company
        );
    }
}

#[test]
fn the_search_is_not_worse_than_the_one_of_the_reference() {
    for one in references() {
        let history = logarithms(&one.history);
        let smoothing = Smoothing::of(&history);
        let found = smoothing.run(&history, smoothing.search(&history)).error;
        let expected = one.holt_winters.best.error;
        assert!(
            found <= expected * WORST_FIT,
            "{}: {found} against {expected}",
            one.company
        );
    }
}

#[test]
fn theta_gives_the_results_of_the_reference() {
    for one in references() {
        let theta = Theta::of(&one.history);
        let expected = one.theta;
        assert!(
            all_near(theta.run(expected.weight), expected.next, 1e-6),
            "{}",
            one.company
        );
        let ours = level(&theta.without, theta.search()).0;
        let theirs = level(&theta.without, expected.weight).0;
        assert!(ours <= theirs * WORST_FIT, "{}", one.company);
    }
}

#[test]
fn last_year_repeats_its_quarters_with_or_without_the_change() {
    let history = [50.0, 60.0, 70.0, 80.0, 100.0, 100.0, 100.0, 100.0]
        .iter()
        .chain(&[110.0, 130.0, 90.0, 110.0])
        .copied()
        .collect::<Vec<f64>>();
    let same = Method::LastYear.fit(&history);
    assert!(all_near(same.values, [110.0, 130.0, 90.0, 110.0], 1e-12));
    assert!(same.parameters.is_empty());
    // The changes are 10, 30, -10 and 10%.
    let changed = Method::LastYearWithChange.fit(&history);
    assert!(all_near(changed.values, [121.0, 143.0, 99.0, 121.0], 1e-12));
    let [(parameter, change)] = changed.parameters[..] else {
        panic!("one parameter");
    };
    assert_eq!(parameter, Parameter::Change);
    assert!(near(change, 0.1, 1e-12));
}

#[test]
fn a_quarter_follows_the_fourth_one_of_the_year_before() {
    let at = Quarter {
        year: 2025,
        quarter: 3,
    };
    let of = |year, quarter| Quarter { year, quarter };
    assert_eq!(at.after(0), at);
    assert_eq!(at.after(1), of(2025, 4));
    assert_eq!(at.after(2), of(2026, 1));
    assert_eq!(at.after(6), of(2027, 1));
}

#[test]
fn the_same_numbers_give_the_same_forecast() {
    let amounts = amounts(44);
    assert_eq!(made(&amounts), made(&amounts));
}

#[test]
fn a_later_number_does_not_change_an_earlier_test() {
    let before = amounts(48);
    let changed_at = 40;
    let mut after = before.clone();
    for amount in &mut after[changed_at..] {
        *amount *= Decimal::from(3);
    }
    let (before, after) = (made(&before), made(&after));
    assert_ne!(before.ahead, after.ahead);

    // Everything that was decided before the first changed number was public.
    let decided = |made: &Forecast| -> Vec<_> {
        let tests = made.tests.iter().filter(|test| test.day <= day(changed_at));
        tests
            .map(|test| {
                (
                    test.day,
                    test.quarter,
                    test.method,
                    test.forecast,
                    test.range,
                )
            })
            .collect()
    };
    assert!(!decided(&before).is_empty());
    assert_eq!(decided(&before), decided(&after));

    // The errors of the quarters that did not change.
    let known = |made: &Forecast| -> Vec<Test> {
        let last = states(&amounts(changed_at))[changed_at - 1].quarters[changed_at - 1].0;
        let tests = made.tests.iter().filter(|test| test.quarter <= last);
        tests.cloned().collect()
    };
    assert!(!known(&before).is_empty());
    assert_eq!(known(&before), known(&after));
}

#[test]
fn the_newest_days_do_not_change_the_forecast_of_an_earlier_day() {
    let amounts = amounts(48);
    let states = states(&amounts);
    let all = forecast(&states).unwrap();
    for known in LEAST_QUARTERS + 5..states.len() {
        let then = forecast(&states[..known]).unwrap();
        let made: Vec<&Test> = all
            .tests
            .iter()
            .filter(|test| test.day == states[known - 1].day)
            .collect();
        for (ahead, test) in then.ahead.iter().zip(made) {
            assert_eq!(ahead.quarter, test.quarter);
            assert_eq!(ahead.value, test.forecast);
            assert_eq!(ahead.range, test.range);
            assert_eq!(then.method, test.method);
        }
    }
}

#[test]
fn a_test_compares_with_the_first_number_that_was_public() {
    let amounts = amounts(30);
    let mut states = states(&amounts);
    let place = 26;
    let restated = amounts[place] * Decimal::from(2);
    for state in &mut states[place + 1..] {
        state.quarters[place].1 = restated;
    }
    let quarter = states[place].quarters[place].0;
    let made = forecast(&states).unwrap();
    let mut tests = made.tests.iter().filter(|test| test.quarter == quarter);
    assert!(tests.all(|test| test.actual == amounts[place]));
}

#[test]
fn an_amended_filing_makes_no_new_test() {
    let amounts = amounts(30);
    let once = states(&amounts);
    let mut twice = once.clone();
    let mut again = once[25].clone();
    again.day = again.day.checked_add(5.days()).unwrap();
    twice.insert(26, again);
    assert_eq!(forecast(&once).unwrap(), forecast(&twice).unwrap());
}

#[test]
fn the_same_as_last_year_wins_a_tie() {
    // Every year is equal, so no method can be better.
    let same: Vec<Decimal> = (0..40)
        .map(|place| Decimal::from([90, 100, 95, 130][place % 4]))
        .collect();
    let made = made(&same);
    assert_eq!(made.method, Method::LastYear);
    assert_eq!(made.error, Some(Decimal::ZERO));
    assert!(
        made.tests
            .iter()
            .all(|test| test.method == Method::LastYear && test.error.is_zero())
    );
    let values: Vec<Decimal> = made.ahead.iter().map(|ahead| ahead.value).collect();
    assert_eq!(values, same[..4]);
}

#[test]
fn a_method_needs_a_past_error_of_every_step() {
    let made = made(&amounts(40));
    let three_steps: Vec<Test> = made
        .tests
        .iter()
        .filter(|test| test.step < STEPS)
        .cloned()
        .collect();
    let values = [[1.0; STEPS]; Method::ALL.len()];
    assert_eq!(choose(&three_steps, &values), Method::LastYear);
    assert_ne!(choose(&made.tests, &values), Method::LastYear);
}

#[test]
fn a_method_that_falls_below_zero_is_not_the_choice() {
    let falling: Vec<f64> = (0..24).map(|place| 1000.0 * 0.8_f64.powi(place)).collect();
    let mut values = Method::ALL.map(|method| method.fit(&falling).values);
    assert!(
        values[place(Method::Theta)]
            .iter()
            .any(|value| *value < 0.0)
    );

    let mut tests: Vec<Test> = (1..=STEPS)
        .map(|step| missed(step, 0, Decimal::ONE_HUNDRED))
        .collect();
    for test in &mut tests {
        test.errors = [Decimal::ONE; Method::ALL.len()];
        test.errors[place(Method::Theta)] = Decimal::ZERO;
    }
    assert_eq!(choose(&tests, &values), Method::LastYear);
    values[place(Method::Theta)] = [1.0; STEPS];
    assert_eq!(choose(&tests, &values), Method::Theta);
}

#[test]
fn another_currency_starts_the_test_again() {
    let mut states = states(&amounts(60));
    for state in &mut states[..30] {
        "MXN".clone_into(&mut state.unit);
    }
    let made = forecast(&states).unwrap();
    assert_eq!(made.unit, "USD");
    assert_eq!(
        made.tests.first().map(|test| test.day),
        Some(states[30].day)
    );
    assert!(made.tests.iter().all(|test| test.published > test.day));
}

#[test]
fn all_methods_have_the_same_tests() {
    let made = made(&amounts(40));
    let count = Decimal::from(made.tests.len());
    for (index, score) in made.scores.iter().enumerate() {
        assert_eq!(score.method, Method::ALL[index]);
        let sum: Decimal = made.tests.iter().map(|test| test.errors[index]).sum();
        assert_eq!(score.error, Some((sum / count).round_dp(6)));
    }
    let sum: Decimal = made.tests.iter().map(|test| test.error).sum();
    assert_eq!(made.error, Some((sum / count).round_dp(6)));
    // The day of quarter 20 is the first test, and the one of quarter 39 the last with a number.
    assert_eq!(made.days(), 20);
}

/// A test of the past with a forecast of 100 and a real number.
fn missed(step: usize, place: usize, actual: Decimal) -> Test {
    Test {
        day: day(place),
        quarter: Quarter {
            year: 2010,
            quarter: 1,
        }
        .after(place),
        step,
        method: Method::LastYear,
        forecast: Decimal::ONE_HUNDRED,
        actual,
        published: day(place + step),
        error: Decimal::ZERO,
        errors: [Decimal::ZERO; 4],
        range: None,
        known_errors: 0,
    }
}

/// Quarters of a company with these amounts, as the statements have them.
fn figures(amounts: &[Decimal]) -> Vec<(Quarter, Figure)> {
    let first = Quarter {
        year: 2010,
        quarter: 1,
    };
    let figure = |(place, amount): (usize, &Decimal)| {
        let quarter = first.after(place);
        let month = i8::try_from(quarter.quarter).unwrap() * 3;
        let start = date(quarter.year, month - 2, 1);
        let given = Figure::Given {
            value: *amount,
            unit: "USD".to_owned(),
            period: Period {
                end: start.checked_add(2.months()).unwrap().last_of_month(),
                start: Some(start),
            },
            origin: Given::Days,
            address: None,
        };
        (quarter, given)
    };
    amounts.iter().enumerate().map(figure).collect()
}

fn borrowed(known: &[(Quarter, Figure)]) -> Vec<(Quarter, &Figure)> {
    known.iter().map(|(at, figure)| (*at, figure)).collect()
}

/// The quarters that a forecast lists as its inputs, by the amount of each one.
fn inputs(figure: &Figure) -> Vec<Decimal> {
    let Figure::Forecast { inputs, .. } = figure else {
        panic!("not a forecast");
    };
    inputs.iter().map(|one| one.number().unwrap().0).collect()
}

#[test]
fn a_forecast_names_the_quarters_that_its_method_used() {
    let amounts = amounts(24);
    let known = figures(&amounts);
    let mut made = made(&amounts);
    let third = made.ahead[2].quarter;
    for (method, used) in [
        (Method::LastYear, &amounts[22..23]),
        (Method::LastYearWithChange, &amounts[16..]),
        (Method::HoltWinters, &amounts[..]),
        (Method::Theta, &amounts[..]),
    ] {
        made.method = method;
        let figure = made.figure(third, &borrowed(&known)).unwrap();
        assert_eq!(inputs(&figure), used, "{method:?}");
        assert_eq!(figure.number(), Some((made.ahead[2].value, "USD")));
        // The 24 quarters end in 2015, so the third one ahead is the third one of 2016.
        let expected = Period {
            start: Some(date(2016, 7, 1)),
            end: date(2016, 9, 30),
        };
        assert_eq!(figure.period(), expected);
    }
    // A quarter that is not ahead, and quarters of another day.
    assert_eq!(made.figure(third.after(2), &borrowed(&known)), None);
    assert_eq!(made.figure(third, &borrowed(&known[1..])), None);
}

#[test]
fn a_forecast_of_the_past_explains_itself_with_the_quarters_of_its_day() {
    let amounts = amounts(40);
    let made = made(&amounts);
    let mut parameters_seen = false;
    for test in &made.tests {
        let newest = (0..40).find(|place| day(place + 1) == test.day).unwrap();
        let then = figures(&amounts[..=newest]);
        let figure = test.figure("USD", &borrowed(&then)).unwrap();
        assert_eq!(figure.number(), Some((test.forecast, "USD")));
        let Figure::Forecast {
            method, parameters, ..
        } = &figure
        else {
            panic!("not a forecast");
        };
        assert_eq!(*method, test.method);
        assert_eq!(parameters.is_empty(), *method == Method::LastYear);
        parameters_seen |= !parameters.is_empty();
        // One quarter more is another day.
        assert_eq!(
            test.figure("USD", &borrowed(&figures(&amounts[..newest]))),
            None
        );
    }
    assert!(parameters_seen);
}

#[test]
fn a_range_uses_the_newest_errors_and_leaves_two_of_ten_out() {
    // Two old errors are huge, and the newest 14 are 1 to 14% up.
    let tests: Vec<Test> = (1..=STEPS)
        .flat_map(|step| {
            let old = [900, 800].map(Decimal::from);
            let new = (101..=114).map(Decimal::from);
            old.into_iter()
                .chain(new)
                .enumerate()
                .map(move |(place, actual)| missed(step, place, actual))
        })
        .collect();
    let found = ranges(&tests, &[200.0; STEPS]).unwrap();
    // The twelfth of 14 is 12%.
    for (low, high) in found {
        assert!(near(high, 224.0, 1e-9));
        assert!(near(low, 200.0 / 1.12, 1e-9));
    }
    assert_eq!(NEWEST_ERRORS, 14);
}

#[test]
fn no_quarter_has_a_range_when_one_step_has_too_few_errors() {
    let tests = |last_step: usize| -> Vec<Test> {
        (1..=STEPS)
            .flat_map(|step| {
                let number = if step == STEPS { last_step } else { 20 };
                (0..number).map(move |place| missed(step, place, Decimal::from(110)))
            })
            .collect()
    };
    assert!(ranges(&tests(LEAST_ERRORS - 1), &[1.0; STEPS]).is_none());
    assert!(ranges(&tests(LEAST_ERRORS), &[1.0; STEPS]).is_some());
}

#[test]
fn a_short_history_gives_no_forecast() {
    let short = states(&amounts(LEAST_QUARTERS - 1));
    let expected = NoForecast::TooFewQuarters {
        found: LEAST_QUARTERS - 1,
        needed: LEAST_QUARTERS,
    };
    assert_eq!(forecast(&short), Err(expected));
    let none = NoForecast::TooFewQuarters {
        found: 0,
        needed: LEAST_QUARTERS,
    };
    assert_eq!(forecast(&[]), Err(none));

    // With exactly enough there is a forecast, but nothing to compare it with.
    let first = made(&amounts(LEAST_QUARTERS));
    assert_eq!(first.method, Method::LastYear);
    assert_eq!(first.error, None);
    assert!(first.tests.is_empty());
    assert!(first.ahead.iter().all(|ahead| ahead.range.is_none()));
}

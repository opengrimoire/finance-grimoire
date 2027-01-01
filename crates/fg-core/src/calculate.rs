//! Calculates figures from other figures, and keeps the way back to them.

use rust_decimal::Decimal;

use crate::figure::{Figure, Formula, Given, Meaningless, Missing};
use crate::period::Period;

/// Decimals of a result that has no last one. Reported numbers have fewer.
pub(crate) const QUOTIENT_DECIMALS: u32 = 8;
/// Unit of a number that a table shows as a percentage. The value 0.05 means 5%.
pub(crate) const PERCENT: &str = "percent";
/// Unit of a number of shares.
pub(crate) const SHARES: &str = "shares";
/// End of the unit of an amount for each share.
pub(crate) const PER_SHARE: &str = "/shares";
/// Unit of a number of units of trade. A unit has several shares that are only traded together.
pub(crate) const UNITS: &str = "units";
/// End of the unit of an amount for each unit of trade.
pub(crate) const PER_UNIT: &str = "/units";

/// Calculates a figure from others. Without a number in each of them, or with different units in a sum,
/// there is no result.
pub(crate) fn calculate(
    formula: Formula,
    inputs: Vec<Figure>,
    period: Period,
    measure: Option<&str>,
) -> Figure {
    let missing = Figure::Missing {
        period,
        reason: Missing::NotReported,
    };
    let numbers: Option<Vec<(Decimal, &str)>> = inputs.iter().map(Figure::number).collect();
    let Some((&(_, unit), others)) = numbers.as_deref().and_then(<[_]>::split_first) else {
        return missing;
    };
    let same_unit = matches!(
        formula,
        Formula::Sum | Formula::Difference | Formula::Change | Formula::Average
    );
    if same_unit && others.iter().any(|(_, other)| *other != unit) {
        return Figure::Missing {
            period,
            reason: reason_of_units(unit, others),
        };
    }
    let values: Vec<Decimal> = numbers.iter().flatten().map(|(value, _)| *value).collect();
    let Some(value) = apply(formula, &values) else {
        return missing;
    };
    let (value, unit) = match formula {
        Formula::Sum | Formula::Difference | Formula::Average => (value, unit),
        Formula::Product => (
            value.round_dp(QUOTIENT_DECIMALS),
            product_unit(unit, others),
        ),
        Formula::Quotient => (
            value.round_dp(QUOTIENT_DECIMALS),
            quotient_unit(unit, &inputs),
        ),
        Formula::Change => (value.round_dp(QUOTIENT_DECIMALS), PERCENT),
    };
    Figure::Calculated {
        value: value.normalize(),
        unit: unit.to_owned(),
        period,
        formula,
        measure: measure.map(str::to_owned),
        inputs,
        notes: Vec::new(),
        versions: Vec::new(),
    }
}

/// Applies a formula to numbers. There is no result without a number, for a division by zero or for a number that
/// is too large.
pub(crate) fn apply(formula: Formula, numbers: &[Decimal]) -> Option<Decimal> {
    let (&first, others) = numbers.split_first()?;
    let result = others
        .iter()
        .try_fold(first, |all, &number| match formula {
            Formula::Sum | Formula::Average => all.checked_add(number),
            Formula::Difference => all.checked_sub(number),
            Formula::Product => all.checked_mul(number),
            Formula::Quotient => all.checked_div(number),
            Formula::Change => all.checked_div(number)?.checked_sub(Decimal::ONE),
        })?;
    if formula == Formula::Average {
        result.checked_div(numbers.len().into())
    } else {
        Some(result)
    }
}

/// Returns the currency of a unit such as `USD`, `USD/shares` or `MXN/units`, or nothing if the unit is not money.
fn currency_of(unit: &str) -> Option<&str> {
    let code = unit
        .strip_suffix(PER_SHARE)
        .or_else(|| unit.strip_suffix(PER_UNIT))
        .unwrap_or(unit);
    (code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_uppercase())).then_some(code)
}

/// Tells whether a unit is an amount of money, such as `USD`.
pub(crate) fn is_currency(unit: &str) -> bool {
    currency_of(unit) == Some(unit)
}

/// Says why numbers with different units give no result. Two currencies have their own reason, because the
/// numbers exist and only a conversion is missing.
pub(crate) fn reason_of_units(first: &str, others: &[(Decimal, &str)]) -> Missing {
    let currency = currency_of(first);
    let mixes = currency.is_some()
        && others
            .iter()
            .any(|(_, unit)| currency_of(unit).is_some_and(|other| Some(other) != currency));
    if mixes {
        Missing::CurrencyChanged
    } else {
        Missing::NotReported
    }
}

/// Returns the unit of a product. An amount for each share times a number of shares is an amount, and so is
/// an amount for each unit of trade times a number of units.
pub(crate) fn product_unit<'a>(first: &'a str, others: &[(Decimal, &str)]) -> &'a str {
    [(PER_SHARE, SHARES), (PER_UNIT, UNITS)]
        .into_iter()
        .find_map(|(each, counted)| {
            first
                .strip_suffix(each)
                .filter(|_| others.iter().any(|(_, unit)| *unit == counted))
        })
        .unwrap_or(first)
}

/// Returns the unit of a quotient. Shares divided by the shares of one unit of trade are units.
fn quotient_unit<'a>(first: &'a str, inputs: &[Figure]) -> &'a str {
    let by_unit = |input: &Figure| {
        matches!(
            input,
            Figure::Given {
                origin: Given::SharesPerUnit,
                ..
            }
        )
    };
    if first == SHARES && inputs.iter().skip(1).any(by_unit) {
        UNITS
    } else {
        first
    }
}

/// Returns the change of a number since an earlier period. If one of the numbers has no value, the result has
/// the same reason. A change from zero or from a negative number has no meaning.
#[must_use]
pub fn change(newer: Figure, older: Figure) -> Figure {
    let period = newer.period();
    for figure in [&newer, &older] {
        match *figure {
            Figure::Missing { reason, .. } => return Figure::Missing { period, reason },
            Figure::Meaningless { reason, .. } => return Figure::Meaningless { period, reason },
            Figure::NotApplicable { reason, .. } => {
                return Figure::NotApplicable { period, reason };
            }
            _ => {}
        }
    }
    if newer.year_before_differs().is_some() {
        return Figure::Missing {
            period,
            reason: Missing::BasisChanged,
        };
    }
    if older
        .number()
        .is_some_and(|(value, _)| value <= Decimal::ZERO)
    {
        return Figure::Meaningless {
            period,
            reason: Meaningless::NegativeBase,
        };
    }
    calculate(Formula::Change, vec![newer, older], period, None)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::figure::{Given, Note};

    fn figure(value: i64, year: i16) -> Figure {
        Figure::Given {
            value: Decimal::from(value),
            unit: "USD".to_owned(),
            period: Period {
                start: Some(date(year, 1, 1)),
                end: date(year, 12, 31),
            },
            origin: Given::Split,
            address: None,
        }
    }

    #[test]
    fn a_change_is_a_part_of_the_older_number() {
        let result = change(figure(90, 2025), figure(120, 2024));
        assert_eq!(result.number(), Some((Decimal::new(-25, 2), PERCENT)));
        assert_eq!(result.period().end, date(2025, 12, 31));
        for older in [0, -5] {
            let result = change(figure(90, 2025), figure(older, 2024));
            assert!(matches!(result, Figure::Meaningless { .. }), "{result:?}");
        }
        let missing = Figure::Missing {
            period: figure(1, 2024).period(),
            reason: Missing::BasisChanged,
        };
        assert_eq!(
            change(figure(90, 2025), missing),
            Figure::Missing {
                period: figure(1, 2025).period(),
                reason: Missing::BasisChanged,
            }
        );
        // A restated number and one from before the restatement make no change.
        let restated = Figure::Calculated {
            value: Decimal::from(90),
            unit: "USD".to_owned(),
            period: figure(90, 2025).period(),
            formula: Formula::Sum,
            measure: None,
            inputs: Vec::new(),
            notes: vec![Note::YearBeforeDiffers {
                filings: ["b".to_owned(), "a".to_owned()],
                by: None,
            }],
            versions: Vec::new(),
        };
        assert_eq!(
            change(restated, figure(120, 2024)),
            Figure::Missing {
                period: figure(1, 2025).period(),
                reason: Missing::BasisChanged,
            }
        );
    }

    fn in_unit(value: i64, unit: &str) -> Figure {
        let Figure::Given {
            period,
            origin,
            address,
            ..
        } = figure(value, 2025)
        else {
            unreachable!("the example is a given number");
        };
        Figure::Given {
            value: Decimal::from(value),
            unit: unit.to_owned(),
            period,
            origin,
            address,
        }
    }

    #[test]
    fn two_currencies_give_no_result_and_say_so() {
        let period = figure(1, 2025).period();
        let reason_of = |units: [&str; 2], formula| {
            let inputs = units.map(|unit| in_unit(100, unit)).to_vec();
            match calculate(formula, inputs, period, None) {
                Figure::Missing { reason, .. } => Some(reason),
                _ => None,
            }
        };
        for formula in [
            Formula::Sum,
            Formula::Difference,
            Formula::Change,
            Formula::Average,
        ] {
            assert_eq!(
                reason_of(["MXN", "USD"], formula),
                Some(Missing::CurrencyChanged)
            );
            assert_eq!(reason_of(["USD", "USD"], formula), None);
        }
        assert_eq!(
            reason_of(["MXN/shares", "USD/shares"], Formula::Sum),
            Some(Missing::CurrencyChanged)
        );
        // Money and a count of shares are no sum, and no conversion would make one.
        assert_eq!(
            reason_of(["USD", "shares"], Formula::Sum),
            Some(Missing::NotReported)
        );
    }

    #[test]
    fn an_amount_for_each_unit_needs_a_number_of_units() {
        let period = figure(1, 2025).period();
        let unit_of = |units: [&str; 2]| {
            let inputs = units.map(|unit| in_unit(100, unit)).to_vec();
            match calculate(Formula::Product, inputs, period, None) {
                Figure::Calculated { unit, .. } => unit,
                other => panic!("no product: {other:?}"),
            }
        };
        assert_eq!(unit_of(["MXN/units", "units"]), "MXN");
        assert_eq!(unit_of(["MXN/shares", "shares"]), "MXN");
        // A unit has several shares, so its price times a number of shares is not an amount.
        assert_eq!(unit_of(["MXN/units", "shares"]), "MXN/units");
        assert_eq!(unit_of(["MXN/shares", "units"]), "MXN/shares");
        assert!(!is_currency("MXN/units"));
    }
}

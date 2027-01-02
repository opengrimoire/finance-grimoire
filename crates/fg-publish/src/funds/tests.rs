//! The rule of the price of a month, with invented funds.

use std::collections::BTreeMap;

use fg_core::market::{DOLLARS, PriceOrigin};
use fg_data::rows::FundHolding;
use jiff::civil::{Date, date};
use rust_decimal::Decimal;

use super::{DATA_SETS, LeftOut, MonthPrices, Refusal, month_prices};

const PESOS: &str = "MXN";
const MARCH: Date = date(2024, 3, 31);

/// What a fund holds at the end of March: 100 shares with a value in dollars. One dollar is 20 pesos.
fn fund(number: u8, value: &str) -> FundHolding {
    FundHolding {
        accession: format!("00000000{number:02}-24-000001"),
        filed: date(2024, 5, 30),
        reported: MARCH,
        holding: format!("{number}"),
        balance: Some("100".to_owned()),
        unit: Some("NS".to_owned()),
        currency: Some(PESOS.to_owned()),
        value: Some(value.to_owned()),
        exchange_rate: Some("0.05".to_owned()),
        series: Some(format!("S{number:09}")),
        registrant_cik: Some(format!("{:010}", 900 + u32::from(number))),
    }
}

/// Five funds that agree on a price near 20 pesos, and one that does not.
fn march() -> Vec<FundHolding> {
    vec![
        fund(1, "100.4"),
        fund(2, "100"),
        fund(3, "100.2"),
        fund(4, "100.3"),
        fund(5, "100.1"),
        fund(6, "150"),
    ]
}

fn in_pesos(holdings: &[FundHolding]) -> MonthPrices {
    month_prices(holdings, |_| Some(PESOS))
}

fn left_out(reasons: &[(LeftOut, usize)]) -> BTreeMap<LeftOut, usize> {
    reasons.iter().copied().collect()
}

fn pesos(text: &str) -> Decimal {
    Decimal::from_str_exact(text).expect("a number")
}

#[test]
fn the_price_is_the_one_of_the_fund_in_the_middle_of_those_that_agree() {
    let found = in_pesos(&march());
    assert_eq!(found.refused, []);
    assert_eq!(found.left_out, left_out(&[]));
    let [price] = &found.prices[..] else {
        panic!("one month: {found:?}");
    };
    assert_eq!(
        (price.day, price.value, price.currency.as_str()),
        (MARCH, pesos("20.04"), PESOS)
    );
    assert_eq!((price.agreeing, price.funds), (5, 6));
    assert_eq!(price.accession, "0000000003-24-000001");
    assert_eq!(
        price.address(),
        "https://www.sec.gov/Archives/edgar/data/903/000000000324000001/0000000003-24-000001-index.htm"
    );
    let kept = price.price("ALFA");
    assert_eq!(
        (kept.ticker.as_str(), kept.day, kept.value),
        ("ALFA", MARCH, pesos("20.04"))
    );
    assert_eq!(
        kept.origin,
        PriceOrigin::Funds {
            address: price.address(),
            reported: date(2024, 5, 30),
            agreeing: 5,
            funds: 6,
            compared_in: None,
        }
    );
}

#[test]
fn between_two_funds_in_the_middle_the_lower_one_gives_the_price() {
    let mut holdings = march();
    holdings.retain(|holding| holding.holding != "6");
    holdings.push(fund(7, "100.45"));
    let found = in_pesos(&holdings);
    // 20, 20.02, 20.04, 20.06, 20.08 and 20.09: no fund reported the mean of 20.04 and 20.06.
    assert_eq!(found.prices[0].value, pesos("20.04"));
    assert_eq!((found.prices[0].agreeing, found.prices[0].funds), (6, 6));
}

#[test]
fn an_exchange_rate_counts_in_both_directions() {
    let mut holdings = march();
    for holding in holdings.iter_mut().step_by(2) {
        holding.exchange_rate = Some("20".to_owned());
    }
    assert_eq!(in_pesos(&holdings).prices, in_pesos(&march()).prices);
}

#[test]
fn statements_in_dollars_need_no_exchange_rate() {
    let mut holdings = march();
    for holding in &mut holdings {
        holding.exchange_rate = None;
    }
    let found = month_prices(&holdings, |_| Some(DOLLARS));
    assert_eq!(
        (found.prices[0].value, found.prices[0].currency.as_str()),
        (pesos("1.002"), DOLLARS)
    );
    assert_eq!(found.prices[0].compared_in, None);
    assert_eq!(found.left_out, left_out(&[]));
}

/// A fund that holds 100 shares at 20 pesos and uses its own exchange rate.
fn with_rate(number: u8, dollars: &str, rate: &str) -> FundHolding {
    FundHolding {
        exchange_rate: Some(rate.to_owned()),
        ..fund(number, dollars)
    }
}

/// Eight funds that agree on 20 pesos. Four of them use the exchange rate of another hour, so their price in
/// dollars is 2% higher.
fn two_hours() -> Vec<FundHolding> {
    let early = (1..=4).map(|number| with_rate(number, "100", "0.05"));
    let late = (5..=8).map(|number| with_rate(number, "102", "0.051"));
    early.chain(late).collect()
}

#[test]
fn funds_that_agree_at_the_exchange_give_a_price_in_dollars() {
    let found = month_prices(&two_hours(), |_| Some(DOLLARS));
    assert_eq!(found.refused, []);
    let price = &found.prices[0];
    // The lower one of the two funds in the middle, by their prices in dollars.
    assert_eq!(
        (price.value, price.currency.as_str()),
        (pesos("1"), DOLLARS)
    );
    assert_eq!(price.compared_in.as_deref(), Some(PESOS));
    assert_eq!((price.agreeing, price.funds), (8, 8));
    assert_eq!(price.accession, "0000000004-24-000001");
    assert_eq!(
        found.lines(),
        [
            "Prices that funds reported: 1 months, from 2024-03-31 to 2024-03-31",
            "Prices in USD of funds that agree in MXN: 1 months",
        ]
    );

    // The same funds without their rates can only be compared in dollars. There they are two halves of four funds,
    // and a price needs five.
    let mut holdings = two_hours();
    for holding in &mut holdings {
        holding.exchange_rate = None;
    }
    let found = month_prices(&holdings, |_| Some(DOLLARS));
    assert_eq!(found.prices, []);
    assert_eq!(
        (found.refused[0].refusal, found.refused[0].agreeing),
        (Refusal::FewFunds, 4)
    );
}

#[test]
fn the_same_price_in_dollars_does_not_hide_another_price_at_the_exchange() {
    let mut holdings = two_hours();
    // 1.02 dollars as four other funds, but 20.4 pesos.
    holdings.push(with_rate(9, "102", "0.05"));
    let found = month_prices(&holdings, |_| Some(DOLLARS));
    assert_eq!(
        (found.prices[0].agreeing, found.prices[0].funds),
        (8, 9),
        "{found:?}"
    );
    assert_eq!(found.prices[0].value, pesos("1"));
}

#[test]
fn a_price_in_dollars_is_compared_in_dollars_if_most_funds_name_no_other_currency() {
    let mut holdings = march();
    for holding in holdings.iter_mut().take(3) {
        holding.exchange_rate = None;
    }
    let found = month_prices(&holdings, |_| Some(DOLLARS));
    assert_eq!(found.prices[0].compared_in, None);
    assert_eq!((found.prices[0].agreeing, found.prices[0].funds), (5, 6));
    assert_eq!(found.left_out, left_out(&[]));

    // With the rates of five funds of six, the fund without one cannot be compared. It still counts as a fund.
    let mut holdings = march();
    holdings[5].exchange_rate = None;
    let found = month_prices(&holdings, |_| Some(DOLLARS));
    assert_eq!(found.prices[0].compared_in.as_deref(), Some(PESOS));
    assert_eq!((found.prices[0].agreeing, found.prices[0].funds), (5, 6));
    assert_eq!(found.prices[0].value, pesos("1.002"));
    assert_eq!(found.left_out, left_out(&[(LeftOut::NoRate, 1)]));
}

#[test]
fn funds_that_cannot_be_compared_count_against_those_that_agree() {
    // Six funds agree on 20 pesos. Five other funds name the peso without a rate, so nothing says that they agree.
    let mut holdings: Vec<_> = (1..=6)
        .map(|number| with_rate(number, "100", "0.05"))
        .collect();
    holdings.extend((7..=11).map(|number| FundHolding {
        exchange_rate: None,
        ..fund(number, "103")
    }));
    let found = month_prices(&holdings, |_| Some(DOLLARS));
    assert_eq!(found.prices[0].compared_in.as_deref(), Some(PESOS));
    assert_eq!((found.prices[0].agreeing, found.prices[0].funds), (6, 11));
    assert_eq!(found.left_out, left_out(&[(LeftOut::NoRate, 5)]));

    // With another price at the exchange for one fund, five funds agree. They are most of the six funds that can
    // be compared, but not more than half of all the funds.
    holdings[0] = with_rate(1, "110", "0.05");
    let found = month_prices(&holdings, |_| Some(DOLLARS));
    assert_eq!(found.prices, []);
    let refused = &found.refused[0];
    assert_eq!(
        (refused.refusal, refused.agreeing, refused.funds),
        (Refusal::NoAgreement, 5, 11)
    );
}

#[test]
fn a_fund_without_a_rate_to_the_currency_of_the_statements_is_left_out() {
    let mut holdings = march();
    holdings[5].exchange_rate = None;
    holdings.push(FundHolding {
        currency: Some(DOLLARS.to_owned()),
        exchange_rate: Some("1".to_owned()),
        ..fund(7, "100.2")
    });
    let found = in_pesos(&holdings);
    assert_eq!((found.prices[0].agreeing, found.prices[0].funds), (5, 5));
    assert_eq!(found.left_out, left_out(&[(LeftOut::NoRate, 2)]));
}

#[test]
fn a_month_is_refused_without_a_currency_whose_rates_can_be_read() {
    let refused = |currency| {
        let found = month_prices(&march(), |_| currency);
        assert_eq!(found.prices, []);
        (found.refused[0].refusal, found.refused[0].funds)
    };
    assert_eq!(refused(None), (Refusal::NoCurrency, 6));
    // One euro is worth more than one dollar, so the size of a rate does not say its direction.
    assert_eq!(refused(Some("EUR")), (Refusal::RateDirection, 6));
}

#[test]
fn a_holding_that_is_there_twice_counts_once() {
    let mut holdings = march();
    holdings.extend(march());
    let found = in_pesos(&holdings);
    assert_eq!(found.prices, in_pesos(&march()).prices);
    assert_eq!(found.left_out, left_out(&[(LeftOut::Repeated, 6)]));
}

#[test]
fn a_later_report_of_a_fund_replaces_its_earlier_one() {
    let mut holdings = march();
    // The fund in the middle first reported a value that was far from the others.
    holdings[2].value = Some("300".to_owned());
    holdings.push(FundHolding {
        accession: "0000000003-24-000009".to_owned(),
        filed: date(2024, 6, 15),
        ..fund(3, "100.2")
    });
    let found = in_pesos(&holdings);
    assert_eq!(found.prices[0].value, pesos("20.04"));
    assert_eq!(found.prices[0].accession, "0000000003-24-000009");
    assert_eq!(found.prices[0].filed, date(2024, 6, 15));
    assert_eq!((found.prices[0].agreeing, found.prices[0].funds), (5, 6));
    assert_eq!(found.left_out, left_out(&[(LeftOut::Corrected, 1)]));
}

#[test]
fn the_largest_holding_of_a_report_stands_for_its_fund() {
    let mut holdings = march();
    let small = FundHolding {
        holding: "60".to_owned(),
        balance: Some("10".to_owned()),
        value: Some("99".to_owned()),
        ..fund(3, "0")
    };
    holdings.insert(0, small.clone());
    holdings.push(FundHolding {
        holding: "61".to_owned(),
        ..small
    });
    let found = in_pesos(&holdings);
    assert_eq!(found.prices, in_pesos(&march()).prices);
    assert_eq!(found.left_out, left_out(&[(LeftOut::SmallerHolding, 2)]));
}

#[test]
fn the_day_of_most_funds_is_the_day_of_the_month() {
    let mut holdings = march();
    for number in [7, 8] {
        holdings.push(FundHolding {
            reported: date(2024, 3, 28),
            ..fund(number, "100.2")
        });
    }
    let found = in_pesos(&holdings);
    assert_eq!(found.prices, in_pesos(&march()).prices);
    assert_eq!(found.left_out, left_out(&[(LeftOut::AnotherDay, 2)]));
}

#[test]
fn each_month_has_its_own_price() {
    let mut holdings = march();
    holdings.extend(march().into_iter().map(|holding| FundHolding {
        accession: holding.accession.replace("-000001", "-000002"),
        reported: date(2024, 4, 30),
        ..holding
    }));
    let days: Vec<Date> = in_pesos(&holdings)
        .prices
        .iter()
        .map(|price| price.day)
        .collect();
    assert_eq!(days, [MARCH, date(2024, 4, 30)]);
}

#[test]
fn fewer_funds_than_needed_give_no_price() {
    let found = in_pesos(&march()[..4]);
    assert_eq!(found.prices, []);
    let [month] = &found.refused[..] else {
        panic!("one month: {found:?}");
    };
    assert_eq!(
        (month.day, month.refusal, month.agreeing, month.funds),
        (MARCH, Refusal::FewFunds, 4, 4)
    );
}

#[test]
fn funds_that_are_not_more_than_half_give_no_price() {
    let mut holdings = march();
    // Four more funds, each with a price of its own. Five of ten agree, and that is not most of them.
    for (number, value) in [(7, "110"), (8, "120"), (9, "130"), (10, "140")] {
        holdings.push(fund(number, value));
    }
    let found = in_pesos(&holdings);
    assert_eq!(found.prices, []);
    assert_eq!(
        (
            found.refused[0].refusal,
            found.refused[0].agreeing,
            found.refused[0].funds
        ),
        (Refusal::NoAgreement, 5, 10)
    );
}

#[test]
fn a_holding_without_a_price_of_shares_is_left_out() {
    let mut holdings = march();
    let other = |change: fn(&mut FundHolding), number| {
        let mut holding = fund(number, "100.2");
        change(&mut holding);
        holding
    };
    holdings.push(other(|one| one.unit = Some("PA".to_owned()), 7));
    holdings.push(other(|one| one.unit = None, 8));
    holdings.push(other(|one| one.balance = Some("0".to_owned()), 9));
    holdings.push(other(|one| one.value = Some("N/A".to_owned()), 10));
    holdings.push(other(|one| one.value = None, 11));
    holdings.push(other(|one| one.value = Some("-5".to_owned()), 12));
    let found = in_pesos(&holdings);
    assert_eq!(found.prices, in_pesos(&march()).prices);
    assert_eq!(
        found.left_out,
        left_out(&[(LeftOut::NotShares, 2), (LeftOut::NoNumber, 4)])
    );
}

#[test]
fn the_registrant_stands_for_a_fund_without_a_series() {
    let mut holdings = march();
    for holding in &mut holdings {
        holding.series = None;
    }
    assert_eq!(in_pesos(&holdings).prices, in_pesos(&march()).prices);
}

#[test]
fn a_corrected_report_of_a_fund_without_a_series_counts_once() {
    // Four funds agree. One of them has no series and sent its report again.
    let mut holdings = march();
    holdings.truncate(4);
    holdings[3].series = None;
    holdings.push(FundHolding {
        accession: "0000000004-24-000009".to_owned(),
        filed: date(2024, 6, 15),
        series: None,
        ..fund(4, "100.3")
    });
    let found = in_pesos(&holdings);
    assert_eq!(found.prices, []);
    let refused = &found.refused[0];
    assert_eq!(
        (refused.refusal, refused.agreeing, refused.funds),
        (Refusal::FewFunds, 4, 4)
    );
    assert_eq!(found.left_out, left_out(&[(LeftOut::Corrected, 1)]));
}

#[test]
fn a_report_that_names_no_fund_is_left_out() {
    let mut holdings = march();
    holdings[5].series = None;
    holdings[5].registrant_cik = Some(" ".to_owned());
    let found = in_pesos(&holdings);
    assert_eq!((found.prices[0].agreeing, found.prices[0].funds), (5, 5));
    assert_eq!(found.left_out, left_out(&[(LeftOut::NoFund, 1)]));
}

#[test]
fn a_later_report_without_a_price_still_replaces_the_earlier_one() {
    // The fund first reported shares. Its correction counts the holding in another unit.
    let mut holdings = march();
    holdings.push(FundHolding {
        accession: "0000000003-24-000009".to_owned(),
        filed: date(2024, 6, 15),
        unit: Some("PA".to_owned()),
        ..fund(3, "100.2")
    });
    let found = in_pesos(&holdings);
    assert_eq!(found.prices, []);
    let refused = &found.refused[0];
    assert_eq!(
        (refused.refusal, refused.agreeing, refused.funds),
        (Refusal::FewFunds, 4, 5)
    );
    assert_eq!(
        found.left_out,
        left_out(&[(LeftOut::Corrected, 1), (LeftOut::NotShares, 1)])
    );
}

#[test]
fn a_report_without_an_address_of_its_own_points_to_the_data_sets() {
    let price = |change: fn(&mut FundHolding)| {
        let mut holdings = march();
        change(&mut holdings[2]);
        in_pesos(&holdings).prices.remove(0)
    };
    assert_eq!(price(|one| one.registrant_cik = None).address(), DATA_SETS);
    assert_eq!(
        price(|one| one.registrant_cik = Some("a fund".to_owned())).address(),
        DATA_SETS
    );
    assert_eq!(
        price(|one| one.accession = "../3".to_owned()).address(),
        DATA_SETS
    );
}

#[test]
fn the_lines_say_what_a_maintainer_must_see() {
    let mut holdings = march();
    holdings.extend(march().into_iter().take(3).map(|holding| FundHolding {
        accession: holding.accession.replace("-000001", "-000002"),
        reported: date(2024, 4, 30),
        ..holding
    }));
    holdings.push(FundHolding {
        unit: Some("PA".to_owned()),
        ..fund(9, "100")
    });
    assert_eq!(
        in_pesos(&holdings).lines(),
        [
            "Prices that funds reported: 1 months, from 2024-03-31 to 2024-03-31",
            "No price for 2024-04-30: too few funds agree (3 of 3 funds agree)",
            "Left out: 1 holdings, the balance is not a number of shares",
        ]
    );
    assert_eq!(in_pesos(&[]).lines(), ["Prices that funds reported: none"]);
}

/// Five funds that give the same value of 100 shares at the end of a month.
fn month(day: Date, value: &str) -> Vec<FundHolding> {
    (1..=5)
        .map(|number| FundHolding {
            accession: format!("00000000{number:02}-24-0000{:02}", day.month()),
            reported: day,
            ..fund(number, value)
        })
        .collect()
}

#[test]
fn the_lines_name_large_changes_and_changes_that_the_next_price_takes_back() {
    let holdings: Vec<FundHolding> = [
        (MARCH, "100"),
        (date(2024, 4, 30), "160"),
        (date(2024, 5, 31), "128"),
        (date(2024, 6, 30), "160"),
        (date(2024, 7, 31), "168"),
    ]
    .into_iter()
    .flat_map(|(day, value)| month(day, value))
    .collect();
    let found = in_pesos(&holdings);
    assert_eq!(found.prices.len(), 5, "no price is removed for a change");
    assert_eq!(
        found.lines(),
        [
            "Prices that funds reported: 5 months, from 2024-03-31 to 2024-07-31",
            "Look at the change of +60% from 20 on 2024-03-31 to 32 on 2024-04-30",
            "Look at the change of +60% and then -20% at 32 on 2024-04-30",
            "Look at the change of -20% and then +25% at 25.6 on 2024-05-31",
        ]
    );
}

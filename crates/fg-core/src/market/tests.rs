//! The prices, shares and splits are the real ones of the files and first pages of the SEC.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use jiff::civil::{Date, date};
use rust_decimal::Decimal;

use super::{
    Currencies, DOLLARS, MARKET_VALUE, Market, Price, PriceOrigin, Quote, ShareClass,
    TypedPriceError,
};
use crate::fact::{Fact, FilingKey, Place, PlaceKind, Source};
use crate::figure::{Figure, Formula, Given, Missing, Note};
use crate::split::Split;

const COMPANY: &str = "acme";
const CLASS_A: &str = "us-gaap:CommonClassAMember";
const CLASS_B: &str = "us-gaap:CommonClassBMember";
const CLASS_C: &str = "goog:CapitalClassCMember";

fn number(text: &str) -> Decimal {
    text.parse().expect("a number")
}

fn class(name: &str, ticker: Option<&str>, price_of: Option<&str>, member: &str) -> ShareClass {
    ShareClass {
        class: name.to_owned(),
        ticker: ticker.map(str::to_owned),
        prices: true,
        shares_per_unit: NonZeroU32::MIN,
        price_of: price_of.map(str::to_owned),
        member: (!member.is_empty()).then(|| member.to_owned()),
    }
}

/// A number of shares on the first page of a filing.
fn count(filed: Date, day: Date, member: &str, shares: &str) -> Fact {
    let accession = filed.to_string();
    Fact {
        filing: FilingKey {
            source: crate::fact::Source::Sec,
            cik: Some(1),
            accession: accession.clone(),
            form: "10-Q".to_owned(),
            filed,
        },
        standard: "us-gaap".to_owned(),
        namespace: "http://xbrl.sec.gov/dei/2024".to_owned(),
        tag: "EntityCommonStockSharesOutstanding".to_owned(),
        dimensions: if member.is_empty() {
            String::new()
        } else {
            format!("us-gaap:StatementClassOfStockAxis={member}")
        },
        unit: Some("shares".to_owned()),
        period_start: None,
        period_end: day,
        value: Some(number(shares)),
        text: None,
        decimals: None,
        scale: 0,
        statement: None,
        place: Place {
            kind: PlaceKind::Inline,
            accession,
            document: "report.htm".to_owned(),
            anchor: Some("f-1".to_owned()),
        },
    }
}

fn price(ticker: &str, day: Date, value: &str) -> Price {
    Price {
        ticker: ticker.to_owned(),
        day,
        value: number(value),
        currency: DOLLARS.to_owned(),
        origin: PriceOrigin::Fails {
            address: "https://www.sec.gov/files/data/fails-deliver-data/cnsfails202008b.zip"
                .to_owned(),
            reported: day,
        },
    }
}

fn split(day: Date, ratio: u32) -> Split {
    Split {
        company: COMPANY.to_owned(),
        date: day,
        ratio: ratio.into(),
        filing: "https://www.sec.gov/Archives/edgar/data/1/split.htm".to_owned(),
    }
}

/// A company with one class.
struct Simple {
    classes: Vec<ShareClass>,
    counts: Vec<Fact>,
    prices: Vec<Price>,
    splits: Vec<Split>,
}

impl Simple {
    fn new(counts: &[(Date, Date, &str)], prices: &[(Date, &str)], splits: Vec<Split>) -> Self {
        Self {
            classes: vec![class("common", Some("ACME"), None, "")],
            counts: counts
                .iter()
                .map(|&(filed, day, shares)| count(filed, day, "", shares))
                .collect(),
            prices: prices
                .iter()
                .map(|&(day, value)| price("ACME", day, value))
                .collect(),
            splits,
        }
    }

    fn market(&self) -> Market {
        Market::new(
            &self.splits,
            COMPANY,
            &self.classes,
            &self.counts,
            &self.prices,
        )
    }
}

/// The value at the first price since a day.
fn since(market: &Market, day: Date) -> Figure {
    let quote = market.quote_since(day).expect("a price");
    market.value(quote)
}

fn amount(figure: &Figure) -> Decimal {
    let (value, unit) = figure.number().expect("a value");
    assert_eq!(unit, "USD");
    value
}

fn assert_no_jump(before: &Figure, after: &Figure) {
    let ratio = amount(after) / amount(before);
    assert!(
        ratio > number("0.9") && ratio < number("1.1"),
        "it changed by {ratio}"
    );
}

fn splits_of(figure: &Figure) -> usize {
    let Figure::Calculated { inputs, .. } = figure else {
        panic!("not calculated: {figure:?}");
    };
    inputs
        .iter()
        .filter(|input| {
            matches!(
                input,
                Figure::Given {
                    origin: Given::Split,
                    ..
                }
            )
        })
        .count()
}

#[test]
fn the_split_of_apple_does_not_change_its_value() {
    let apple = Simple::new(
        &[
            (date(2020, 7, 31), date(2020, 7, 17), "4275634000"),
            (date(2020, 10, 30), date(2020, 10, 16), "17001802000"),
        ],
        &[
            (date(2020, 8, 28), "499.23"),
            (date(2020, 9, 1), "134.18"),
            (date(2020, 10, 30), "108.86"),
        ],
        vec![split(date(2020, 8, 31), 4)],
    );
    let market = apple.market();
    let before = since(&market, date(2020, 8, 28));
    let after = since(&market, date(2020, 8, 29));
    assert_eq!(amount(&before), number("2134524761820"));
    assert_eq!(amount(&after), number("2294818280480"));
    assert_eq!((splits_of(&before), splits_of(&after)), (0, 1));
    assert_no_jump(&before, &after);
    // The next report has the new shares.
    let next = since(&market, date(2020, 10, 30));
    assert_eq!(splits_of(&next), 0);
    assert_eq!(amount(&next), number("108.86") * number("17001802000"));
}

#[test]
fn an_amendment_with_the_old_count_does_not_hide_a_split() {
    let old = (date(2020, 7, 17), "100");
    let company = Simple::new(
        &[
            (date(2020, 7, 31), old.0, old.1),
            (date(2020, 9, 10), old.0, old.1),
        ],
        &[(date(2020, 9, 11), "10")],
        vec![split(date(2020, 8, 31), 4)],
    );
    let value = since(&company.market(), date(2020, 9, 11));
    assert_eq!((splits_of(&value), amount(&value)), (1, number("4000")));
    // An amendment that corrects the count has the number of its own day.
    let company = Simple::new(
        &[
            (date(2020, 7, 31), old.0, old.1),
            (date(2020, 9, 10), old.0, "404"),
        ],
        &[(date(2020, 9, 11), "10")],
        vec![split(date(2020, 8, 31), 4)],
    );
    let value = since(&company.market(), date(2020, 9, 11));
    assert_eq!((splits_of(&value), amount(&value)), (0, number("4040")));
}

#[test]
fn the_two_splits_of_nvidia_do_not_change_its_value() {
    let nvidia = Simple::new(
        &[
            (date(2021, 5, 26), date(2021, 5, 21), "623000000"),
            (date(2024, 5, 29), date(2024, 5, 24), "2460000000"),
        ],
        &[
            (date(2021, 7, 19), "751.19"),
            (date(2021, 7, 21), "194.10"),
            (date(2024, 6, 7), "1208.88"),
            (date(2024, 6, 10), "121.79"),
        ],
        vec![split(date(2021, 7, 20), 4), split(date(2024, 6, 10), 10)],
    );
    let market = nvidia.market();
    let first = [date(2021, 7, 19), date(2021, 7, 20)].map(|day| since(&market, day));
    assert_eq!(amount(&first[0]), number("467991370000"));
    assert_eq!(amount(&first[1]), number("483697200000"));
    assert_no_jump(&first[0], &first[1]);
    // The day of the split already has the new price.
    let second = [date(2024, 6, 7), date(2024, 6, 10)].map(|day| since(&market, day));
    assert_eq!(amount(&second[0]), number("2973844800000"));
    assert_eq!(amount(&second[1]), number("2996034000000"));
    assert_no_jump(&second[0], &second[1]);
}

#[test]
fn alphabet_adds_three_classes_with_two_prices() {
    let classes = [
        class("A", Some("GOOGL"), None, CLASS_A),
        class("B", None, Some("A"), CLASS_B),
        class("C", Some("GOOG"), None, CLASS_C),
    ];
    let (filed, day) = (date(2022, 4, 27), date(2022, 4, 19));
    let mut counts = vec![
        count(filed, day, CLASS_A, "300763622"),
        count(filed, day, CLASS_B, "44359838"),
        count(filed, day, CLASS_C, "313376417"),
    ];
    // A subsidiary on the same page is not a class.
    let mut other = count(filed, day, CLASS_A, "100");
    other.dimensions = "dei:LegalEntityAxis=goog:GoogleInc.Member".to_owned();
    counts.push(other);
    let prices = [
        price("GOOGL", date(2022, 7, 15), "2235.55"),
        price("GOOG", date(2022, 7, 15), "2255.34"),
        // Without the other class, this day has no value.
        price("GOOG", date(2022, 7, 18), "110.30"),
        price("GOOGL", date(2022, 7, 19), "113.81"),
        price("GOOG", date(2022, 7, 19), "114.62"),
    ];
    let splits = [split(date(2022, 7, 18), 20)];
    let market = Market::new(&splits, COMPANY, &classes, &counts, &prices);
    let before = since(&market, date(2022, 7, 15));
    let after = since(&market, date(2022, 7, 16));
    assert_eq!(after.period().end, date(2022, 7, 19));
    assert_eq!(amount(&before), number("1478311119319.78"));
    assert_eq!(amount(&after), number("1503954117982.8"));
    assert_no_jump(&before, &after);
    let Figure::Calculated {
        inputs, measure, ..
    } = &before
    else {
        panic!("not calculated: {before:?}");
    };
    assert_eq!(measure.as_deref(), Some(MARKET_VALUE));
    let notes: Vec<usize> = inputs.iter().map(|input| input.notes().len()).collect();
    assert_eq!(notes, [1, 1, 1]);
}

#[test]
fn a_class_that_is_not_listed_uses_the_listed_price_and_says_so() {
    let companies = [
        // Nike and UPS.
        (
            (date(2026, 7, 15), date(2026, 7, 8)),
            ["281387752", "1202110951"],
            (date(2026, 7, 16), "44.57"),
            "66119537192.71",
        ),
        (
            (date(2026, 11, 4), date(2026, 10, 15)),
            ["99812037", "751657335"],
            (date(2026, 11, 4), "114.31"),
            "97331463913.32",
        ),
    ];
    let classes = [
        class("A", None, Some("B"), CLASS_A),
        class("B", Some("ACME"), None, CLASS_B),
    ];
    for ((filed, day), shares, (priced, value), expected) in companies {
        let counts = [
            count(filed, day, CLASS_A, shares[0]),
            count(filed, day, CLASS_B, shares[1]),
        ];
        let prices = [price("ACME", priced, value)];
        let market = Market::new(&[], COMPANY, &classes, &counts, &prices);
        let whole = since(&market, filed);
        assert_eq!(amount(&whole), number(expected));
        let Figure::Calculated { inputs, .. } = &whole else {
            panic!("not calculated: {whole:?}");
        };
        let note = |class: &str, listed: Option<&str>| Note::OfClass {
            class: class.to_owned(),
            listed: listed.map(str::to_owned),
        };
        assert_eq!(inputs[0].notes(), [note("A", Some("B"))]);
        assert_eq!(inputs[1].notes(), [note("B", None)]);
    }
}

#[test]
fn a_value_uses_only_what_was_public_on_the_day_of_the_price() {
    let company = Simple::new(
        &[
            (date(2020, 2, 1), date(2020, 1, 20), "100"),
            (date(2020, 5, 1), date(2020, 4, 20), "110"),
            // An amended report repeats the first page of the old one.
            (date(2020, 6, 1), date(2020, 1, 20), "100"),
        ],
        &[
            (date(2020, 1, 31), "9"),
            (date(2020, 4, 30), "10"),
            (date(2020, 7, 1), "11"),
        ],
        Vec::new(),
    );
    let market = company.market();
    let value = |day| since(&market, day);
    assert_eq!(
        value(date(2020, 1, 1)),
        Figure::Missing {
            period: super::moment(date(2020, 1, 31)),
            reason: Missing::NotReported,
        }
    );
    assert_eq!(amount(&value(date(2020, 4, 1))), number("1000"));
    assert_eq!(amount(&value(date(2020, 6, 1))), number("1210"));
    assert_eq!(market.quote_since(date(2020, 7, 2)), None);
    // The next price is of 1 July. One day more is too long.
    let day = |day| market.quote_since(day).map(Quote::day);
    assert_eq!(day(date(2020, 5, 31)), Some(date(2020, 7, 1)));
    assert_eq!(day(date(2020, 5, 30)), None);
    assert_eq!(market.last_quote().map(Quote::day), Some(date(2020, 7, 1)));
}

#[test]
fn a_company_without_the_shares_of_a_class_has_no_value() {
    let classes = [
        class("A", None, Some("B"), CLASS_A),
        class("B", Some("ACME"), None, CLASS_B),
    ];
    let day = date(2026, 7, 15);
    let counts = [count(day, day, CLASS_B, "10")];
    let prices = [price("ACME", day, "2")];
    let market = Market::new(&[], COMPANY, &classes, &counts, &prices);
    assert!(matches!(
        since(&market, day),
        Figure::Missing {
            reason: Missing::Incomplete,
            ..
        }
    ));
}

#[test]
fn prices_of_two_days_are_not_one_quote() {
    let prices = [
        price("GOOGL", date(2022, 7, 15), "1"),
        price("GOOG", date(2022, 7, 18), "1"),
    ];
    assert_eq!(Quote::new(prices.to_vec()), None);
    assert_eq!(Quote::new(Vec::new()), None);
}

#[test]
fn a_typed_price_counts_only_after_the_last_known_day() {
    let company = Simple::new(
        &[(date(2020, 2, 1), date(2020, 1, 20), "100")],
        &[(date(2020, 4, 30), "10")],
        vec![split(date(2020, 5, 10), 2)],
    );
    let market = company.market();
    let of = |ticker: &str, day, value: &str| {
        Quote::new(vec![Price {
            origin: PriceOrigin::Typed,
            ..price(ticker, day, value)
        }])
    };
    let typed = |ticker: &str, day| of(ticker, day, "6");
    let current = |typed| market.current(typed).expect("a price");
    assert_eq!(current(None).day(), date(2020, 4, 30));
    assert_eq!(
        amount(&market.value(&current(typed("ACME", date(2020, 5, 9))))),
        number("600")
    );
    // A split between the filing and the typed price counts like for any other price.
    assert_eq!(
        amount(&market.value(&current(typed("ACME", date(2020, 5, 10))))),
        number("1200")
    );
    for ignored in [
        typed("ACME", date(2020, 4, 30)),
        typed("ACME", date(2020, 4, 1)),
        typed("OTHER", date(2020, 5, 9)),
        // Another program can change what the device stores.
        of("ACME", date(2020, 5, 9), "-6"),
        of("ACME", date(2020, 5, 9), "0"),
    ] {
        assert_eq!(current(ignored).day(), date(2020, 4, 30));
    }
}

#[test]
fn a_stored_market_gives_the_same_value() {
    let company = Simple::new(
        &[(date(2020, 7, 31), date(2020, 7, 17), "4275634000")],
        &[(date(2020, 8, 28), "499.23"), (date(2020, 9, 1), "134.18")],
        vec![split(date(2020, 8, 31), 4)],
    );
    let market = company.market();
    let text = serde_json::to_string(&market).expect("a text");
    let stored: Market = serde_json::from_str(&text).expect("a market");
    assert_eq!(stored, market);
}

#[test]
fn a_typed_price_is_checked() {
    let company = Simple::new(
        &[(date(2020, 2, 1), date(2020, 1, 20), "100")],
        &[(date(2020, 4, 30), "10")],
        Vec::new(),
    );
    let market = company.market();
    let today = date(2020, 5, 20);
    let typed = |ticker: &str, value: &str, day| {
        let values = BTreeMap::from([(ticker.to_owned(), number(value))]);
        market.typed(day, &values, today)
    };
    let quote = typed("ACME", "12.50", today).expect("a price of today");
    let worth = market.worth(Some(quote));
    assert_eq!(worth.sec_day, Some(date(2020, 4, 30)));
    assert_eq!(worth.tickers, ["ACME"]);
    assert_eq!(amount(&worth.value.expect("a value")), number("1250"));
    assert!(matches!(
        &worth.prices[..],
        [Figure::Price {
            origin: PriceOrigin::Typed,
            ..
        }]
    ));
    let wrong = [
        ("OTHER", "12", today, TypedPriceError::Shares),
        ("ACME", "0", today, TypedPriceError::Value),
        ("ACME", "-1", today, TypedPriceError::Value),
        ("ACME", "0.000000001", today, TypedPriceError::Value),
        ("ACME", "100000001", today, TypedPriceError::Value),
        ("ACME", "12", date(2020, 4, 30), TypedPriceError::Old),
        ("ACME", "12", date(2020, 5, 21), TypedPriceError::Future),
    ];
    for (ticker, value, day, reason) in wrong {
        assert_eq!(typed(ticker, value, day), Err(reason));
    }
    assert_eq!(
        market.typed(today, &BTreeMap::new(), today),
        Err(TypedPriceError::Shares)
    );
}

#[test]
fn a_class_without_prices_takes_no_price() {
    let mut company = Simple::new(
        &[(date(2020, 2, 1), date(2020, 1, 20), "100")],
        &[(date(2020, 4, 30), "10")],
        Vec::new(),
    );
    company.classes[0].prices = false;
    let market = company.market();
    let today = date(2020, 5, 20);
    let values = BTreeMap::from([("ACME".to_owned(), number("12.50"))]);
    assert_eq!(
        market.typed(today, &values, today),
        Err(TypedPriceError::Shares)
    );
    assert_eq!(
        market.typed(today, &BTreeMap::new(), today),
        Err(TypedPriceError::Shares)
    );
    let typed = Quote::new(vec![price("ACME", today, "12.50")]);
    let worth = market.worth(typed);
    assert!(worth.tickers.is_empty());
    assert!(worth.prices.is_empty());
    assert_eq!(worth.sec_day, None);
    assert_eq!(worth.value, None);
}

const PESOS: &str = "MXN";

/// A fact of a report of Mexico, which has no first page.
fn mexican(filed: Date, day: Date, tag: &str, unit: &str, value: &str) -> Fact {
    let mut fact = count(filed, day, "", value);
    fact.filing.source = Source::Cnbv;
    fact.filing.cik = None;
    fact.standard = "ifrs".to_owned();
    tag.clone_into(&mut fact.tag);
    fact.unit = Some(unit.to_owned());
    fact
}

fn shares(filed: Date, day: Date, value: &str) -> Fact {
    mexican(filed, day, "NumeroDeAccionesEnCirculacion", "shares", value)
}

fn revenue(filed: Date, day: Date, unit: &str) -> Fact {
    mexican(filed, day, "Revenue", unit, "1000")
}

/// A price that funds reported, as the one of the units of FEMSA at the end of March 2025.
fn reported_by_funds(day: Date, value: &str, currency: &str) -> Price {
    Price {
        ticker: "FEMSAUBD".to_owned(),
        day,
        value: number(value),
        currency: currency.to_owned(),
        origin: PriceOrigin::Funds {
            address: "https://www.sec.gov/Archives/edgar/data/1/000000000125000001/".to_owned(),
            reported: date(2025, 5, 28),
            agreeing: 41,
            funds: 44,
            compared_in: None,
        },
    }
}

/// A company of Mexico whose shares are only traded as units of five.
fn units_of_five(facts: &[Fact], prices: &[Price]) -> Market {
    let mut units = class("common", Some("FEMSAUBD"), None, "");
    units.shares_per_unit = NonZeroU32::new(5).expect("not zero");
    Market::new(&[], COMPANY, &[units], facts, prices)
}

#[test]
fn a_unit_of_several_shares_counts_its_shares_as_units() {
    let filed = date(2025, 4, 28);
    let end = date(2025, 3, 31);
    let facts = [
        // A report of Mexico also gives the number of the end of the year before, in any order.
        shares(filed, end, "17891131350"),
        shares(filed, date(2024, 12, 31), "17000000000"),
        revenue(filed, end, PESOS),
    ];
    let prices = [reported_by_funds(date(2025, 4, 30), "190.5", PESOS)];
    let market = units_of_five(&facts, &prices);
    let value = since(&market, filed);
    let Figure::Calculated {
        value: amount,
        unit,
        formula,
        inputs,
        ..
    } = &value
    else {
        panic!("not calculated: {value:?}");
    };
    // 17,891,131,350 shares are 3,578,226,270 units.
    assert_eq!(*amount, number("681652104435"));
    assert_eq!(unit, PESOS);
    assert_eq!(*formula, Formula::Product);
    assert!(matches!(&inputs[0], Figure::Price { unit, .. } if unit == "MXN/units"));
    let Figure::Calculated {
        value: units,
        unit,
        formula,
        inputs,
        ..
    } = &inputs[1]
    else {
        panic!("the units are not calculated: {:?}", inputs[1]);
    };
    assert_eq!(*units, number("3578226270"));
    assert_eq!(unit, "units");
    assert_eq!(*formula, Formula::Quotient);
    assert_eq!(inputs[0].number(), Some((number("17891131350"), "shares")));
    assert!(matches!(
        &inputs[1],
        Figure::Given { value, origin: Given::SharesPerUnit, address: None, .. } if *value == number("5")
    ));
}

#[test]
fn the_newest_count_of_a_filing_counts_in_any_order() {
    let filed = date(2025, 4, 28);
    let facts = [
        shares(filed, date(2024, 12, 31), "17000000000"),
        shares(filed, date(2025, 3, 31), "17891131350"),
    ];
    let prices = [reported_by_funds(date(2025, 4, 30), "190.5", PESOS)];
    let value = since(&units_of_five(&facts, &prices), filed);
    assert_eq!(value.number(), Some((number("681652104435"), PESOS)));
}

#[test]
fn a_class_that_is_traded_share_by_share_has_no_step_for_units() {
    let company = Simple::new(
        &[(date(2020, 2, 1), date(2020, 1, 20), "100")],
        &[(date(2020, 2, 28), "10")],
        Vec::new(),
    );
    let value = since(&company.market(), date(2020, 2, 1));
    let Figure::Calculated { inputs, .. } = &value else {
        panic!("not calculated: {value:?}");
    };
    assert!(matches!(inputs[1], Figure::Reported { .. }));
}

#[test]
fn the_currency_of_the_statements_is_the_one_of_the_newest_public_filing() {
    let first = date(2021, 4, 28);
    let second = date(2022, 4, 27);
    let mut facts = vec![
        revenue(first, date(2021, 3, 31), PESOS),
        revenue(first, date(2020, 3, 31), PESOS),
        // One amount in another currency does not change the currency of a filing.
        revenue(first, date(2021, 3, 31), DOLLARS),
        revenue(second, date(2022, 3, 31), DOLLARS),
        // An amount for each share and a number of shares are not amounts of money.
        mexican(second, date(2022, 3, 31), "Earnings", "MXN/shares", "2"),
        shares(second, date(2022, 3, 31), "100"),
    ];
    facts[5].value = Some(number("100"));
    let currencies = Currencies::of(&facts);
    assert_eq!(currencies.on(date(2021, 4, 27)), None);
    assert_eq!(currencies.on(first), Some(PESOS));
    assert_eq!(currencies.on(date(2022, 4, 26)), Some(PESOS));
    assert_eq!(currencies.on(second), Some(DOLLARS));
    assert_eq!(currencies.newest(), Some(DOLLARS));
    assert_eq!(Currencies::of(&[]).newest(), None);
}

#[test]
fn a_typed_price_has_the_currency_of_the_newest_statements() {
    let filed = date(2025, 4, 28);
    let end = date(2025, 3, 31);
    let facts = [shares(filed, end, "1000"), revenue(filed, end, PESOS)];
    let market = units_of_five(&facts, &[]);
    let today = date(2025, 6, 2);
    let values = BTreeMap::from([("FEMSAUBD".to_owned(), number("200"))]);
    let typed = market.typed(today, &values, today).expect("a price");
    assert_eq!(typed.prices()[0].currency, PESOS);
    let worth = market.worth(Some(typed));
    assert_eq!(worth.currency, PESOS);
    let value = worth.value.expect("a value");
    assert_eq!(value.number(), Some((number("40000"), PESOS)));

    // A price that was typed in another currency does not count.
    let mut dollars = reported_by_funds(today, "10", DOLLARS);
    dollars.origin = PriceOrigin::Typed;
    let worth = market.worth(Quote::new(vec![dollars]));
    assert!(worth.prices.is_empty());
    assert_eq!(worth.value, None);
}

#[test]
fn a_company_without_statements_types_prices_in_dollars() {
    let company = Simple::new(
        &[(date(2020, 2, 1), date(2020, 1, 20), "100")],
        &[],
        Vec::new(),
    );
    assert_eq!(company.market().worth(None).currency, DOLLARS);
}

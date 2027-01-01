use jiff::civil::date;
use rust_decimal::Decimal;

use super::{Inputs, Numbers, RATIOS, Ratio};
use crate::fact::{FilingKey, Place, PlaceKind};
use crate::figure::{
    Cause, Figure, Formula, Given, Meaningless, Missing, NotApplicable, Note, Source,
};
use crate::period::Period;

/// Measures that the ratios use.
const MEASURES: &[&str] = &[
    "revenue",
    "cost_of_revenue",
    "gross_profit",
    "operating_income",
    "interest_expense",
    "income_before_tax",
    "income_tax",
    "net_income",
    "net_income_to_parent",
    "net_income_to_common",
    "ebit",
    "ebitda",
    "cash",
    "short_term_investments",
    "receivables",
    "inventories",
    "current_assets",
    "assets",
    "payables",
    "current_liabilities",
    "temporary_equity",
    "equity_of_parent",
    "equity_of_minority_owners",
    "total_equity",
    "preferred_equity",
    "total_debt",
    "net_debt",
    "invested_capital",
    "dividends_paid",
    "preferred_dividends_paid",
    "free_cash_flow",
];
/// Measures that a ratio leaves out if the company does not have them.
const LEFT_OUT: [&str; 5] = [
    "short_term_investments",
    "temporary_equity",
    "equity_of_minority_owners",
    "preferred_equity",
    "preferred_dividends_paid",
];
/// Rounds of the test with numbers by chance.
const ROUNDS: usize = 4_000;

fn quarter() -> Period {
    Period {
        start: Some(date(2025, 10, 1)),
        end: date(2025, 12, 31),
    }
}

fn year(year: i16) -> Period {
    Period {
        start: Some(date(year, 1, 1)),
        end: date(year, 12, 31),
    }
}

/// An amount that a company reported in millions.
fn millions(amount: Decimal, period: Period) -> Figure {
    let accession = "0000000001-26-000001".to_owned();
    Figure::Reported {
        value: amount * Decimal::from(1_000_000),
        unit: "USD".to_owned(),
        period,
        decimals: Some(-6),
        source: Box::new(Source {
            label: None,
            tag: "Amount".to_owned(),
            namespace: "http://fasb.org/us-gaap/2025".to_owned(),
            negated: false,
            filing: FilingKey {
                source: crate::fact::Source::Sec,
                cik: Some(1),
                accession: accession.clone(),
                form: "10-K".to_owned(),
                filed: date(2026, 2, 1),
            },
            scale: 6,
            place: Place {
                kind: PlaceKind::Inline,
                accession,
                document: "report.htm".to_owned(),
                anchor: None,
            },
        }),
        notes: Vec::new(),
        versions: Vec::new(),
    }
}

fn missing(period: Period) -> Figure {
    Figure::Missing {
        period,
        reason: Missing::NotReported,
    }
}

/// A company with a quarter, its 12 months and the 12 months before.
#[derive(Clone)]
struct Company {
    measures: Vec<String>,
    periods: [Period; 3],
    figures: [Vec<Figure>; 3],
    market: Option<Figure>,
}

impl Company {
    /// All amounts are 100 in the quarter, 400 in the 12 months, 300 in the ones before.
    fn new() -> Self {
        let periods = [quarter(), year(2025), year(2024)];
        let amounts = [100, 400, 300].map(Decimal::from);
        let all = |place: usize| vec![millions(amounts[place], periods[place]); MEASURES.len()];
        Self {
            measures: MEASURES.iter().map(|id| (*id).to_owned()).collect(),
            periods,
            figures: [all(0), all(1), all(2)],
            market: Some(millions(Decimal::from(5_000), year(2025))),
        }
    }

    fn with(mut self, id: &str, amounts: [i64; 3]) -> Self {
        for (place, amount) in amounts.into_iter().enumerate() {
            let measure = self.place(id);
            self.figures[place][measure] = millions(amount.into(), self.periods[place]);
        }
        self
    }

    fn with_figure(mut self, id: &str, make: impl Fn(Period) -> Figure) -> Self {
        for place in 0..3 {
            let measure = self.place(id);
            self.figures[place][measure] = make(self.periods[place]);
        }
        self
    }

    fn place(&self, id: &str) -> usize {
        self.measures
            .iter()
            .position(|one| one == id)
            .expect("a measure")
    }

    fn ratio(&self, id: &str) -> Figure {
        let [own, year, before] = [0, 1, 2].map(|place| Numbers {
            period: self.periods[place],
            figures: &self.figures[place],
        });
        Ratio::find(id).expect("a ratio").figure(&Inputs {
            measures: &self.measures,
            own,
            year: Some(year),
            before: Some(before),
            market: self.market.clone(),
        })
    }

    fn value(&self, id: &str) -> Decimal {
        let figure = self.ratio(id);
        figure.number().expect("a number").0
    }
}

fn cause(figure: &Figure) -> Cause {
    figure.cause().expect("no number")
}

fn number(text: &str) -> Decimal {
    text.parse().expect("a number")
}

#[test]
fn a_quarter_uses_the_flows_of_12_months_except_in_margins() {
    let company = Company::new()
        .with("revenue", [200, 1_000, 900])
        .with("net_income", [50, 100, 90])
        .with("assets", [600, 600, 400]);
    assert_eq!(company.value("net_margin"), number("0.25"));
    assert_eq!(company.value("return_on_assets"), number("0.2"));
    assert_eq!(company.value("asset_turnover"), number("2"));
    assert_eq!(company.ratio("net_margin").period(), quarter());
    assert_eq!(company.ratio("return_on_assets").period(), year(2025));
}

#[test]
fn the_days_of_the_cycle_come_from_the_real_length_of_the_period() {
    let company = Company::new()
        .with("cost_of_revenue", [0, 730, 700])
        .with("revenue", [0, 3_650, 3_000])
        .with("inventories", [0, 150, 50])
        .with("receivables", [0, 250, 150])
        .with("payables", [0, 40, 80]);
    assert_eq!(company.value("days_of_inventory"), number("50"));
    assert_eq!(company.value("days_of_receivables"), number("20"));
    assert_eq!(company.value("days_of_payables"), number("30"));
    let cycle = company.ratio("cash_conversion_cycle");
    assert_eq!(cycle.number(), Some((number("40"), "days")));
    let Figure::Calculated { inputs, .. } = company.ratio("days_of_receivables") else {
        panic!("not calculated");
    };
    let Figure::Calculated { inputs, .. } = &inputs[1] else {
        panic!("not calculated");
    };
    assert!(matches!(
        inputs[1],
        Figure::Given {
            origin: Given::Days,
            value,
            address: None,
            ..
        } if value == Decimal::from(365)
    ));
}

#[test]
fn the_three_leverages_belong_together() {
    let company = Company::new()
        .with("revenue", [0, 1_100, 1_000])
        .with("ebit", [0, 250, 200])
        .with("net_income_to_common", [0, 150, 100]);
    assert_eq!(company.value("operating_leverage"), number("2.5"));
    assert_eq!(company.value("financial_leverage"), number("2"));
    assert_eq!(company.value("total_leverage"), number("5"));
}

#[test]
fn a_change_below_the_limit_or_from_a_loss_divides_nothing() {
    let company = |revenue| {
        Company::new()
            .with("revenue", [0, revenue, 10_000])
            .with("ebit", [0, 250, 200])
    };
    let small = Cause::Meaningless {
        reason: Meaningless::SmallChange,
    };
    for revenue in [9_901, 10_000, 10_099] {
        assert_eq!(cause(&company(revenue).ratio("operating_leverage")), small);
    }
    for (revenue, expected) in [(9_900, "-25"), (10_100, "25")] {
        assert_eq!(
            company(revenue).value("operating_leverage"),
            number(expected)
        );
    }
    let after_a_loss = Company::new()
        .with("revenue", [0, 1_100, 1_000])
        .with("ebit", [0, 250, -200]);
    let negative = Cause::Meaningless {
        reason: Meaningless::NegativeBase,
    };
    assert_eq!(cause(&after_a_loss.ratio("operating_leverage")), negative);
}

#[test]
fn a_negative_or_tiny_base_has_no_meaning() {
    for equity in [-5, 0, 9] {
        let company = Company::new().with("total_equity", [equity, 400, 300]);
        assert_eq!(
            cause(&company.ratio("debt_to_equity")),
            Cause::Meaningless {
                reason: Meaningless::NegativeBase
            },
            "{equity}"
        );
    }
    let company = Company::new().with("total_equity", [10, 400, 300]);
    assert_eq!(company.value("debt_to_equity"), number("10"));
    // The average of a loss and a gain can look right, but it is not a base.
    let company = Company::new().with("equity_of_parent", [900, 900, -100]);
    assert!(matches!(
        cause(&company.ratio("return_on_equity")),
        Cause::Meaningless { .. }
    ));
}

/// Without a price there is no value, and an inventory that a company cannot have is more than a missing one.
#[test]
fn the_most_basic_reason_is_the_one_that_shows() {
    let none = |period| Figure::NotApplicable {
        period,
        reason: NotApplicable::NoSuchItem,
    };
    let company = Company::new()
        .with_figure("inventories", none)
        .with_figure("receivables", missing)
        .with("cost_of_revenue", [0, -1, -1]);
    assert_eq!(
        cause(&company.ratio("cash_conversion_cycle")),
        Cause::NotApplicable {
            reason: NotApplicable::NoSuchItem
        }
    );
    let mut company = Company::new().with("ebitda", [0, -5, -5]);
    company.market = None;
    assert_eq!(
        cause(&company.ratio("enterprise_value_to_ebitda")),
        Cause::Missing {
            reason: Missing::NoPrice
        }
    );
}

#[test]
fn an_oldest_year_has_no_average() {
    let company = Company::new();
    let figure = Ratio::find("return_on_assets")
        .expect("a ratio")
        .figure(&Inputs {
            measures: &company.measures,
            own: Numbers {
                period: company.periods[1],
                figures: &company.figures[1],
            },
            year: Some(Numbers {
                period: company.periods[1],
                figures: &company.figures[1],
            }),
            before: None,
            market: None,
        });
    assert_eq!(
        cause(&figure),
        Cause::Missing {
            reason: Missing::Incomplete
        }
    );
}

/// Names what a ratio left out, in all its parts.
fn left_out(figure: &Figure, names: &mut Vec<String>) {
    let (Figure::Calculated { inputs, .. } | Figure::NoResult { inputs, .. }) = figure else {
        return;
    };
    for note in figure.notes() {
        if let Note::LeftOut { measures } = note {
            names.extend(measures.iter().cloned());
        }
    }
    for input in inputs {
        left_out(input, names);
    }
}

/// Checks that a result has a number only if every part of it has one.
fn check_parts(figure: &Figure) {
    if let Figure::Calculated {
        inputs, formula, ..
    } = figure
    {
        for input in inputs {
            assert!(input.number().is_some(), "{figure:?}");
            check_parts(input);
        }
        if *formula == Formula::Quotient {
            let divisor = inputs[1].number().expect("a number").0;
            assert!(!divisor.is_zero(), "{figure:?}");
        }
    }
}

/// Numbers by chance that are the same in each run.
struct Chance(u64);

impl Chance {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).expect("31 bits") % end
    }
}

/// Every ratio of companies with losses, zeros, amounts of one million and of trillions, and holes.
#[test]
fn no_ratio_has_a_number_that_its_inputs_do_not_support() {
    let amounts = [
        0, 1, -1, 12, -350, 4_000, 4_010, -90_000, 7_000_000, 7_900_000,
    ];
    let mut chance = Chance(20_261_224);
    let mut numbers = 0;
    for _ in 0..ROUNDS {
        let mut company = Company::new();
        for (figures, period) in company.figures.iter_mut().zip(company.periods) {
            for figure in figures {
                *figure = match chance.below(20) {
                    0 => missing(period),
                    1 => Figure::NotApplicable {
                        period,
                        reason: NotApplicable::NoSuchItem,
                    },
                    // Most numbers are positive, or few ratios would have a result.
                    2..=5 => millions(amounts[chance.below(amounts.len())].into(), period),
                    _ => millions((1_000 + chance.below(9_000)).into(), period),
                };
            }
        }
        for ratio in RATIOS {
            let figure = company.ratio(ratio.id);
            check_parts(&figure);
            assert!(
                figure.number().is_some() != figure.cause().is_some(),
                "{figure:?}"
            );
            numbers += usize::from(figure.number().is_some());
        }
        let leverage = ["operating_leverage", "financial_leverage", "total_leverage"]
            .map(|id| company.ratio(id).number().map(|(value, _)| value));
        if let [Some(operating), Some(financial), Some(total)] = leverage {
            // Each of the three is rounded to eight decimals.
            let room = (operating.abs() + financial.abs() + Decimal::ONE) * number("0.00000001");
            assert!(
                (operating * financial - total).abs() <= room,
                "{leverage:?}"
            );
        }
    }
    assert!(numbers > ROUNDS * RATIOS.len() / 3, "{numbers}");
}

/// Takes away one measure after the other. Each ratio that changes loses its number or names what it left out.
#[test]
fn a_missing_input_never_gives_a_number() {
    let company = Company::new()
        .with("revenue", [100, 900, 300])
        .with("ebit", [100, 700, 300])
        .with("preferred_equity", [50, 50, 50]);
    let mut used = Vec::new();
    for ratio in RATIOS {
        let before = company.ratio(ratio.id);
        assert!(before.number().is_some(), "{} {before:?}", ratio.id);
        for id in MEASURES {
            let after = company.clone().with_figure(id, missing).ratio(ratio.id);
            if after == before {
                continue;
            }
            used.push(*id);
            let mut names = Vec::new();
            left_out(&after, &mut names);
            let is_named = after.number().is_some() && names.contains(&(*id).to_owned());
            assert_eq!(is_named, LEFT_OUT.contains(id), "{} {id}", ratio.id);
            assert_eq!(after.number().is_none(), !is_named, "{} {id}", ratio.id);
        }
    }
    for id in MEASURES {
        assert!(used.contains(id), "no ratio uses {id}");
    }
}

#[test]
fn amounts_in_two_currencies_make_no_ratio() {
    let euros = |period| match millions(Decimal::from(300), period) {
        Figure::Reported {
            value,
            period,
            decimals,
            source,
            notes,
            versions,
            ..
        } => Figure::Reported {
            value,
            unit: "EUR".to_owned(),
            period,
            decimals,
            source,
            notes,
            versions,
        },
        other => other,
    };
    let company = Company::new().with_figure("revenue", euros);
    let margin = company.ratio("net_margin");
    assert!(margin.number().is_none());
    assert_eq!(
        margin.cause(),
        Some(Cause::Missing {
            reason: Missing::CurrencyChanged
        })
    );
}

#[test]
fn every_ratio_has_its_own_name() {
    for (place, ratio) in RATIOS.iter().enumerate() {
        let same = RATIOS.iter().position(|other| other.id == ratio.id);
        assert_eq!(same, Some(place), "{}", ratio.id);
        assert!(!MEASURES.contains(&ratio.id), "{}", ratio.id);
    }
}

#[test]
fn a_restated_number_makes_no_change_and_only_a_close_average_with_an_older_one() {
    let restated = |by: Option<i64>| {
        Company::new().with_figure("assets", |period| {
            millions(400.into(), period).with_note(Note::YearBeforeDiffers {
                filings: ["b".to_owned(), "a".to_owned()],
                by: by.map(|by| Decimal::from(by * 1_000_000)),
            })
        })
    };
    let mixed = Cause::Missing {
        reason: Missing::BasisChanged,
    };
    // Four of 400 is 1%, so the average is wrong by 0.5% at most.
    assert!(restated(Some(4)).ratio("asset_turnover").number().is_some());
    for by in [Some(5), None] {
        assert_eq!(cause(&restated(by).ratio("asset_turnover")), mixed);
    }

    let company = Company::new().with_figure("revenue", |period| {
        millions(400.into(), period).with_note(Note::YearBeforeDiffers {
            filings: ["b".to_owned(), "a".to_owned()],
            by: Some(Decimal::ONE),
        })
    });
    assert_eq!(cause(&company.ratio("operating_leverage")), mixed);
    // A margin needs only one period.
    assert!(company.ratio("net_margin").number().is_some());
}

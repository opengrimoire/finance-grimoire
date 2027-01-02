//! Small made-up filings of a company whose fiscal year is the calendar year.

use jiff::civil::date;

use super::*;
use crate::fact::{FilingKey, Place, PlaceKind};
use crate::measures::{
    AccountingStandard, Alternative, Exception, MistakenUnit, Origin, Term, WrongQuarter,
};

/// The accounting standard of the made-up filings.
const STANDARD: &str = "us-gaap";

/// Lines of the income statement that only make it long enough to be a column.
const REVENUE: &str = "Revenues";
const COSTS: &str = "CostOfRevenue";
const NET_INCOME: &str = "NetIncomeLoss";
const PER_SHARE: &str = "EarningsPerShareBasic";
const SHARES: &str = "WeightedAverageNumberOfSharesOutstandingBasic";

fn term(tag: &str) -> Term {
    Term {
        tag: tag.to_owned(),
        also: Vec::new(),
        minus: false,
        either_sign: false,
        optional: false,
        origin: Origin::Face,
        dimensions: String::new(),
        since: None,
        filed_before: None,
    }
}

fn measure(id: &str, kind: Kind, tags: &[&str]) -> Measure {
    Measure {
        id: id.to_owned(),
        statement: Statement::Income,
        also_in: None,
        kind,
        quantity: Quantity::Money,
        tags: usual(
            tags.iter()
                .map(|tag| Alternative(vec![term(tag)]))
                .collect(),
        ),
        none_when_absent: false,
        formula: None,
    }
}

/// Makes the alternatives of a measure for the standard of the made-up filings.
fn usual(alternatives: Vec<Alternative>) -> BTreeMap<String, Vec<Alternative>> {
    BTreeMap::from([(STANDARD.to_owned(), alternatives)])
}

/// Returns the alternatives of a measure for the standard of the made-up filings.
fn usual_of(measure: &mut Measure) -> &mut Vec<Alternative> {
    measure.tags.entry(STANDARD.to_owned()).or_default()
}

fn exception(measure: &str) -> Exception {
    Exception {
        company: "acme".to_owned(),
        measure: measure.to_owned(),
        absent: false,
        tags: Vec::new(),
        only: false,
        formula: None,
        mistaken_unit: None,
        wrong: Vec::new(),
        reason: "test".to_owned(),
        filing: "https://www.sec.gov/".to_owned(),
    }
}

fn measures() -> Measures {
    let combination = |plus: &[&str], minus: &[&str], optional: &[&str]| {
        let list = |ids: &[&str]| ids.iter().map(|&id| id.to_owned()).collect::<Vec<_>>();
        Some(Combination {
            plus: list(plus),
            minus: list(minus),
            optional: list(optional).into_iter().collect(),
            rest: false,
        })
    };
    Measures {
        version: 1,
        standards: vec![AccountingStandard {
            id: STANDARD.to_owned(),
            namespaces: vec!["/us-gaap/".to_owned()],
        }],
        measures: vec![
            measure("revenue", Kind::Flow, &[REVENUE, "SalesRevenueNet"]),
            measure("costs", Kind::Flow, &[COSTS]),
            measure("research", Kind::Flow, &["Research"]),
            measure("net_income", Kind::Flow, &[NET_INCOME]),
            Measure {
                formula: combination(
                    &["revenue"],
                    &["costs", "research", "net_income"],
                    &["research"],
                ),
                ..measure("other", Kind::Flow, &[])
            },
            Measure {
                quantity: Quantity::PerShare,
                ..measure("per_share", Kind::Average, &[PER_SHARE])
            },
            Measure {
                quantity: Quantity::Shares,
                ..measure("shares", Kind::Average, &[SHARES])
            },
        ],
        exceptions: Vec::new(),
    }
}

/// Collects the filings of a test.
#[derive(Default)]
struct Company {
    facts: Vec<Fact>,
    lines: Vec<Line>,
}

impl Company {
    /// Adds an income statement: for each period, its numbers by tag.
    fn file(mut self, accession: &str, filed: Date, periods: &[(Period, &[(&str, i64)])]) -> Self {
        let filing = FilingKey {
            source: crate::fact::Source::Sec,
            cik: Some(1),
            accession: accession.to_owned(),
            form: "10-Q".to_owned(),
            filed,
        };
        let mut tags = BTreeSet::new();
        for (period, numbers) in periods {
            for &(tag, value) in *numbers {
                tags.insert(tag);
                self.facts.push(fact(&filing, tag, value, *period));
            }
        }
        for (position, tag) in (0..).zip(tags) {
            self.lines.push(Line {
                filing: filing.clone(),
                role: "income".to_owned(),
                title: "Income".to_owned(),
                statement: Some(Statement::Income),
                position,
                depth: 0,
                namespace: namespace(tag),
                tag: tag.to_owned(),
                label: tag.to_owned(),
                heading: false,
                negated: false,
                total: false,
            });
        }
        self
    }

    /// Returns the columns that were known on a day.
    fn known_at(&self, measures: &Measures, splits: &[Split], day: Option<Date>) -> Standardized {
        let calendar = Calendar { year_end_month: 12 };
        measures.validate().expect("valid measures");
        Standardizer::new(measures, splits, "acme", calendar, &self.facts, &self.lines)
            .known_at(day)
    }
}

fn namespace(tag: &str) -> String {
    if tag.starts_with("Own") {
        "http://acme.com/2020".to_owned()
    } else {
        "http://fasb.org/us-gaap/2020".to_owned()
    }
}

fn fact(filing: &FilingKey, tag: &str, value: i64, period: Period) -> Fact {
    let unit = match tag {
        PER_SHARE => "USD/shares",
        SHARES => "shares",
        _ => "USD",
    };
    Fact {
        filing: filing.clone(),
        standard: STANDARD.to_owned(),
        namespace: namespace(tag),
        tag: tag.to_owned(),
        dimensions: String::new(),
        unit: Some(unit.to_owned()),
        period_start: period.start,
        period_end: period.end,
        value: Some(Decimal::from(value)),
        text: None,
        decimals: Some(0),
        scale: 0,
        statement: Some(Statement::Income),
        place: Place {
            kind: PlaceKind::Statement,
            accession: filing.accession.clone(),
            document: "report.htm".to_owned(),
            anchor: None,
        },
    }
}

/// Returns the months of a year, both included.
fn months(year: i16, first: i8, last: i8) -> Period {
    Period {
        start: Some(date(year, first, 1)),
        end: date(year, last, 1).last_of_month(),
    }
}

fn numbers(revenue: i64, costs: i64, net_income: i64) -> [(&'static str, i64); 3] {
    [(REVENUE, revenue), (COSTS, costs), (NET_INCOME, net_income)]
}

/// Files the three quarterly reports and the annual one, with 100, 200, 300 and 400 of revenue.
fn plain_year(year: i16) -> Company {
    Company::default()
        .file(
            "q1",
            date(year, 5, 1),
            &[(months(year, 1, 3), &numbers(100, 60, 30))],
        )
        .file(
            "q2",
            date(year, 8, 1),
            &[
                (months(year, 4, 6), &numbers(200, 120, 60)),
                (months(year, 1, 6), &numbers(300, 180, 90)),
            ],
        )
        .file(
            "q3",
            date(year, 11, 1),
            &[
                (months(year, 7, 9), &numbers(300, 180, 90)),
                (months(year, 1, 9), &numbers(600, 360, 180)),
            ],
        )
        .file(
            "year",
            date(year + 1, 2, 1),
            &[(months(year, 1, 12), &numbers(1000, 600, 300))],
        )
}

fn figure<'c>(result: &'c Standardized, year: i16, span: Span, id: &str) -> &'c Figure {
    let position = measures().position(id).expect("known measure");
    let column = result
        .columns
        .iter()
        .find(|column| column.year == year && column.span == span)
        .expect("known column");
    &column.figures[position]
}

fn value(result: &Standardized, year: i16, span: Span, id: &str) -> Option<i64> {
    let (number, _) = figure(result, year, span, id).number()?;
    i64::try_from(number).ok()
}

fn missing(result: &Standardized, year: i16, span: Span, id: &str) -> Option<Missing> {
    match figure(result, year, span, id) {
        Figure::Missing { reason, .. } => Some(*reason),
        _ => None,
    }
}

#[test]
fn the_fourth_quarter_is_the_year_without_nine_months() {
    let result = plain_year(2020).known_at(&measures(), &[], None);
    let fourth = figure(&result, 2020, Span::Quarter(4), "revenue");
    let Figure::Calculated {
        value,
        formula,
        inputs,
        period,
        measure,
        ..
    } = fourth
    else {
        panic!("not calculated: {fourth:?}");
    };
    assert_eq!(*value, Decimal::from(400));
    assert_eq!(*formula, Formula::Difference);
    assert_eq!(*period, months(2020, 10, 12));
    assert_eq!(measure.as_deref(), Some("revenue"));
    let sources: Vec<_> = inputs
        .iter()
        .map(|input| match input {
            Figure::Reported { source, .. } => source.filing.accession.as_str(),
            other => panic!("not reported: {other:?}"),
        })
        .collect();
    assert_eq!(sources, ["year", "q3"]);
}

/// Files a plain year whose annual report also gives these numbers for the fourth quarter.
fn year_with_fourth_quarter(fourth: &[(&str, i64)]) -> Company {
    let mut company = plain_year(2020);
    let annual =
        Company::default().file("year", date(2021, 2, 1), &[(months(2020, 10, 12), fourth)]);
    company.facts.extend(annual.facts);
    company
}

#[test]
fn a_report_with_the_whole_fourth_quarter_is_read_like_the_other_quarters() {
    // The year without nine months is 400, 240 and 120. The company restated the year, so it says more.
    let company = year_with_fourth_quarter(&numbers(405, 245, 125));
    let result = company.known_at(&measures(), &[], None);
    let fourth = Span::Quarter(4);
    assert_eq!(value(&result, 2020, fourth, "revenue"), Some(405));
    assert_eq!(value(&result, 2020, fourth, "costs"), Some(245));
    assert!(matches!(
        figure(&result, 2020, fourth, "revenue"),
        Figure::Reported { .. }
    ));
}

#[test]
fn a_fourth_quarter_of_only_some_lines_leaves_the_other_lines_derived() {
    let company = year_with_fourth_quarter(&[(REVENUE, 405)]);
    let result = company.known_at(&measures(), &[], None);
    let fourth = Span::Quarter(4);
    assert_eq!(value(&result, 2020, fourth, "costs"), Some(240));
}

/// One wrong number does not make the report one of only some lines.
#[test]
fn a_wrong_number_in_the_whole_fourth_quarter_leaves_the_other_lines_as_reported() {
    let company = year_with_fourth_quarter(&numbers(405, 245, 125));
    let mut rules = measures();
    rules.exceptions.push(Exception {
        wrong: vec![WrongQuarter {
            accession: "year".to_owned(),
            year: 2020,
            quarter: 4,
        }],
        ..exception("revenue")
    });
    let result = company.known_at(&rules, &[], None);
    let fourth = Span::Quarter(4);
    assert_eq!(value(&result, 2020, fourth, "revenue"), None);
    assert_eq!(value(&result, 2020, fourth, "costs"), Some(245));
}

#[test]
fn twelve_months_are_four_quarters_or_the_year_itself() {
    let mut company = plain_year(2020);
    company = company.file(
        "next",
        date(2021, 5, 1),
        &[
            (months(2021, 1, 3), &numbers(150, 90, 40)),
            (months(2020, 1, 3), &numbers(100, 60, 30)),
        ],
    );
    let result = company.known_at(&measures(), &[], None);
    assert_eq!(
        value(&result, 2020, Span::LastTwelveMonths(4), "revenue"),
        Some(1000)
    );
    assert_eq!(
        value(&result, 2021, Span::LastTwelveMonths(1), "revenue"),
        Some(1050)
    );
    assert!(matches!(
        figure(&result, 2020, Span::LastTwelveMonths(4), "revenue"),
        Figure::Reported { .. }
    ));
    assert!(
        result
            .columns
            .iter()
            .all(|column| column.year == 2021
                || !matches!(column.span, Span::LastTwelveMonths(1..=3)))
    );
}

#[test]
fn a_restatement_never_mixes_with_older_numbers() {
    // The annual report moves a sold business out of revenue, and no newer report repeats the nine months.
    let mut company = plain_year(2020);
    company.facts.retain(|fact| fact.filing.accession != "year");
    company.lines.retain(|line| line.filing.accession != "year");
    let company = company
        .file(
            "before",
            date(2020, 2, 1),
            &[(months(2019, 1, 12), &numbers(900, 540, 270))],
        )
        .file(
            "year",
            date(2021, 2, 1),
            &[
                (months(2020, 1, 12), &numbers(800, 480, 300)),
                (months(2019, 1, 12), &numbers(700, 420, 270)),
            ],
        );
    let result = company.known_at(&measures(), &[], None);
    let fourth = Span::Quarter(4);
    assert_eq!(
        missing(&result, 2020, fourth, "revenue"),
        Some(Missing::BasisChanged)
    );
    // Net income did not change, so its quarter is right.
    assert_eq!(value(&result, 2020, fourth, "net_income"), Some(120));
    // The gap is not hidden in the calculated line.
    assert_eq!(
        missing(&result, 2020, fourth, "other"),
        Some(Missing::BasisChanged)
    );

    // One year later the quarterly report gives the nine months on the new basis.
    let company = company.file(
        "later",
        date(2021, 11, 1),
        &[
            (months(2021, 1, 9), &numbers(500, 300, 190)),
            (months(2020, 1, 9), &numbers(450, 270, 180)),
        ],
    );
    // The change could still lie on either side of the annual report.
    let result = company.known_at(&measures(), &[], None);
    assert_eq!(
        missing(&result, 2020, fourth, "revenue"),
        Some(Missing::BasisChanged)
    );

    // The next annual report repeats the year, so the change lies before the first one.
    let company = company.file(
        "next year",
        date(2022, 2, 1),
        &[
            (months(2021, 1, 12), &numbers(900, 540, 330)),
            (months(2020, 1, 12), &numbers(800, 480, 300)),
        ],
    );
    let result = company.known_at(&measures(), &[], None);
    assert_eq!(value(&result, 2020, fourth, "revenue"), Some(350));
    // On an earlier day, nobody could know that.
    let result = company.known_at(&measures(), &[], Some(date(2021, 3, 1)));
    assert_eq!(
        missing(&result, 2020, fourth, "revenue"),
        Some(Missing::BasisChanged)
    );
}

#[test]
fn an_older_day_shows_the_older_numbers() {
    let company = plain_year(2020).file(
        "next",
        date(2022, 2, 1),
        &[
            (months(2021, 1, 12), &numbers(1200, 700, 400)),
            (months(2020, 1, 12), &numbers(990, 600, 290)),
        ],
    );
    let measures = measures();
    let now = company.known_at(&measures, &[], None);
    assert_eq!(value(&now, 2020, Span::Year, "revenue"), Some(990));
    let before = company.known_at(&measures, &[], Some(date(2021, 12, 31)));
    assert_eq!(value(&before, 2020, Span::Year, "revenue"), Some(1000));

    // The shown number keeps the way to the older one, and only a real change counts.
    let revenue = figure(&now, 2020, Span::Year, "revenue");
    let [older] = revenue.versions() else {
        panic!("one other number: {revenue:?}");
    };
    let Figure::Reported { value, source, .. } = older else {
        panic!("a reported number: {older:?}");
    };
    assert_eq!(*value, Decimal::from(1000));
    assert_eq!(source.filing.accession, "year");
    assert_eq!(source.label.as_deref(), Some(REVENUE));
    assert!(older.versions().is_empty());
    let costs = figure(&now, 2020, Span::Year, "costs");
    let before_revenue = figure(&before, 2020, Span::Year, "revenue");
    assert!(costs.versions().is_empty() && before_revenue.versions().is_empty());
    // The quarters still add up to the older number.
    assert_eq!(revenue.notes(), [Note::QuartersDiffer]);
    assert!(costs.notes().is_empty() && before_revenue.notes().is_empty());
    assert!(before.columns.iter().all(|column| column.year == 2020));
    assert!(
        company
            .known_at(&measures, &[], Some(date(2020, 1, 1)))
            .columns
            .is_empty()
    );
    let published = now
        .columns
        .iter()
        .find(|column| column.year == 2020 && column.span == Span::Year)
        .and_then(|column| column.published);
    assert_eq!(published, Some(date(2021, 2, 1)));
}

#[test]
fn a_new_tag_needs_a_proof_that_it_means_the_same() {
    let year = |tag, value| [(tag, value), (COSTS, 600), (NET_INCOME, 300)];
    let mut company = plain_year(2020);
    company.facts.retain(|fact| fact.filing.accession != "year");
    company.lines.retain(|line| line.filing.accession != "year");
    let company = company.file(
        "year",
        date(2021, 2, 1),
        &[(months(2020, 1, 12), &year("SalesRevenueNet", 1000))],
    );
    let result = company.known_at(&measures(), &[], None);
    let fourth = Span::Quarter(4);
    assert_eq!(
        missing(&result, 2020, fourth, "revenue"),
        Some(Missing::BasisChanged)
    );
    let company = company.file(
        "later",
        date(2021, 11, 1),
        &[
            (
                months(2021, 1, 9),
                &[("SalesRevenueNet", 700), (COSTS, 400), (NET_INCOME, 190)],
            ),
            (
                months(2020, 1, 9),
                &[("SalesRevenueNet", 600), (COSTS, 360), (NET_INCOME, 180)],
            ),
        ],
    );
    let result = company.known_at(&measures(), &[], None);
    assert_eq!(value(&result, 2020, fourth, "revenue"), Some(400));
}

#[test]
fn numbers_for_each_share_are_only_reported() {
    let whole = [
        (REVENUE, 1000),
        (COSTS, 600),
        (NET_INCOME, 300),
        (PER_SHARE, 8),
        (SHARES, 40),
    ];
    let mut company = plain_year(2020);
    company.facts.retain(|fact| fact.filing.accession != "year");
    company.lines.retain(|line| line.filing.accession != "year");
    let without = Company {
        facts: company.facts.clone(),
        lines: company.lines.clone(),
    }
    .file("year", date(2021, 2, 1), &[(months(2020, 1, 12), &whole)]);
    let result = without.known_at(&measures(), &[], None);
    let fourth = Span::Quarter(4);
    assert_eq!(
        missing(&result, 2020, fourth, "per_share"),
        Some(Missing::NotDerivable)
    );
    assert_eq!(value(&result, 2020, Span::Year, "per_share"), Some(8));

    // The annual report also has a table of quarters with some of the lines.
    let with = company.file(
        "year",
        date(2021, 2, 1),
        &[
            (months(2020, 1, 12), &whole),
            (months(2020, 10, 12), &[(PER_SHARE, 3)]),
        ],
    );
    let result = with.known_at(&measures(), &[], None);
    assert_eq!(value(&result, 2020, fourth, "per_share"), Some(3));
    assert_eq!(value(&result, 2020, fourth, "revenue"), Some(400));
}

#[test]
fn a_split_changes_only_the_filings_before_it() {
    let company = Company::default()
        .file(
            "old",
            date(2020, 2, 1),
            &[(
                months(2019, 1, 12),
                &[
                    (REVENUE, 900),
                    (NET_INCOME, 200),
                    (PER_SHARE, 20),
                    (SHARES, 10),
                ],
            )],
        )
        .file(
            "new",
            date(2021, 2, 1),
            &[(
                months(2020, 1, 12),
                &[
                    (REVENUE, 1000),
                    (NET_INCOME, 240),
                    (PER_SHARE, 6),
                    (SHARES, 40),
                ],
            )],
        );
    let split = Split {
        company: "acme".to_owned(),
        date: date(2020, 8, 31),
        ratio: Decimal::from(4),
        filing: "https://www.sec.gov/".to_owned(),
    };
    let splits = [
        split.clone(),
        Split {
            company: "other".to_owned(),
            ..split
        },
    ];
    let result = company.known_at(&measures(), &splits, None);
    let get = |result: &Standardized, year, id| value(result, year, Span::Year, id);
    assert_eq!(get(&result, 2019, "per_share"), Some(5));
    assert_eq!(get(&result, 2019, "shares"), Some(40));
    assert_eq!(get(&result, 2019, "net_income"), Some(200));
    assert_eq!(get(&result, 2020, "per_share"), Some(6));
    let Figure::Calculated {
        formula, inputs, ..
    } = figure(&result, 2019, Span::Year, "per_share")
    else {
        panic!("a number after a split is calculated");
    };
    assert_eq!(*formula, Formula::Quotient);
    assert!(matches!(inputs[1], Figure::Given { .. }));
    let before = company.known_at(&measures(), &splits, Some(date(2020, 8, 1)));
    assert_eq!(get(&before, 2019, "per_share"), Some(20));
}

#[test]
fn a_calculated_line_shows_what_the_known_lines_leave() {
    let result = plain_year(2020).known_at(&measures(), &[], None);
    assert_eq!(value(&result, 2020, Span::Year, "other"), Some(100));
    let left_out = Note::LeftOut {
        measures: vec!["research".to_owned()],
    };
    let other = figure(&result, 2020, Span::Year, "other");
    assert_eq!(other.notes(), [left_out]);
    assert_eq!(
        missing(&result, 2020, Span::Year, "research"),
        Some(Missing::NotReported)
    );
}

#[test]
fn an_exception_can_use_an_own_tag_or_say_that_there_is_no_such_item() {
    let company = Company::default().file(
        "year",
        date(2021, 2, 1),
        &[(
            months(2020, 1, 12),
            &[("OwnSales", 1000), ("Research", 50), (NET_INCOME, 300)],
        )],
    );
    let mut measures = measures();
    usual_of(&mut measures.measures[0]).push(Alternative(vec![term("OwnSales")]));
    let result = company.known_at(&measures, &[], None);
    // A tag that a company invented has no known meaning, so only an exception may name it.
    assert_eq!(
        missing(&result, 2020, Span::Year, "revenue"),
        Some(Missing::NotReported)
    );
    measures.exceptions = vec![
        Exception {
            tags: vec![Alternative(vec![term("OwnSales")])],
            ..exception("revenue")
        },
        Exception {
            absent: true,
            ..exception("costs")
        },
    ];
    let result = company.known_at(&measures, &[], None);
    assert_eq!(value(&result, 2020, Span::Year, "revenue"), Some(1000));
    assert!(matches!(
        figure(&result, 2020, Span::Year, "costs"),
        Figure::NotApplicable { .. }
    ));
}

#[test]
fn a_sum_needs_its_parts_and_may_miss_the_optional_ones() {
    let mut measures = measures();
    *usual_of(&mut measures.measures[0]) = vec![Alternative(vec![
        term("Goods"),
        Term {
            optional: true,
            ..term("Services")
        },
        Term {
            minus: true,
            optional: true,
            ..term("Returns")
        },
    ])];
    let file = |numbers: &[(&str, i64)]| {
        Company::default()
            .file("year", date(2021, 2, 1), &[(months(2020, 1, 12), numbers)])
            .known_at(&measures, &[], None)
    };
    let get = |numbers: &[(&str, i64)]| value(&file(numbers), 2020, Span::Year, "revenue");
    assert_eq!(
        get(&[("Goods", 70), ("Services", 30), ("Returns", 5)]),
        Some(95)
    );
    assert_eq!(get(&[("Goods", 70), (NET_INCOME, 1)]), Some(70));
    assert_eq!(get(&[("Services", 30), (NET_INCOME, 1)]), None);
}

#[test]
fn a_line_can_change_its_name_and_its_sign() {
    let mut measures = measures();
    *usual_of(&mut measures.measures[1]) = vec![Alternative(vec![Term {
        also: vec!["CostsOfSales".to_owned()],
        either_sign: true,
        ..term(COSTS)
    }])];
    let result = Company::default()
        .file(
            "nine months",
            date(2020, 11, 1),
            &[(months(2020, 1, 9), &[(REVENUE, 750), (COSTS, 300)])],
        )
        .file(
            "year",
            date(2021, 2, 1),
            &[(
                months(2020, 1, 12),
                &[(REVENUE, 1000), ("CostsOfSales", -400)],
            )],
        )
        .known_at(&measures, &[], None);
    assert_eq!(value(&result, 2020, Span::Year, "costs"), Some(400));
    assert_eq!(value(&result, 2020, Span::Quarter(4), "costs"), Some(100));
}

#[test]
fn a_number_in_a_wrong_unit_is_corrected_and_shows_it() {
    let mut measures = measures();
    measures.exceptions = vec![Exception {
        mistaken_unit: Some(MistakenUnit {
            below: Some(Decimal::from(1000)),
            above: None,
            factor: Decimal::from(1_000_000),
        }),
        wrong: Vec::new(),
        ..exception("shares")
    }];
    let year = |accession: &str, year: i16, shares: i64| {
        Company::default().file(
            accession,
            date(year + 1, 2, 1),
            &[(months(year, 1, 12), &[(REVENUE, 1000), (SHARES, shares)])],
        )
    };
    let wrong = year("wrong", 2020, 732).known_at(&measures, &[], None);
    assert_eq!(value(&wrong, 2020, Span::Year, "shares"), Some(732_000_000));
    let Figure::Calculated {
        formula: Formula::Product,
        inputs,
        ..
    } = figure(&wrong, 2020, Span::Year, "shares")
    else {
        panic!("the correction must be visible");
    };
    assert!(matches!(
        inputs[..],
        [
            Figure::Reported { .. },
            Figure::Given {
                origin: Given::MistakenUnit,
                ..
            }
        ]
    ));
    let right = year("right", 2019, 741_000_000).known_at(&measures, &[], None);
    assert!(matches!(
        figure(&right, 2019, Span::Year, "shares"),
        Figure::Reported { .. }
    ));
}

/// One report gives the earnings for each share multiplied by 1,000.
#[test]
fn a_number_that_is_too_large_as_written_is_corrected_too() {
    let mistake = |below: Option<i64>, above: Option<i64>, factor: Decimal| {
        let mut measures = measures();
        measures.exceptions = vec![Exception {
            mistaken_unit: Some(MistakenUnit {
                below: below.map(Decimal::from),
                above: above.map(Decimal::from),
                factor,
            }),
            ..exception("per_share")
        }];
        measures
    };
    let thousandth = Decimal::new(1, 3);
    let measures = mistake(None, Some(1000), thousandth);
    let year = |accession: &str, year: i16, per_share: i64| {
        Company::default().file(
            accession,
            date(year + 1, 2, 1),
            &[(
                months(year, 1, 12),
                &[(REVENUE, 1000), (PER_SHARE, per_share)],
            )],
        )
    };
    let wrong = year("wrong", 2020, 19_000).known_at(&measures, &[], None);
    assert_eq!(value(&wrong, 2020, Span::Year, "per_share"), Some(19));
    assert!(matches!(
        figure(&wrong, 2020, Span::Year, "per_share"),
        Figure::Calculated {
            formula: Formula::Product,
            ..
        }
    ));
    let right = year("right", 2019, 12).known_at(&measures, &[], None);
    assert!(matches!(
        figure(&right, 2019, Span::Year, "per_share"),
        Figure::Reported { .. }
    ));

    // The correction links to a page of the SEC. A report of the CNBV has no page that opens, so no link.
    let link = |result: &Standardized| {
        let Figure::Calculated { inputs, .. } = figure(result, 2020, Span::Year, "per_share")
        else {
            panic!("the correction must be visible");
        };
        let [_, Figure::Given { address, .. }] = &inputs[..] else {
            panic!("a fact and its factor");
        };
        address.clone()
    };
    assert!(link(&wrong).is_some());
    let mut mexican = year("wrong", 2020, 19_000);
    let keys = mexican.facts.iter_mut().map(|fact| &mut fact.filing);
    for key in keys.chain(mexican.lines.iter_mut().map(|line| &mut line.filing)) {
        key.source = crate::fact::Source::Cnbv;
    }
    assert_eq!(link(&mexican.known_at(&measures, &[], None)), None);

    // A limit goes with a factor of its side, and a mistake has one limit.
    assert!(
        mistake(None, Some(1000), Decimal::from(1000))
            .validate()
            .is_err()
    );
    assert!(mistake(Some(1000), None, thousandth).validate().is_err());
    assert!(
        mistake(Some(10), Some(1000), thousandth)
            .validate()
            .is_err()
    );
    assert!(mistake(None, None, thousandth).validate().is_err());
}

/// A yearly report can repeat some numbers of each quarter in a note, on another basis.
#[test]
fn quarters_in_a_note_do_not_replace_the_quarterly_report() {
    let mut company = plain_year(2020);
    let note = Company::default().file(
        "year",
        date(2021, 2, 1),
        &[(months(2020, 1, 3), &[(REVENUE, 90), (NET_INCOME, 25)])],
    );
    company
        .facts
        .extend(note.facts.into_iter().map(|fact| Fact {
            statement: None,
            ..fact
        }));
    let result = company.known_at(&measures(), &[], None);
    let first = Span::Quarter(1);
    assert_eq!(value(&result, 2020, first, "revenue"), Some(100));
    assert_eq!(value(&result, 2020, first, "costs"), Some(60));
}

/// The form of the second report has fixed lines. The year of the report has a zero in each line that the
/// company does not use, and the year before has only the lines with an amount.
#[test]
fn a_column_without_the_empty_lines_of_a_form_is_still_a_column() {
    let unused = ["Unused1", "Unused2", "Unused3", "Unused4", "Unused5"].map(|tag| (tag, 0));
    let with_form = |before: &[(&str, i64)]| {
        let mut year: Vec<(&str, i64)> = numbers(1100, 650, 330).to_vec();
        year.extend(unused);
        Company::default()
            .file(
                "first",
                date(2020, 2, 1),
                &[(months(2019, 1, 12), &numbers(1000, 600, 300))],
            )
            .file(
                "second",
                date(2021, 2, 1),
                &[(months(2020, 1, 12), &year), (months(2019, 1, 12), before)],
            )
            .known_at(&measures(), &[], None)
    };
    let restated = with_form(&numbers(990, 610, 280));
    assert_eq!(value(&restated, 2019, Span::Year, "revenue"), Some(990));
    assert_eq!(value(&restated, 2019, Span::Year, "net_income"), Some(280));

    // One amount of the year before is no column, so the first report stays.
    let repeated = with_form(&[(REVENUE, 990)]);
    assert_eq!(value(&repeated, 2019, Span::Year, "revenue"), Some(1000));
    assert_eq!(value(&repeated, 2019, Span::Year, "net_income"), Some(300));
}

/// Only the yearly report and the first quarter of the next year have the line of research.
#[test]
fn a_line_that_only_some_periods_have_is_not_taken_as_zero() {
    let mut company = plain_year(2020).file(
        "next",
        date(2021, 5, 1),
        &[(
            months(2021, 1, 3),
            &[
                (REVENUE, 200),
                (COSTS, 120),
                (NET_INCOME, 60),
                ("Research", 7),
            ],
        )],
    );
    let research = Company::default().file(
        "year",
        date(2021, 2, 1),
        &[(months(2020, 1, 12), &[("Research", 40)])],
    );
    company.facts.extend(research.facts);
    company.lines.extend(research.lines);

    let mut rules = measures();
    let (fourth, twelve) = (Span::Quarter(4), Span::LastTwelveMonths(1));
    let result = company.known_at(&rules, &[], None);
    for (year, span) in [(2020, fourth), (2021, twelve)] {
        for id in ["research", "other"] {
            assert_eq!(missing(&result, year, span, id), Some(Missing::Incomplete));
        }
    }
    assert_eq!(value(&result, 2020, Span::Year, "other"), Some(60));

    // What the shown lines leave of a total cannot be compared when a part of the time lacks a line.
    let other = rules.position("other").expect("a measure");
    if let Some(formula) = &mut rules.measures[other].formula {
        formula.rest = true;
    }
    let result = company.known_at(&rules, &[], None);
    for (year, span) in [(2020, fourth), (2021, twelve)] {
        assert_eq!(
            missing(&result, year, span, "other"),
            Some(Missing::Incomplete)
        );
    }

    // For some lines the company had none of it when the statement does not show them.
    let line = rules.position("research").expect("a measure");
    rules.measures[line].none_when_absent = true;
    let result = company.known_at(&rules, &[], None);
    assert_eq!(value(&result, 2020, fourth, "research"), Some(40));
    assert_eq!(value(&result, 2021, twelve, "research"), Some(47));
    let without = |periods: &[Period]| Note::WithoutLine {
        periods: periods.to_vec(),
    };
    let quarter = figure(&result, 2020, fourth, "research");
    assert_eq!(quarter.notes(), [without(&[months(2020, 1, 9)])]);
    let year = figure(&result, 2021, twelve, "research");
    let empty = [months(2020, 4, 6), months(2020, 7, 9)];
    assert!(year.notes().contains(&without(&empty)));
    assert_eq!(value(&result, 2021, twelve, "other"), Some(63));
    assert_eq!(
        missing(&result, 2020, Span::Quarter(3), "research"),
        Some(Missing::NotReported)
    );
}

#[test]
fn a_quarter_follows_the_newest_basis_of_its_year() {
    // A sold business leaves the numbers between May and November of 2021. Both the old and the new pair
    // of filings give a right fourth quarter, but only the new one fits the year that is shown.
    let company = plain_year(2020)
        .file(
            "before the sale",
            date(2021, 5, 1),
            &[
                (months(2021, 1, 3), &numbers(110, 66, 35)),
                (months(2020, 1, 3), &numbers(100, 60, 30)),
            ],
        )
        .file(
            "after the sale",
            date(2021, 11, 1),
            &[
                (months(2021, 1, 9), &numbers(500, 300, 190)),
                (months(2020, 1, 9), &numbers(550, 330, 180)),
            ],
        )
        .file(
            "next year",
            date(2022, 2, 1),
            &[
                (months(2021, 1, 12), &numbers(950, 570, 330)),
                (months(2020, 1, 12), &numbers(900, 540, 300)),
            ],
        );
    let fourth = Span::Quarter(4);
    let result = company.known_at(&measures(), &[], None);
    assert_eq!(value(&result, 2020, fourth, "revenue"), Some(400));

    // The nine months of 2021 do not change again, so nothing else happened before the annual report.
    let company = company.file(
        "proof",
        date(2022, 11, 1),
        &[
            (months(2022, 1, 9), &numbers(600, 360, 200)),
            (months(2021, 1, 9), &numbers(500, 300, 190)),
        ],
    );
    let result = company.known_at(&measures(), &[], None);
    assert_eq!(value(&result, 2020, Span::Year, "revenue"), Some(900));
    assert_eq!(value(&result, 2020, fourth, "revenue"), Some(350));
}

/// The yearly numbers of 2021 never change, but the report of 2022 restates its first quarter.
#[test]
fn twelve_months_do_not_mix_a_restated_quarter_with_older_ones() {
    let year = |year, value: i64| (months(year, 1, 12), numbers(value, value / 2, value / 4));
    let first = |year, value: i64| (months(year, 1, 3), numbers(value, value / 2, value / 4));
    let mut company = plain_year(2020);
    for (name, filed, periods) in [
        (
            "first of 2021",
            date(2021, 5, 1),
            [first(2021, 180), first(2020, 100)],
        ),
        (
            "2021",
            date(2022, 2, 1),
            [year(2021, 1200), year(2020, 1000)],
        ),
        (
            "first of 2022",
            date(2022, 5, 1),
            [first(2022, 200), first(2021, 160)],
        ),
        (
            "2022",
            date(2023, 2, 1),
            [year(2022, 1300), year(2021, 1200)],
        ),
    ] {
        let periods: Vec<_> = periods
            .iter()
            .map(|(period, all)| (*period, all.as_slice()))
            .collect();
        company = company.file(name, filed, &periods);
    }
    let twelve = Span::LastTwelveMonths(1);
    let before = company.known_at(&measures(), &[], Some(date(2022, 4, 30)));
    assert_eq!(value(&before, 2021, twelve, "revenue"), Some(1080));
    let result = company.known_at(&measures(), &[], None);
    assert_eq!(value(&result, 2021, Span::Quarter(1), "revenue"), Some(160));
    assert_eq!(
        missing(&result, 2021, twelve, "revenue"),
        Some(Missing::BasisChanged)
    );
}

/// No period is in both the report of the year and the one of the next quarter.
#[test]
fn twelve_months_without_a_proof_say_so() {
    let company = plain_year(2020).file(
        "next",
        date(2021, 5, 1),
        &[(months(2021, 1, 3), &numbers(200, 120, 60))],
    );
    let result = company.known_at(&measures(), &[], None);
    assert_eq!(
        value(&result, 2021, Span::LastTwelveMonths(1), "revenue"),
        Some(1100)
    );
    let revenue = figure(&result, 2021, Span::LastTwelveMonths(1), "revenue");
    let note = Note::Unproven {
        filings: ["next".to_owned(), "q2".to_owned()],
    };
    assert_eq!(revenue.notes(), [note]);
}

#[test]
fn a_wrong_quarter_of_a_filing_is_not_used() {
    let company = plain_year(2020);
    let mut rules = measures();
    let second = Span::Quarter(2);
    assert_eq!(
        value(
            &company.known_at(&rules, &[], None),
            2020,
            second,
            "revenue"
        ),
        Some(200)
    );
    rules.exceptions.push(Exception {
        wrong: vec![WrongQuarter {
            accession: "q2".to_owned(),
            year: 2020,
            quarter: 2,
        }],
        ..exception("revenue")
    });
    let result = company.known_at(&rules, &[], None);
    assert_eq!(value(&result, 2020, second, "revenue"), None);
    assert_eq!(value(&result, 2020, second, "costs"), Some(120));
}

#[test]
fn a_name_with_a_first_day_counts_from_the_period_that_ends_on_it() {
    let company = plain_year(2024);
    let mut rules = measures();
    let since = |day| {
        Alternative(vec![Term {
            since: Some(day),
            ..term(REVENUE)
        }])
    };
    let first = Span::Quarter(1);
    let second = Span::Quarter(2);
    *usual_of(&mut rules.measures[0]) = vec![since(date(2024, 6, 30))];
    let result = company.known_at(&rules, &[], None);
    assert_eq!(value(&result, 2024, first, "revenue"), None);
    assert!(value(&result, 2024, second, "revenue").is_some());
    *usual_of(&mut rules.measures[0]) = vec![since(date(2024, 3, 31))];
    let result = company.known_at(&rules, &[], None);
    assert!(value(&result, 2024, first, "revenue").is_some());
}

#[test]
fn a_name_with_a_last_filing_does_not_count_from_the_filing_of_that_day() {
    let company = plain_year(2024);
    let mut rules = measures();
    *usual_of(&mut rules.measures[0]) = vec![Alternative(vec![Term {
        filed_before: Some(date(2024, 8, 1)),
        ..term(REVENUE)
    }])];
    let result = company.known_at(&rules, &[], None);
    assert!(value(&result, 2024, Span::Quarter(1), "revenue").is_some());
    assert_eq!(value(&result, 2024, Span::Quarter(2), "revenue"), None);
}

#[test]
fn each_span_has_its_12_months() {
    for (span, whole) in [
        (Span::Quarter(3), Span::LastTwelveMonths(3)),
        (Span::LastTwelveMonths(2), Span::LastTwelveMonths(2)),
        (Span::Year, Span::Year),
    ] {
        assert_eq!(span.whole_year(), whole);
    }
}

#[test]
fn a_restated_year_says_that_the_year_before_has_another_basis() {
    let year = |year| months(year, 1, 12);
    let company = Company::default()
        .file(
            "first",
            date(2022, 2, 1),
            &[
                (year(2021), &numbers(1200, 700, 400)),
                (year(2020), &numbers(1000, 600, 300)),
            ],
        )
        .file(
            "second",
            date(2023, 2, 1),
            &[
                (year(2022), &numbers(1300, 720, 450)),
                (year(2021), &numbers(1100, 610, 400)),
            ],
        );
    let result = company.known_at(&measures(), &[], None);
    let note = |year, id| {
        figure(&result, year, Span::Year, id)
            .notes()
            .iter()
            .find_map(|note| match note {
                Note::YearBeforeDiffers { filings, by } => Some((filings.clone(), *by)),
                _ => None,
            })
    };
    let filings = ["second".to_owned(), "first".to_owned()];
    assert_eq!(
        note(2021, "revenue"),
        Some((filings.clone(), Some(Decimal::from(100))))
    );
    // Net income kept its number, so both years have the same basis.
    assert_eq!(note(2021, "net_income"), None);
    // A calculated number has the changes of all its parts: 100 of revenue and 90 of costs.
    assert_eq!(
        note(2021, "other"),
        Some((filings, Some(Decimal::from(190))))
    );
    // The newest report gives both years on the new basis.
    assert_eq!(note(2022, "revenue"), None);
    assert_eq!(note(2020, "revenue"), None);
}

#[test]
fn a_balance_keeps_its_own_filing_and_shows_the_number_that_a_later_note_gives() {
    const EQUITY: &str = "StockholdersEquity";
    let on = |year| Period {
        start: None,
        end: date(year, 3, 31),
    };
    let sheet = |year, equity| {
        let numbers = [
            ("Assets", 900),
            ("Liabilities", 900 - equity),
            (EQUITY, equity),
        ];
        (on(year), numbers)
    };
    let (old, new) = (sheet(2024, 400), sheet(2025, 500));
    let restated = [(EQUITY, 450)];
    let mut company = Company::default()
        .file("first", date(2024, 5, 1), &[(old.0, &old.1)])
        .file(
            "second",
            date(2025, 5, 1),
            &[(new.0, &new.1), (old.0, &restated)],
        );
    for line in &mut company.lines {
        line.statement = Some(Statement::Balance);
    }
    for fact in &mut company.facts {
        let is_note = fact.value == Some(Decimal::from(450));
        fact.statement = (!is_note).then_some(Statement::Balance);
    }
    // The first three measures of the other tests, because the helpers find them by name.
    let balance = |id: &str, tag: &str| Measure {
        statement: Statement::Balance,
        ..measure(id, Kind::Balance, &[tag])
    };
    let mut equity = balance("research", EQUITY);
    usual_of(&mut equity).push(Alternative(vec![Term {
        origin: Origin::Note,
        ..term(EQUITY)
    }]));
    let mut rules = Measures {
        measures: vec![
            balance("revenue", "Assets"),
            balance("costs", "Liabilities"),
            equity,
        ],
        ..measures()
    };
    let others = |rules: &Measures| {
        let result = company.known_at(rules, &[], None);
        let quarter = Span::Quarter(1);
        // The column still adds up.
        assert_eq!(value(&result, 2024, quarter, "revenue"), Some(900));
        assert_eq!(value(&result, 2024, quarter, "costs"), Some(500));
        assert_eq!(value(&result, 2024, quarter, "research"), Some(400));
        figure(&result, 2024, quarter, "research")
            .versions()
            .iter()
            .filter_map(|figure| Some(figure.number()?.0))
            .collect::<Vec<_>>()
    };
    assert_eq!(others(&rules), [Decimal::from(450)]);
    rules.exceptions.push(Exception {
        wrong: vec![WrongQuarter {
            accession: "second".to_owned(),
            year: 2024,
            quarter: 1,
        }],
        ..exception("research")
    });
    assert!(others(&rules).is_empty());
}

//! Checks the periods with the income statements of real filings and the real rules.
//!
//! The expected numbers are those of the filings, in millions. `pipeline/cut_fixtures.py` makes the files.

use std::path::{Path, PathBuf};

use fg_core::calendar::Calendar;
use fg_core::fact::{Fact, Line};
use fg_core::figure::{Figure, Formula, Missing};
use fg_core::measures::Measures;
use fg_core::period::Period;
use fg_core::split::Split;
use fg_core::standard::{Column, Span, Standardized, Standardizer};
use fg_data::hash::sha256;
use fg_data::index::INDEX_VERSION;
use fg_data::rows::{read_facts, read_lines};
use fg_data::rules::{read_companies, read_measures, read_splits};
use jiff::civil::{Date, date};
use rust_decimal::Decimal;

const MILLION: Decimal = Decimal::from_parts(1_000_000, 0, 0, false, 0);

struct Real {
    id: &'static str,
    calendar: Calendar,
    measures: Measures,
    splits: Vec<Split>,
    facts: Vec<Fact>,
    lines: Vec<Line>,
}

struct Known {
    measures: Measures,
    result: Standardized,
}

impl Real {
    fn read(id: &'static str) -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let rules = root.join("../../data");
        let folder = root.join("tests/fixtures/periods").join(id);
        let list = read_companies(&rules.join("companies.toml")).expect("valid companies");
        let company = list
            .companies
            .iter()
            .find(|company| company.id == id)
            .expect("the company is in the list");
        let file = |name: &str| -> PathBuf { Path::new(&folder).join(name) };
        Self {
            id,
            calendar: Calendar {
                year_end_month: company.fiscal_year_end_month,
            },
            measures: read_measures(&rules.join("measures.toml")).expect("valid measures"),
            splits: read_splits(&rules.join("splits.toml")).expect("valid splits"),
            facts: read_facts(&file("facts.parquet")).expect("valid facts"),
            lines: read_lines(&file("lines.parquet")).expect("valid lines"),
        }
    }

    fn known_at(&self, day: Option<Date>) -> Known {
        let source = Standardizer::new(
            &self.measures,
            &self.splits,
            self.id,
            self.calendar,
            &self.facts,
            &self.lines,
        );
        Known {
            measures: self.measures.clone(),
            result: source.known_at(day),
        }
    }
}

impl Known {
    fn column(&self, year: i16, span: Span) -> &Column {
        self.result
            .columns
            .iter()
            .find(|column| (column.year, column.span) == (year, span))
            .unwrap_or_else(|| panic!("{year} {span:?} does not exist"))
    }

    fn figure(&self, id: &str, year: i16, span: Span) -> &Figure {
        let position = self.measures.position(id).expect("a known measure");
        &self.column(year, span).figures[position]
    }

    /// Returns a number in millions.
    fn millions(&self, id: &str, year: i16, span: Span) -> Decimal {
        let figure = self.figure(id, year, span);
        let (value, _) = figure
            .number()
            .unwrap_or_else(|| panic!("{id} {year} {span:?}: {figure:?}"));
        (value / MILLION).normalize()
    }

    fn missing(&self, id: &str, year: i16, span: Span) -> Option<Missing> {
        match self.figure(id, year, span) {
            Figure::Missing { reason, .. } => Some(*reason),
            _ => None,
        }
    }

    /// Checks the four quarters and the year of a measure.
    fn check_year(&self, id: &str, year: i16, quarters: [i64; 4], total: i64) {
        for (quarter, expected) in (1..).zip(quarters) {
            let found = self.millions(id, year, Span::Quarter(quarter));
            assert_eq!(found, Decimal::from(expected), "{id} {year} Q{quarter}");
        }
        let found = self.millions(id, year, Span::Year);
        assert_eq!(found, Decimal::from(total), "{id} {year}");
    }
}

/// Lists the accession numbers of the reported numbers behind a figure.
fn filings(figure: &Figure) -> Vec<&str> {
    match figure {
        Figure::Reported { source, .. } => vec![&source.filing.accession],
        Figure::Calculated { inputs, .. } => inputs.iter().flat_map(filings).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn nike_has_a_fiscal_year_that_ends_in_may() {
    let nike = Real::read("nke").known_at(None);
    nike.check_year("revenue", 2025, [11_589, 12_354, 11_269, 11_097], 46_309);
    nike.check_year("net_income", 2025, [1_051, 1_163, 794, 211], 3_219);
    let fourth = nike.column(2025, Span::Quarter(4));
    assert_eq!(
        fourth.period,
        Period {
            start: Some(date(2025, 3, 1)),
            end: date(2025, 5, 31)
        }
    );
    assert_eq!(fourth.published, Some(date(2025, 7, 17)));
    // The fourth quarter is the year minus nine months, and both numbers can be checked.
    let figure = nike.figure("revenue", 2025, Span::Quarter(4));
    assert!(matches!(
        figure,
        Figure::Calculated {
            formula: Formula::Difference,
            ..
        }
    ));
    assert_eq!(
        filings(figure),
        ["0000320187-25-000047", "0000320187-25-000016"]
    );
    assert_eq!(
        nike.missing("diluted_earnings_per_share", 2025, Span::Quarter(4)),
        Some(Missing::NotDerivable)
    );
}

#[test]
fn microsoft_restated_a_year_that_ends_in_june() {
    let microsoft = Real::read("msft");
    // A new rule for revenue changed the year 2017 in the report of 2018.
    let before = microsoft.known_at(Some(date(2017, 9, 30)));
    before.check_year("revenue", 2017, [20_453, 24_090, 22_090, 23_317], 89_950);
    let after = microsoft.known_at(None);
    after.check_year("revenue", 2017, [21_928, 25_826, 23_212, 25_605], 96_571);
    after.check_year("revenue", 2018, [24_538, 28_918, 26_819, 30_085], 110_360);
    after.check_year("net_income", 2018, [6_576, -6_302, 7_424, 8_873], 16_571);
    // Before the report of 2019, nothing proves the basis of the last quarter of 2017.
    let between = microsoft.known_at(Some(date(2018, 9, 30)));
    assert_eq!(
        between.millions("revenue", 2017, Span::Quarter(4)),
        Decimal::from(23_317)
    );
    assert_eq!(
        between.missing("revenue", 2018, Span::LastTwelveMonths(1)),
        Some(Missing::BasisChanged)
    );
    // The quarters of 2016 exist only on the old basis, so 12 months would mix two of them.
    assert_eq!(
        after.missing("revenue", 2017, Span::LastTwelveMonths(3)),
        Some(Missing::BasisChanged)
    );
    assert_eq!(
        after.millions("revenue", 2018, Span::LastTwelveMonths(1)),
        Decimal::from(99_181)
    );
}

#[test]
fn apple_has_a_year_of_53_weeks_and_another_tag_for_revenue() {
    let filed = Real::read("aapl");
    let apple = filed.known_at(None);
    apple.check_year("revenue", 2017, [78_351, 52_896, 45_408, 52_579], 229_234);
    apple.check_year("revenue", 2018, [88_293, 61_137, 53_265, 62_900], 265_595);
    apple.check_year("revenue", 2019, [84_310, 58_015, 53_809, 64_040], 260_174);
    let days = |year, span| {
        let period = apple.column(year, span).period;
        (period.end - period.start.expect("a flow")).get_days() + 1
    };
    assert_eq!(days(2017, Span::Year), 53 * 7);
    assert_eq!(days(2017, Span::Quarter(1)), 14 * 7);
    assert_eq!(days(2018, Span::Year), 52 * 7);
    assert_eq!(days(2018, Span::Quarter(4)), 13 * 7);
    let tag = |known: &Known, year| match known.figure("revenue", year, Span::Year) {
        Figure::Reported { source, .. } => source.tag.clone(),
        other => panic!("{other:?}"),
    };
    let first = filed.known_at(Some(date(2017, 12, 31)));
    assert_eq!(tag(&first, 2017), "SalesRevenueNet");
    assert_eq!(
        tag(&apple, 2019),
        "RevenueFromContractWithCustomerExcludingAssessedTax"
    );
}

#[test]
fn disney_changed_its_identifier_within_a_year() {
    let disney = Real::read("dis").known_at(None);
    let figure = disney.figure("net_income_to_parent", 2019, Span::Quarter(4));
    assert_eq!(
        figure.number().map(|(value, _)| value / MILLION),
        Some(Decimal::from(1_054))
    );
    let cik = |span| match disney.figure("net_income_to_parent", 2019, span) {
        Figure::Reported { source, .. } => source.filing.cik,
        other => panic!("{other:?}"),
    };
    assert_eq!(cik(Span::Quarter(1)), Some(1_001_039));
    assert_eq!(cik(Span::Quarter(2)), Some(1_744_489));
    // These 12 months use filings of both identifiers.
    assert_eq!(
        disney.millions("net_income_to_parent", 2019, Span::LastTwelveMonths(2)),
        Decimal::from(13_478)
    );
}

#[test]
fn pfizer_waits_for_a_fourth_quarter_without_upjohn() {
    let pfizer = Real::read("pfe");
    let revenue_of_2019 = |day| pfizer.known_at(day).millions("revenue", 2019, Span::Year);
    // The same year in the reports of 2019, 2020 (without Upjohn) and 2021 (without Meridian).
    assert_eq!(
        revenue_of_2019(Some(date(2020, 3, 1))),
        Decimal::from(51_750)
    );
    assert_eq!(
        revenue_of_2019(Some(date(2021, 3, 1))),
        Decimal::from(41_172)
    );
    assert_eq!(revenue_of_2019(None), Decimal::from(40_905));
    // The nine months of 2020 have Upjohn and the year does not, so a difference would be wrong.
    let early = pfizer.known_at(Some(date(2021, 3, 1)));
    let fourth = Span::Quarter(4);
    assert_eq!(
        early.missing("revenue", 2020, fourth),
        Some(Missing::BasisChanged)
    );
    assert_eq!(
        early.millions("net_income_to_parent", 2020, fourth),
        Decimal::from(594)
    );
    // The reports of 2021 show the first quarters again, without Upjohn. They also use a new rule for
    // pensions that the annual report before them did not have. For revenue that makes no difference, but
    // the filings alone do not prove it. For the income, the difference would be wrong.
    let later = pfizer.known_at(Some(date(2021, 12, 1)));
    for (quarter, expected) in [(1, 10_083), (2, 9_864), (3, 10_277)] {
        assert_eq!(
            later.millions("revenue", 2020, Span::Quarter(quarter)),
            Decimal::from(expected)
        );
    }
    assert_eq!(
        later.millions("revenue", 2020, Span::Year),
        Decimal::from(41_908)
    );
    for id in ["revenue", "income_from_continuing_operations"] {
        assert_eq!(later.missing(id, 2020, fourth), Some(Missing::BasisChanged));
    }
}

#[test]
fn johnson_and_johnson_does_not_mix_numbers_with_and_without_kenvue() {
    let johnson = Real::read("jnj");
    let before = johnson.known_at(Some(date(2023, 3, 1)));
    before.check_year("revenue", 2022, [23_426, 24_020, 23_791, 23_706], 94_943);
    let after = johnson.known_at(None);
    assert_eq!(
        after.millions("revenue", 2022, Span::Year),
        Decimal::from(79_990)
    );
    after.check_year("revenue", 2023, [20_894, 21_519, 21_351, 21_395], 85_159);
    after.check_year(
        "income_from_continuing_operations",
        2023,
        [-491, 5_376, 4_309, 4_132],
        13_326,
    );
    after.check_year(
        "income_from_discontinued_operations",
        2023,
        [423, -232, 21_719, -83],
        21_827,
    );
    // Two quarters of 2022 are known only with Kenvue, so their sum with the others means nothing.
    let mixed = Span::LastTwelveMonths(3);
    assert_eq!(
        after.missing("revenue", 2022, mixed),
        Some(Missing::BasisChanged)
    );
    assert_eq!(
        after.missing("income_from_continuing_operations", 2022, mixed),
        Some(Missing::Incomplete)
    );
    // Net income is the same with and without the separate line.
    assert_eq!(
        after.millions("net_income", 2022, mixed),
        Decimal::from(19_157)
    );
}

#[test]
fn ups_restated_one_quarter_that_twelve_months_need() {
    let ups = Real::read("ups");
    let id = "operating_income";
    let twelve_months = Span::LastTwelveMonths(1);
    let before = ups.known_at(Some(date(2018, 3, 1)));
    assert!(before.missing(id, 2017, twelve_months).is_none());
    // The report of May 2018 moves a part of the pension costs. It shows the first quarter of 2017 again,
    // but not the quarters of 2016.
    let after = ups.known_at(Some(date(2018, 6, 1)));
    assert_ne!(
        before.millions(id, 2017, Span::Quarter(1)),
        after.millions(id, 2017, Span::Quarter(1))
    );
    assert_eq!(
        after.missing(id, 2017, twelve_months),
        Some(Missing::BasisChanged)
    );
}

/// An index of another version of the app can have other numbers for the same files, so a change of the
/// numbers needs a new [`INDEX_VERSION`]. A change of the rules does not.
#[test]
fn other_numbers_need_another_version_of_the_index() {
    const NUMBERS: (u32, &str) = (
        11,
        "5a185ad3a4dfc0eaa70fb3d2db4df7769cd68b8bcfa7614c9d739bb2d84f8278",
    );
    let numbers: Vec<String> = ["aapl", "dis", "jnj", "msft", "nke"]
        .map(|id| {
            let result = Real::read(id).known_at(None).result;
            sha256(&serde_json::to_vec(&result.columns).expect("JSON"))
        })
        .to_vec();
    assert_eq!(
        NUMBERS,
        (INDEX_VERSION, sha256(numbers.concat().as_bytes()).as_str()),
        "The numbers changed. Write the new hash here, and raise INDEX_VERSION if the code changed."
    );
}

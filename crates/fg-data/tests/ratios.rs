//! Compares every ratio of two years of three companies with a calculation by hand.
//!
//! The inputs of the calculation are the numbers printed in the annual reports, not the ones of the data files.
//! Amounts are in millions. Boeing has negative equity and losses, Netflix has no inventory and a split of its
//! shares after the first report, and Walmart has minority owners and leases. `pipeline/cut_fixtures.py` makes
//! the files of Walmart, and the other two are the ones of the interface.

use std::path::{Path, PathBuf};

use fg_core::calendar::Calendar;
use fg_core::figure::{Cause, Figure};
use fg_core::market::Market;
use fg_core::ratios::{RATIOS, Statements};
use fg_core::standard::{Column, Span, Standardizer};
use fg_data::hash::sha256;
use fg_data::index::INDEX_VERSION;
use fg_data::rows::{read_facts, read_lines, read_prices};
use fg_data::rules::Rules;
use rust_decimal::Decimal;

const DECIMALS: u32 = 6;

struct Company {
    measures: Vec<String>,
    columns: Vec<Column>,
    market: Market,
}

impl Company {
    /// Reads the files `<start>facts.parquet`, `<start>lines.parquet` and `<start>prices.parquet`.
    fn read(id: &str, start: &Path) -> Self {
        let rules = Rules::built_in().expect("valid rules");
        let mut companies = rules.companies.companies.iter();
        let company = companies
            .find(|company| company.id == id)
            .expect("the company is in the list");
        let file = |name: &str| PathBuf::from(format!("{}{name}.parquet", start.display()));
        let facts = read_facts(&file("facts")).expect("valid facts");
        let lines = read_lines(&file("lines")).expect("valid lines");
        let prices = read_prices(&file("prices")).expect("valid prices");
        let calendar = Calendar {
            year_end_month: company.fiscal_year_end_month,
        };
        let source =
            Standardizer::new(&rules.measures, &rules.splits, id, calendar, &facts, &lines);
        Self {
            measures: rules
                .measures
                .measures
                .iter()
                .map(|one| one.id.clone())
                .collect(),
            columns: source.known_at(None).columns,
            market: Market::new(&rules.splits, id, &company.shares, &facts, &prices),
        }
    }

    /// Reads a company of the interface tests.
    fn of_interface(id: &str) -> Self {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/client/fixtures/companies")
            .join(id);
        Self::read(id, &folder.join(format!("{id}-1-")))
    }

    fn walmart() -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        Self::read("wmt", &root.join("tests/fixtures/ratios/wmt/"))
    }

    fn statements(&self) -> Statements<'_> {
        Statements {
            measures: &self.measures,
            columns: &self.columns,
            market: &self.market,
        }
    }

    /// Compares all ratios of a fiscal year with the expected ones.
    fn check(&self, year: i16, expected: &[(&str, &str)]) {
        let figures = self.statements().ratios(RATIOS, year, Span::Year);
        let found: Vec<(&str, String)> = RATIOS
            .iter()
            .zip(figures.expect("the year exists"))
            .map(|(ratio, figure)| (ratio.id, text(&figure)))
            .collect();
        let expected: Vec<(&str, String)> = expected
            .iter()
            .map(|(id, value)| (*id, (*value).to_owned()))
            .collect();
        assert_eq!(found, expected, "{year}");
    }
}

/// Writes a number like the tables below, amounts in millions, or the sign that the interface shows.
fn text(figure: &Figure) -> String {
    match (figure.number(), figure.cause()) {
        (Some((value, unit)), _) => {
            let value = if unit == "USD" {
                value / Decimal::from(1_000_000)
            } else {
                value
            };
            format!("{:.*}", DECIMALS as usize, value.round_dp(DECIMALS))
        }
        (None, Some(Cause::Meaningless { .. })) => "n/m".to_owned(),
        (None, Some(Cause::NotApplicable { .. })) => "n/a".to_owned(),
        (None, _) => "-".to_owned(),
    }
}

#[test]
fn boeing_with_losses_and_negative_equity() {
    let boeing = Company::of_interface("ba");
    boeing.check(
        2020,
        &[
            ("current_ratio", "1.393698"),
            ("quick_ratio", "0.407195"),
            ("cash_ratio", "0.293194"),
            ("days_of_inventory", "453.858230"),
            ("days_of_receivables", "70.040184"),
            ("days_of_payables", "81.638128"),
            ("cash_conversion_cycle", "442.260286"),
            ("asset_turnover", "0.407039"),
            ("gross_margin", "-0.097751"),
            ("operating_margin", "-0.219523"),
            ("net_margin", "-0.205320"),
            ("return_on_assets", "-0.083573"),
            ("return_on_equity", "n/m"),
            ("return_on_invested_capital", "n/m"),
            ("debt_to_equity", "n/m"),
            ("debt_to_assets", "0.417935"),
            ("net_debt_to_ebitda", "n/m"),
            ("interest_coverage", "-5.714286"),
            ("operating_leverage", "n/m"),
            ("financial_leverage", "n/m"),
            ("total_leverage", "n/m"),
            ("market_value", "114174.105062"),
            ("enterprise_value", "152408.105062"),
            ("price_to_earnings", "n/m"),
            ("price_to_sales", "1.963171"),
            ("price_to_book", "n/m"),
            ("enterprise_value_to_ebitda", "n/m"),
            ("free_cash_flow_yield", "-0.172657"),
            ("dividend_yield", "0.010142"),
        ],
    );
    boeing.check(
        2021,
        &[
            ("current_ratio", "1.325324"),
            ("quick_ratio", "0.335460"),
            ("cash_ratio", "0.198117"),
            ("days_of_inventory", "494.325617"),
            ("days_of_receivables", "62.148918"),
            ("days_of_payables", "68.323955"),
            ("cash_conversion_cycle", "488.150580"),
            ("asset_turnover", "0.428542"),
            ("gross_margin", "0.048438"),
            ("operating_margin", "-0.046592"),
            ("net_margin", "-0.068876"),
            ("return_on_assets", "-0.029516"),
            ("return_on_equity", "n/m"),
            ("return_on_invested_capital", "n/m"),
            ("debt_to_equity", "n/m"),
            ("debt_to_assets", "0.419352"),
            ("net_debt_to_ebitda", "n/m"),
            ("interest_coverage", "-0.876585"),
            ("operating_leverage", "n/m"),
            ("financial_leverage", "n/m"),
            ("total_leverage", "n/m"),
            ("market_value", "120984.111233"),
            ("enterprise_value", "162995.111233"),
            ("price_to_earnings", "n/m"),
            ("price_to_sales", "1.942397"),
            ("price_to_book", "n/m"),
            ("enterprise_value_to_ebitda", "n/m"),
            ("free_cash_flow_yield", "-0.036335"),
            ("dividend_yield", "-"),
        ],
    );
}

#[test]
fn netflix_without_inventory_before_and_after_a_split() {
    let netflix = Company::of_interface("nflx");
    netflix.check(
        2024,
        &[
            ("current_ratio", "1.218028"),
            ("quick_ratio", "-"),
            ("cash_ratio", "0.891063"),
            ("days_of_inventory", "n/a"),
            ("days_of_receivables", "-"),
            ("days_of_payables", "14.328981"),
            ("cash_conversion_cycle", "n/a"),
            ("asset_turnover", "0.762018"),
            ("gross_margin", "0.460566"),
            ("operating_margin", "0.267112"),
            ("net_margin", "0.223370"),
            ("return_on_assets", "0.170212"),
            ("return_on_equity", "0.384349"),
            ("return_on_invested_capital", "0.318029"),
            ("debt_to_equity", "0.629772"),
            ("debt_to_assets", "0.290559"),
            ("net_debt_to_ebitda", "0.544711"),
            ("interest_coverage", "14.865590"),
            ("operating_leverage", "3.497074"),
            ("financial_leverage", "1.116195"),
            ("total_leverage", "3.903416"),
            ("market_value", "415732.847919"),
            ("enterprise_value", "421731.912919"),
            ("price_to_earnings", "47.721586"),
            ("price_to_sales", "10.659553"),
            ("price_to_book", "16.801654"),
            ("enterprise_value_to_ebitda", "38.292951"),
            ("free_cash_flow_yield", "0.016650"),
            ("dividend_yield", "n/a"),
        ],
    );
    netflix.check(
        2025,
        &[
            ("current_ratio", "1.185709"),
            ("quick_ratio", "-"),
            ("cash_ratio", "0.825282"),
            ("days_of_inventory", "n/a"),
            ("days_of_receivables", "-"),
            ("days_of_payables", "14.117742"),
            ("cash_conversion_cycle", "n/a"),
            ("asset_turnover", "0.827321"),
            ("gross_margin", "0.484866"),
            ("operating_margin", "0.294947"),
            ("net_margin", "0.243038"),
            ("return_on_assets", "0.201071"),
            ("return_on_equity", "0.427625"),
            ("return_on_invested_capital", "0.371309"),
            ("debt_to_equity", "0.543399"),
            ("debt_to_assets", "0.260137"),
            ("net_debt_to_ebitda", "0.390421"),
            ("interest_coverage", "17.384273"),
            ("operating_leverage", "1.661956"),
            ("financial_leverage", "0.988931"),
            ("total_leverage", "1.643560"),
            ("market_value", "363612.604358"),
            ("enterprise_value", "369013.081358"),
            ("price_to_earnings", "33.112280"),
            ("price_to_sales", "8.047547"),
            ("price_to_book", "13.661692"),
            ("enterprise_value_to_ebitda", "26.677346"),
            ("free_cash_flow_yield", "0.026020"),
            ("dividend_yield", "n/a"),
        ],
    );
}

#[test]
fn walmart_with_minority_owners() {
    let walmart = Company::walmart();
    walmart.check(
        2024,
        &[
            ("current_ratio", "0.831867"),
            ("quick_ratio", "0.201948"),
            ("cash_ratio", "0.106768"),
            ("days_of_inventory", "41.504115"),
            ("days_of_receivables", "4.710577"),
            ("days_of_payables", "41.163795"),
            ("cash_conversion_cycle", "5.050896"),
            ("asset_turnover", "2.615538"),
            ("gross_margin", "0.243754"),
            ("operating_margin", "0.041677"),
            ("net_margin", "0.025103"),
            ("return_on_assets", "0.065658"),
            ("return_on_equity", "0.193218"),
            ("return_on_invested_capital", "0.147571"),
            ("debt_to_equity", "0.518999"),
            ("debt_to_assets", "0.185781"),
            ("net_debt_to_ebitda", "1.017590"),
            ("interest_coverage", "9.143123"),
            ("operating_leverage", "4.669694"),
            ("financial_leverage", "1.165615"),
            ("total_leverage", "5.443064"),
            ("market_value", "493555.481282"),
            ("enterprise_value", "537289.481282"),
            ("price_to_earnings", "31.819707"),
            ("price_to_sales", "0.761513"),
            ("price_to_book", "5.885399"),
            ("enterprise_value_to_ebitda", "14.767191"),
            ("free_cash_flow_yield", "0.030635"),
            ("dividend_yield", "0.012440"),
        ],
    );
    walmart.check(
        2025,
        &[
            ("current_ratio", "0.822683"),
            ("quick_ratio", "0.196844"),
            ("cash_ratio", "0.093566"),
            ("days_of_inventory", "39.809910"),
            ("days_of_receivables", "5.044301"),
            ("days_of_payables", "41.294285"),
            ("cash_conversion_cycle", "3.559926"),
            ("asset_turnover", "2.653764"),
            ("gross_margin", "0.248511"),
            ("operating_margin", "0.043096"),
            ("net_margin", "0.029600"),
            ("return_on_assets", "0.078551"),
            ("return_on_equity", "0.222286"),
            ("return_on_invested_capital", "0.169799"),
            ("debt_to_equity", "0.470022"),
            ("debt_to_assets", "0.175560"),
            ("net_debt_to_ebitda", "0.874863"),
            ("interest_coverage", "10.644062"),
            ("operating_leverage", "3.622990"),
            ("financial_leverage", "1.377603"),
            ("total_leverage", "4.991040"),
            ("market_value", "686162.143912"),
            ("enterprise_value", "729594.143912"),
            ("price_to_earnings", "35.303671"),
            ("price_to_sales", "1.007602"),
            ("price_to_book", "7.539166"),
            ("enterprise_value_to_ebitda", "17.367154"),
            ("free_cash_flow_yield", "0.018450"),
            ("dividend_yield", "0.009747"),
        ],
    );
}

/// The same rule as in `periods.rs`: other ratios for the same files need a new [`INDEX_VERSION`].
#[test]
fn other_ratios_need_another_version_of_the_index() {
    const NUMBERS: (u32, &str) = (
        11,
        "60c86b8935e53b8bd8d0717893075ee6e4e5edbb4ab5644bd9e3e7e042d00e35",
    );
    let companies = [
        Company::of_interface("ba"),
        Company::of_interface("nflx"),
        Company::walmart(),
    ];
    let ratios: Vec<String> = companies
        .iter()
        .flat_map(|company| {
            let columns = company.columns.iter();
            columns.map(|column| {
                company
                    .statements()
                    .ratios(RATIOS, column.year, column.span)
            })
        })
        .map(|figures| sha256(&serde_json::to_vec(&figures).expect("JSON")))
        .collect();
    assert_eq!(
        NUMBERS,
        (INDEX_VERSION, sha256(ratios.concat().as_bytes()).as_str()),
        "The ratios changed. Write the new hash here, and raise INDEX_VERSION if the code changed."
    );
}

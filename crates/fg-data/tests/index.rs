//! Checks the local index with the company of the interface tests.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fg_core::calendar::Calendar;
use fg_core::fact::Statement;
use fg_core::figure::{Figure, Missing, Shown};
use fg_core::forecast::{Forecast, LEAST_QUARTERS, NoForecast, Quarter, STEPS};
use fg_core::market::{Price, PriceOrigin, Quote};
use fg_core::ratios::{RATIOS, Statements};
use fg_core::reported::reported_statements;
use fg_core::standard::{Periods, Span, Standardized, Standardizer};
use fg_data::company::CompanyError;
use fg_data::hash::sha256;
use fg_data::index::{INDEX_VERSION, Index, IndexError, NumberKey, Outlook};
use fg_data::library::Library;
use fg_data::rules::Rules;
use jiff::civil::{Date, date};
use rust_decimal::Decimal;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool};

const COMPANY: &str = "aapl";
/// One of this many figures is also read with its inputs.
const SAMPLE: usize = 7;
const TABLES: [&str; 6] = [
    "companies",
    "columns",
    "cells",
    "figures",
    "reported",
    "forecasts",
];
const KINDS: [Periods; 3] = [Periods::Quarters, Periods::Years, Periods::LastTwelveMonths];

/// A device with one company. Its folder disappears with the test.
struct Device {
    folder: PathBuf,
    library: Library,
    rules: Arc<Rules>,
}

impl Device {
    fn new(name: &str) -> Self {
        Self::with(name, COMPANY)
    }

    fn with(name: &str, company: &str) -> Self {
        Self::from("companies", name, company)
    }

    /// Copies a company from a folder of the fixtures.
    fn from(fixtures: &str, name: &str, company: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("fg-index-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let companies = folder.join("companies");
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/client/fixtures")
            .join(fixtures)
            .join(company);
        fs::create_dir_all(companies.join(company)).expect("a folder");
        for entry in fs::read_dir(source).expect("the fixture") {
            let entry = entry.expect("a file");
            let copy = companies.join(company).join(entry.file_name());
            fs::copy(entry.path(), copy).expect("a copy");
        }
        Self {
            folder,
            library: Library::new(companies),
            rules: Arc::new(Rules::built_in().expect("valid rules")),
        }
    }

    fn path(&self) -> PathBuf {
        self.folder.join("index.sqlite")
    }

    async fn index(&self) -> Index {
        Index::open(self.path(), self.library.clone())
            .await
            .expect("an index")
    }

    async fn database(&self) -> SqlitePool {
        SqlitePool::connect_with(SqliteConnectOptions::new().filename(self.path()))
            .await
            .expect("the database")
    }

    /// Calculates the numbers from the files, as a day knew them.
    fn expected(&self, day: Option<Date>) -> Standardized {
        self.expected_of(COMPANY, day)
    }

    fn expected_of(&self, id: &str, day: Option<Date>) -> Standardized {
        let read = |company: &fg_data::company::Company| {
            (
                company.facts().expect("facts"),
                company.lines().expect("lines"),
            )
        };
        let (facts, lines) = self.library.read(id, read).expect("the company");
        let mut companies = self.rules.companies.companies.iter();
        let company = companies.find(|one| one.id == id).expect("a known company");
        let calendar = Calendar {
            year_end_month: company.fiscal_year_end_month,
        };
        Standardizer::new(
            &self.rules.measures,
            &self.rules.splits,
            id,
            calendar,
            &facts,
            &lines,
        )
        .known_at(day)
    }

    fn facts(&self) -> PathBuf {
        self.library
            .path()
            .join(COMPANY)
            .join(format!("{COMPANY}-1-facts.parquet"))
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // A folder that stays does not change the result of a test.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

async fn expect_revenue(index: &Index, rules: &Arc<Rules>) {
    let shown = index
        .statement(rules, COMPANY, Statement::Income, Periods::Years, None)
        .await
        .expect("a statement");
    let revenue = shown.rows.first().expect("a first line");
    assert_eq!(revenue.measure, "revenue");
    let is_number =
        |cell: &Shown| matches!(cell, Shown::Reported { .. } | Shown::Calculated { .. });
    assert!(revenue.cells.iter().any(is_number));
}

/// Compares everything that the index says about a day with the numbers from the files.
async fn compare(device: &Device, index: &Index, day: Option<Date>) {
    let expected = device.expected(day);
    let measures = &device.rules.measures.measures;
    let mut seen = 0;
    for (statement, kind) in Statement::ALL
        .into_iter()
        .flat_map(|statement| KINDS.map(|kind| (statement, kind)))
    {
        let shown = index
            .statement(&device.rules, COMPANY, statement, kind, day)
            .await
            .expect("a statement");
        let columns: Vec<_> = expected
            .columns
            .iter()
            .filter(|column| kind.has(column.span))
            .collect();
        assert_eq!(shown.columns.len(), columns.len());
        for (position, column) in columns.into_iter().enumerate() {
            let heading = &shown.columns[position];
            assert_eq!(
                (
                    heading.year,
                    heading.span,
                    heading.period,
                    heading.published
                ),
                (column.year, column.span, column.period, column.published)
            );
            let mut rows = shown.rows.iter();
            for (measure, figure) in measures.iter().zip(&column.figures) {
                if measure.statement != statement && measure.also_in != Some(statement) {
                    continue;
                }
                let row = rows.next().expect("a row for each measure");
                assert_eq!(row.measure, measure.id);
                assert_eq!(row.cells[position], Shown::from(figure));
                seen += 1;
            }
            assert!(rows.next().is_none());
        }
    }
    let again = measures.iter().filter(|measure| measure.also_in.is_some());
    assert_eq!(
        seen,
        (measures.len() + again.count()) * expected.columns.len()
    );

    // Without the index, each figure is a new calculation.
    let step = if day.is_none() { SAMPLE } else { seen / 2 + 1 };
    let all = expected.columns.iter().flat_map(|column| {
        let figures = measures.iter().zip(&column.figures);
        figures.map(move |(measure, figure)| (column, measure, figure))
    });
    for (column, measure, figure) in all.step_by(step) {
        let (year, span) = (column.year, column.span);
        let full = index
            .figure(&device.rules, COMPANY, year, span, &measure.id, day)
            .await
            .expect("a figure");
        assert_eq!(full.as_ref(), Some(figure));
    }
}

#[tokio::test]
async fn the_index_has_the_numbers_of_the_files() {
    let device = Device::new("numbers");
    let index = device.index().await;
    compare(&device, &index, None).await;
    let first = device.expected(None).columns[0].year;
    for (year, measure) in [(1900, "revenue"), (first, "luck")] {
        let none = index
            .figure(&device.rules, COMPANY, year, Span::Year, measure, None)
            .await;
        assert!(none.expect("an answer").is_none());
    }
}

#[tokio::test]
async fn the_index_has_each_statement_in_the_words_of_the_company() {
    let device = Device::new("reported");
    let index = device.index().await;
    let rules = &device.rules;
    let (facts, lines) = device
        .library
        .read(COMPANY, |company| (company.facts(), company.lines()))
        .expect("the company");
    let expected = reported_statements(
        &rules.splits,
        COMPANY,
        &facts.expect("facts"),
        &lines.expect("lines"),
    );
    assert_eq!(expected.len(), 9);
    // The second round reads the rows that the first question stored.
    for _ in 0..2 {
        for name in Statement::ALL {
            let mut all = expected
                .iter()
                .filter_map(|(other, shown)| (*other == name).then_some(shown))
                .peekable();
            let newest = index.reported(rules, COMPANY, name, None).await;
            assert_eq!(newest.expect("an answer").as_ref(), all.peek().copied());
            for shown in all {
                let filing = Some(shown.filing.accession.as_str());
                let answer = index.reported(rules, COMPANY, name, filing).await;
                assert_eq!(answer.expect("an answer").as_ref(), Some(shown));
            }
        }
        let none = index.reported(rules, COMPANY, Statement::Income, Some("none"));
        assert_eq!(none.await.expect("an answer"), None);
    }
}

#[tokio::test]
async fn the_index_has_the_market_value() {
    let device = Device::with("market", "nflx");
    let index = device.index().await;
    let market = index.market(&device.rules, "nflx").await.expect("a market");
    let worth = market.worth(None);
    assert_eq!(worth.tickers, ["NFLX"]);
    assert_eq!(worth.sec_day, Some(date(2026, 11, 27)));
    // 60.93 dollars for each of the 4,106,325,903 shares on the cover of the newest filing.
    let Some(Figure::Calculated { value, .. }) = worth.value else {
        panic!("no market value: {worth:?}");
    };
    assert_eq!(value, Decimal::new(25_019_843_726_979, 2));

    // Apple has no price in the test data.
    let device = Device::new("no-market");
    let index = device.index().await;
    let market = index
        .market(&device.rules, COMPANY)
        .await
        .expect("a market");
    let worth = market.worth(None);
    assert_eq!(worth.tickers, ["AAPL"]);
    assert_eq!((worth.sec_day, worth.value), (None, None));
    assert!(worth.prices.is_empty());
}

#[tokio::test]
async fn a_day_in_the_past_shows_what_was_known_then() {
    let device = Device::new("past");
    let index = device.index().await;
    let reports: Vec<Date> = device
        .expected(None)
        .columns
        .iter()
        .filter_map(|column| column.published)
        .collect();
    let (first, last) = (reports.iter().min(), reports.iter().max());
    let (first, last) = (*first.expect("a report"), *last.expect("a report"));
    assert!(first < last);
    compare(&device, &index, Some(first)).await;
    compare(&device, &index, Some(last)).await;
    let ask = async |day| {
        index
            .statement(
                &device.rules,
                COMPANY,
                Statement::Income,
                Periods::Quarters,
                day,
            )
            .await
            .expect("a statement")
    };
    let now = ask(None).await;
    assert_eq!(ask(Some(last)).await, now, "nothing is newer");
    assert!(ask(Some(first)).await.columns.len() < now.columns.len());
    let before = ask(Some(date(1990, 1, 1))).await;
    assert!(before.columns.is_empty(), "no report was there");
}

#[tokio::test]
async fn the_summary_has_the_newest_quarter_and_the_change_of_the_revenue() {
    let device = Device::new("summary");
    let index = device.index().await;
    let summary = index.summary(&device.rules, COMPANY).await;
    let summary = summary.expect("an answer").expect("a summary");
    let expected = device.expected(None);
    let last = expected
        .columns
        .iter()
        .rfind(|column| Periods::Quarters.has(column.span))
        .expect("a quarter");
    assert_eq!(
        (summary.last.year, summary.last.span),
        (last.year, last.span)
    );
    let Span::Quarter(quarter) = last.span else {
        panic!("a quarter")
    };
    let twelve = Span::LastTwelveMonths(quarter);
    let revenue = async |year| {
        index
            .figure(&device.rules, COMPANY, year, twelve, "revenue", None)
            .await
            .expect("an answer")
            .expect("a number")
    };
    let (newer, older) = (revenue(last.year).await, revenue(last.year - 1).await);
    let part = |figure: &Figure| figure.number().expect("a number").0;
    let change = summary.change.as_ref().expect("a year before");
    let expected = part(&newer) / part(&older) - Decimal::ONE;
    assert_eq!(part(change), expected.round_dp(8));
    assert_eq!(summary.revenue, newer);
}

#[tokio::test]
async fn the_files_are_read_again_only_for_other_rules_or_data() {
    let device = Device::new("again");
    let index = device.index().await;
    expect_revenue(&index, &device.rules).await;
    index.close().await;

    // Without this file, only the rows of before can answer.
    fs::remove_file(device.facts()).expect("the file goes");
    let index = device.index().await;
    expect_revenue(&index, &device.rules).await;

    let mut rules = (*device.rules).clone();
    rules.hash = "other rules".to_owned();
    let error = index
        .statement(
            &Arc::new(rules),
            COMPANY,
            Statement::Income,
            Periods::Quarters,
            None,
        )
        .await
        .expect_err("the files are needed");
    assert!(matches!(error, IndexError::Damaged(_)), "{error}");
    // The rows of before are still there.
    expect_revenue(&index, &device.rules).await;
}

#[tokio::test]
async fn a_changed_file_is_never_used() {
    let device = Device::new("changed");
    let mut content = fs::read(device.facts()).expect("the file");
    let middle = content.len() / 2;
    content[middle] ^= 1;
    fs::write(device.facts(), content).expect("another content");
    let index = device.index().await;
    let damaged = index.follow(&device.rules).await.expect("no error");
    assert_eq!(damaged, [COMPANY]);
}

#[tokio::test]
async fn a_removed_company_leaves_no_rows() {
    let device = Device::new("removed");
    let index = device.index().await;
    let outlook = index.forecast(&device.rules, COMPANY).await;
    outlook.expect("an answer");
    let damaged = index.follow(&device.rules).await.expect("no error");
    assert!(damaged.is_empty());
    let database = device.database().await;
    let count = async || {
        let mut rows = Vec::new();
        for table in TABLES {
            let query = sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}"));
            let count: i64 = sqlx::query_scalar(query)
                .fetch_one(&database)
                .await
                .expect("a number");
            rows.push(count);
        }
        rows
    };
    assert!(count().await.iter().all(|rows| *rows > 0));

    fs::remove_dir_all(device.library.path().join(COMPANY)).expect("the company goes");
    index.follow(&device.rules).await.expect("no error");
    assert_eq!(count().await, [0; TABLES.len()]);
    let error = index
        .statement(
            &device.rules,
            COMPANY,
            Statement::Income,
            Periods::Quarters,
            None,
        )
        .await
        .expect_err("no company");
    assert!(matches!(
        error,
        IndexError::Company(CompanyError::Missing(_))
    ));
}

#[tokio::test]
async fn an_index_that_does_not_work_starts_again() {
    let device = Device::new("damaged");
    fs::write(device.path(), "not a database, but long enough to look at").expect("a file");
    let index = device.index().await;
    expect_revenue(&index, &device.rules).await;
    index.close().await;

    let database = device.database().await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "UPDATE companies SET origin = 'x'; DROP TABLE cells; PRAGMA user_version = {}",
        INDEX_VERSION + 1
    )))
    .execute(&database)
    .await
    .expect("another version");
    database.close().await;
    let index = device.index().await;
    expect_revenue(&index, &device.rules).await;

    // The same while the app runs, two times. The second time it goes on in memory.
    for _ in 0..2 {
        if let Ok(database) =
            SqlitePool::connect_with(SqliteConnectOptions::new().filename(device.path())).await
        {
            sqlx::raw_sql("DROP TABLE cells")
                .execute(&database)
                .await
                .expect("a damaged database");
            database.close().await;
        }
        expect_revenue(&index, &device.rules).await;
    }
}

#[tokio::test]
async fn without_a_place_for_a_file_the_index_is_in_memory() {
    let device = Device::new("memory");
    let index = Index::open(device.facts().join("index.sqlite"), device.library.clone())
        .await
        .expect("an index in memory");
    expect_revenue(&index, &device.rules).await;
}

#[tokio::test]
async fn many_questions_at_once_get_their_answers() {
    let device = Device::new("many");
    let index = Arc::new(device.index().await);
    let jobs: Vec<_> = (0..12)
        .map(|_| {
            let (index, rules) = (Arc::clone(&index), Arc::clone(&device.rules));
            tokio::spawn(async move { expect_revenue(&index, &rules).await })
        })
        .collect();
    for job in jobs {
        job.await.expect("an answer");
    }
}

/// Compares every ratio of the index with a calculation from the files.
#[tokio::test]
async fn the_index_has_the_ratios_with_their_prices() {
    const ID: &str = "nflx";
    let device = Device::with("ratios", ID);
    let index = device.index().await;
    let rules = &device.rules;
    let standard = device.expected_of(ID, None);
    let market = index.market(rules, ID).await.expect("a market");
    let measures = rules.measures.measures.iter();
    let measures: Vec<String> = measures.map(|measure| measure.id.clone()).collect();
    let statements = Statements {
        measures: &measures,
        columns: &standard.columns,
        market: &market,
    };
    let (mut cells, mut priced) = (0, 0);
    let mut all = Vec::new();
    for kind in KINDS {
        let ratios = index.ratios(rules, ID, kind).await.expect("ratios");
        let valuation = index.valuation(rules, ID, kind, None).await;
        let valuation = valuation.expect("a valuation");
        assert_eq!(ratios.columns, valuation.statement.columns);
        assert_eq!(valuation.days.len(), ratios.columns.len());
        for (place, heading) in ratios.columns.iter().enumerate() {
            let (year, span) = (heading.year, heading.span);
            let expected = statements.ratios(RATIOS, year, span).expect("a column");
            let rows = ratios.rows.iter().chain(&valuation.statement.rows);
            for ((ratio, figure), row) in RATIOS.iter().zip(&expected).zip(rows) {
                assert_eq!(row.measure, ratio.id);
                assert_eq!(row.cells[place], Shown::from(figure), "{year} {span:?}");
                let measure = ratio.id.to_owned();
                all.push((
                    NumberKey {
                        year,
                        span,
                        measure,
                    },
                    Some(figure.clone()),
                ));
                cells += 1;
                if cells % SAMPLE == 0 {
                    let one = index.ratio(rules, ID, year, span, ratio.id).await;
                    assert_eq!(one.expect("an answer").as_ref(), Some(figure));
                }
            }
            let day = heading
                .published
                .and_then(|day| Some(market.quote_since(day)?.day()));
            assert_eq!(valuation.days[place], day);
            priced += usize::from(day.is_some());
        }
    }
    assert!(cells > 500 && priced > 15, "{cells} {priced}");
    let none = index.ratio(rules, ID, 1900, Span::Year, "net_margin").await;
    assert_eq!(none.expect("an answer"), None);
    let none = index.ratio(rules, ID, 2025, Span::Year, "luck").await;
    assert_eq!(none.expect("an answer"), None);

    // The numbers of the statements can come together with the ratios, and a wrong key does not move the others.
    for column in standard.columns.iter().step_by(SAMPLE) {
        for (measure, figure) in measures.iter().zip(&column.figures) {
            let (year, span, measure) = (column.year, column.span, measure.clone());
            all.push((
                NumberKey {
                    year,
                    span,
                    measure,
                },
                Some(figure.clone()),
            ));
        }
        let (year, span, measure) = (column.year, column.span, "luck".to_owned());
        all.push((
            NumberKey {
                year,
                span,
                measure,
            },
            None,
        ));
    }
    let (keys, expected): (Vec<_>, Vec<_>) = all.into_iter().unzip();
    let figures = index.figures(rules, ID, &keys).await.expect("an answer");
    assert!(figures == expected);
}

/// A typed price changes only the column of now.
#[tokio::test]
async fn a_typed_price_changes_the_last_column() {
    const ID: &str = "nflx";
    let device = Device::with("typed", ID);
    let index = device.index().await;
    let rules = &device.rules;
    let market = index.market(rules, ID).await.expect("a market");
    let (last, today) = (date(2026, 11, 27), date(2026, 12, 24));
    // Twice the last price.
    let prices = BTreeMap::from([("NFLX".to_owned(), Decimal::new(12_186, 2))]);
    let typed = market.typed(today, &prices, today).expect("a price");
    let ask = async |typed| {
        let answer = index.valuation(rules, ID, Periods::Years, typed).await;
        answer.expect("a valuation")
    };
    let (before, after) = (ask(None).await, ask(Some(typed.clone())).await);
    assert_eq!(before.statement, after.statement);
    assert_eq!(before.days, after.days);
    let (before, after) = (before.now.expect("a column"), after.now.expect("a column"));
    assert_eq!((before.day, before.typed), (Some(last), false));
    assert_eq!((after.day, after.typed), (Some(today), true));
    assert_eq!(before.heading, after.heading);
    assert_eq!(before.heading.span.whole_year(), before.heading.span);
    let value = |shown: &Shown| match shown {
        Shown::Calculated { value, .. } => *value,
        other => panic!("no number: {other:?}"),
    };
    assert_eq!(
        value(&after.cells[0]),
        value(&before.cells[0]) * Decimal::TWO
    );
    for (ratio, place) in [("market_value", 0), ("price_to_earnings", 2)] {
        let one = index.ratio_now(rules, ID, ratio, Some(typed.clone())).await;
        let one = one.expect("an answer").expect("a ratio");
        assert_eq!(Shown::from(&one), after.cells[place]);
    }

    // An older typed price does not count any more.
    let old = Quote::new(vec![Price {
        ticker: "NFLX".to_owned(),
        day: last,
        value: Decimal::ONE,
        currency: "USD".to_owned(),
        origin: PriceOrigin::Typed,
    }]);
    let now = ask(old).await.now.expect("a column");
    assert_eq!(now, before);

    // Apple has no price in the test data, so its last column says so.
    let device = Device::new("no-price");
    let index = device.index().await;
    let answer = index.valuation(&device.rules, COMPANY, Periods::Years, None);
    let now = answer.await.expect("a valuation").now.expect("a column");
    assert_eq!((now.day, now.typed), (None, false));
    let missing = Shown::Missing {
        reason: Missing::NoPrice,
    };
    assert_eq!(now.cells[0], missing);
}

async fn netflix(index: &Index, rules: &Arc<Rules>) -> Forecast {
    match index.forecast(rules, "nflx").await.expect("an answer") {
        Outlook::Ready(made) => made,
        Outlook::None(reason) => panic!("no forecast: {reason:?}"),
    }
}

/// The index keeps forecasts, so a change of the method needs a new [`INDEX_VERSION`]. A change of the rules does not.
#[tokio::test]
async fn other_forecasts_need_another_version_of_the_index() {
    const FORECAST: (u32, &str) = (
        13,
        "5a58a06656e69df06bb2b84003d39e376b6a3041aa91dd416a3cddfc81b7f37f",
    );
    let device = Device::from("histories", "version", "nflx");
    let made = netflix(&device.index().await, &device.rules).await;
    assert_eq!(
        FORECAST,
        (
            INDEX_VERSION,
            sha256(&serde_json::to_vec(&made).expect("JSON")).as_str()
        ),
        "The forecast changed. Write the new hash here, and raise INDEX_VERSION if the code changed."
    );
}

/// Netflix is here with all its income statements, because a forecast needs many years.
#[tokio::test]
async fn a_forecast_is_kept_and_explains_every_number() {
    const ID: &str = "nflx";
    let device = Device::from("histories", "forecast", ID);
    let rules = &device.rules;
    let index = device.index().await;
    let made = netflix(&index, rules).await;
    assert_eq!(made.unit, "USD");
    assert_eq!(made.ahead.len(), STEPS);
    let (last, _) = made.quarters.last().expect("a quarter");
    assert_eq!(made.ahead[0].quarter, last.after(1));

    for ahead in &made.ahead {
        let figure = index
            .forecast_figure(rules, ID, ahead.quarter, made.day)
            .await;
        let figure = figure.expect("an answer").expect("a forecast");
        assert_eq!(figure.number(), Some((ahead.value, "USD")));
        let Figure::Forecast { range, inputs, .. } = figure else {
            panic!("another figure");
        };
        assert_eq!(range, ahead.range);
        assert!(inputs.iter().all(|input| input.number().is_some()));
    }
    // The first and the last test, and some between.
    for test in made.tests.iter().step_by(made.tests.len() / 3) {
        let figure = index
            .forecast_figure(rules, ID, test.quarter, test.day)
            .await;
        let figure = figure.expect("an answer").expect("a forecast");
        assert_eq!(figure.number(), Some((test.forecast, "USD")));
        let real = index
            .revenue_on(rules, ID, test.quarter, test.published)
            .await;
        let real = real.expect("an answer").expect("a number");
        assert_eq!(real.number(), Some((test.actual, "USD")));
        // On the day of the forecast nobody knew the number.
        let before = index.revenue_on(rules, ID, test.quarter, test.day).await;
        let before = before.expect("an answer");
        assert_eq!(
            before.and_then(|one| one.number().map(|(value, _)| value)),
            None
        );
    }
    let every = index.outlook_figures(rules, ID).await;
    let every = every.expect("an answer").expect("a forecast");
    assert_eq!(every.ahead.len(), STEPS);
    let numbers = every.tests.iter();
    let numbers = numbers.map(|test| (test.forecast.number(), test.actual.number()));
    let expected = made.tests.iter();
    let expected = expected.map(|test| (Some((test.forecast, "USD")), Some((test.actual, "USD"))));
    assert!(numbers.eq(expected));
    let (test, figures) = (&made.tests[SAMPLE], &every.tests[SAMPLE]);
    let one = index
        .forecast_figure(rules, ID, test.quarter, test.day)
        .await;
    assert_eq!(one.expect("an answer").as_ref(), Some(&figures.forecast));
    let one = index
        .revenue_on(rules, ID, test.quarter, test.published)
        .await;
    assert_eq!(one.expect("an answer").as_ref(), Some(&figures.actual));

    let far = made.ahead[0].quarter.after(STEPS);
    let none = index.forecast_figure(rules, ID, far, made.day).await;
    assert_eq!(none.expect("an answer"), None);

    // The next time it comes from the index: without this file nothing can be calculated.
    index.close().await;
    fs::remove_file(device.library.path().join("nflx/nflx-1-facts.parquet"))
        .expect("the file goes");
    let index = device.index().await;
    assert_eq!(netflix(&index, rules).await, made);
}

#[tokio::test]
async fn a_company_with_few_quarters_says_how_many_it_has() {
    let device = Device::with("few", "nflx");
    let index = device.index().await;
    let answer = index.forecast(&device.rules, "nflx").await;
    let statement = index
        .statement(
            &device.rules,
            "nflx",
            Statement::Income,
            Periods::Quarters,
            None,
        )
        .await
        .expect("a statement");
    let needed = LEAST_QUARTERS;
    let Outlook::None(NoForecast::TooFewQuarters { found, needed: of }) =
        answer.expect("an answer")
    else {
        panic!("a forecast from few quarters");
    };
    assert_eq!(of, needed);
    assert!(0 < found && found < needed && found <= statement.columns.len());
    let quarter = Quarter {
        year: 2027,
        quarter: 1,
    };
    let figure = index.forecast_figure(&device.rules, "nflx", quarter, date(2026, 10, 16));
    assert_eq!(figure.await.expect("an answer"), None);
}

//! Checks the published files of all companies as the app uses them. The files are not in the repository,
//! so `pnpm run check:data` starts these tests.

mod page;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs};

use fg_core::calendar::Calendar;
use fg_core::fact::{PlaceKind, Statement};
use fg_core::figure::{Figure, Formula, Shown};
use fg_core::forecast::{Forecast, Known, Method, forecast, known};
use fg_core::ratios::{RATIOS, Statements};
use fg_core::reported::reported_statements;
use fg_core::standard::{Periods, Span, Standardized, Standardizer};
use fg_data::company::Company;
use fg_data::index::{Index, Outlook};
use fg_data::library::Library;
use fg_data::parts::Parts;
use fg_data::rules::Rules;
use fg_data::user::Language;
use fg_publish::pack::Published;
use jiff::civil::{Date, date};
use page::printed;
use rust_decimal::{Decimal, RoundingStrategy};

/// Names the folder with the published files.
const PUBLISHED: &str = "FG_PUBLISHED";
/// Longest time to open a company that is on the device.
const OPENING: Duration = Duration::from_millis(300);

/// A device with all companies. Its files are links to the published ones.
struct Device {
    folder: PathBuf,
    library: Library,
    rules: Arc<Rules>,
}

impl Device {
    fn new(name: &str) -> Self {
        let source = env::var_os(PUBLISHED).expect("FG_PUBLISHED names a folder");
        let source = Path::new(&source);
        // A link needs the same disk.
        let folder = source.with_file_name(format!("check-{name}-{}", std::process::id()));
        let library = Library::new(folder.join("companies"));
        let published = Published::new(source);
        for (id, batches) in published.catalog().expect("a catalog").companies {
            let company = library.folder(&id).expect("a name");
            fs::create_dir_all(&company).expect("a folder");
            for batch in &batches {
                for file in &batch.files {
                    let from = published.file(batch.number, &file.name);
                    fs::hard_link(from, company.join(&file.name)).expect("a link");
                }
            }
            Company::install(company, batches).expect("a company");
        }
        Self {
            folder,
            library,
            rules: Arc::new(Rules::built_in().expect("valid rules")),
        }
    }

    fn calculate(&self, id: &str) -> Standardized {
        self.standardize(id, None, |standardizer| standardizer.known_at(None))
    }

    /// Asks the numbers of a company. With a day, the filings after it do not exist.
    fn standardize<T>(
        &self,
        id: &str,
        until: Option<Date>,
        ask: impl FnOnce(&Standardizer<'_>) -> T,
    ) -> T {
        let company = self
            .rules
            .companies
            .companies
            .iter()
            .find(|one| one.id == id);
        let calendar = Calendar {
            year_end_month: company.expect("a known company").fiscal_year_end_month,
        };
        let read = |company: &Company| (company.facts(), company.lines());
        let (facts, lines) = self.library.read(id, read).expect("a company");
        let (mut facts, mut lines) = (facts.expect("facts"), lines.expect("lines"));
        if let Some(until) = until {
            facts.retain(|fact| fact.filing.filed <= until);
            lines.retain(|line| line.filing.filed <= until);
        }
        ask(&Standardizer::new(
            &self.rules.measures,
            &self.rules.splits,
            id,
            calendar,
            &facts,
            &lines,
        ))
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // A folder that stays does not change the result of a test.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[tokio::test]
#[ignore = "needs the published files"]
async fn the_index_opens_every_company_quickly_and_with_the_same_numbers() {
    let device = Device::new("index");
    let path = device.folder.join("index.sqlite");
    let index = Index::open(&path, device.library.clone())
        .await
        .expect("an index");
    let companies = device.library.companies().expect("companies");
    assert_eq!(companies.len(), device.rules.companies.companies.len());

    for id in &companies {
        let start = Instant::now();
        let statement = index
            .statement(
                &device.rules,
                id,
                Statement::Income,
                Periods::Quarters,
                None,
            )
            .await;
        let first = start.elapsed();
        statement.expect("a statement");
        println!("{id}: first time {} ms", first.as_millis());
    }
    index.close().await;
    println!("size: {} bytes", fs::metadata(&path).expect("a file").len());

    // What a person waits for after the app starts: the database opens, and then the first statement.
    let measures = &device.rules.measures.measures;
    for id in &companies {
        let start = Instant::now();
        let index = Index::open(&path, device.library.clone())
            .await
            .expect("an index");
        index
            .statement(
                &device.rules,
                id,
                Statement::Income,
                Periods::Quarters,
                None,
            )
            .await
            .expect("a statement");
        let opening = start.elapsed();
        let expected = device.calculate(id);
        let last = expected.columns.last().expect("a period");
        let start = Instant::now();
        index
            .figure(&device.rules, id, last.year, last.span, "revenue", None)
            .await
            .expect("a figure");
        println!(
            "{id}: opens in {:.1} ms, one figure in {:.1} ms",
            opening.as_secs_f64() * 1e3,
            start.elapsed().as_secs_f64() * 1e3
        );
        assert!(opening < OPENING, "{id} opens in {opening:?}");

        let kinds = [Periods::Quarters, Periods::Years, Periods::LastTwelveMonths];
        for (statement, kind) in Statement::ALL
            .into_iter()
            .flat_map(|statement| kinds.map(|kind| (statement, kind)))
        {
            let shown = index
                .statement(&device.rules, id, statement, kind, None)
                .await
                .expect("a statement");
            let of_statement: Vec<usize> = (0..measures.len())
                .filter(|place| {
                    let measure = &measures[*place];
                    measure.statement == statement || measure.also_in == Some(statement)
                })
                .collect();
            assert_eq!(shown.rows.len(), of_statement.len());
            for (row, place) in shown.rows.iter().zip(of_statement) {
                let cells = expected
                    .columns
                    .iter()
                    .filter(|column| kind.has(column.span))
                    .map(|column| Shown::from(&column.figures[place]));
                assert!(row.cells.iter().cloned().eq(cells), "{id} {}", row.measure);
            }
        }
        for column in &expected.columns {
            for (measure, figure) in measures.iter().zip(&column.figures).step_by(9) {
                let full = index
                    .figure(
                        &device.rules,
                        id,
                        column.year,
                        column.span,
                        &measure.id,
                        None,
                    )
                    .await
                    .expect("a figure");
                assert_eq!(full.as_ref(), Some(figure), "{id} {}", measure.id);
            }
        }
        index.close().await;
    }
}

/// Every place of a number must be in the part that the app opens for it.
#[test]
#[ignore = "needs the published files"]
fn every_page_is_cut_without_a_loss() {
    let device = Device::new("parts");
    let mut sizes = Vec::new();
    let mut slowest = (Duration::ZERO, String::new());
    let mut places = 0;
    for id in device.library.companies().expect("companies") {
        let read = |company: &Company| {
            let facts = company.facts().expect("facts");
            let mut anchors: HashMap<(String, String), BTreeSet<String>> = HashMap::new();
            for place in facts.into_iter().map(|fact| fact.place) {
                if let Some(anchor) = place.anchor {
                    let page = (place.accession, place.document);
                    anchors.entry(page).or_default().insert(anchor);
                }
            }
            for filing in company.filings() {
                for document in &filing.documents {
                    let name = format!("{id}/{}/{}", filing.accession, document.name);
                    let start = Instant::now();
                    let page = company
                        .read_page(&filing.accession, &document.name)
                        .expect("a page");
                    let parts = Parts::new(page.clone());
                    let time = start.elapsed();
                    if time > slowest.0 {
                        slowest = (time, name.clone());
                    }
                    let whole: String = (0..parts.count())
                        .map(|number| parts.content(number).expect("a part"))
                        .collect();
                    let (_, body) = page.split_once("<body>").expect("a body");
                    let (body, _) = body.rsplit_once("</body>").expect("an end");
                    assert!(whole == body, "{name} lost something");
                    let shown: Vec<String> = (0..parts.count())
                        .map(|number| parts.render(number, Language::En, "").expect("a part"))
                        .collect();
                    sizes.extend(shown.iter().map(|part| (part.len(), name.clone())));
                    let page = (filing.accession.clone(), document.name.clone());
                    for anchor in anchors.get(&page).into_iter().flatten() {
                        let part = parts.part_of(anchor).expect("a known place");
                        let mark = format!(" id=\"{anchor}\"");
                        assert!(shown[part].contains(&mark), "{name} {anchor}");
                        places += 1;
                    }
                }
            }
        };
        device.library.read(&id, read).expect("a company");
    }
    sizes.sort();
    let at = |share: usize| sizes[(sizes.len() - 1) * share / 100].0 / 1024;
    println!(
        "{} parts, {places} places. KB: middle {}, 90% {}, 99% {}. Slowest to cut: {slowest:?}",
        sizes.len(),
        at(50),
        at(90),
        at(99)
    );
    for (size, name) in sizes.iter().rev().take(12) {
        println!("{} KB in {name}", size / 1024);
    }
    assert!(places > 100_000, "{places}");
}

/// Main documents whose table of contents has no links: older ones of Disney and Exxon Mobil, and those that
/// only lead to another document.
const WITHOUT_SECTIONS: usize = 60;

#[test]
#[ignore = "needs the published files"]
fn a_filing_with_a_linked_table_of_contents_has_sections() {
    let device = Device::new("sections");
    let mut without = Vec::new();
    for id in device.library.companies().expect("companies") {
        let read = |company: &Company| {
            for filing in company.filings() {
                let name = &filing.documents.first().expect("a document").name;
                let page = company.read_page(&filing.accession, name).expect("a page");
                let parts = Parts::new(page);
                let sections = parts.sections();
                for section in &sections {
                    let place = &section.place;
                    assert!(parts.part_of(place).is_some(), "{name} has no {place}");
                }
                if sections.is_empty() {
                    without.push(format!("{id} {} {} {name}", filing.form, filing.filed));
                }
            }
        };
        device.library.read(&id, read).expect("a company");
    }
    assert!(without.len() <= WITHOUT_SECTIONS, "{without:#?}");
}

/// How many numbers of the 20 companies the test below opens.
const OPENED: usize = 200;
/// One in so many numbers can have another sign on its page. Some companies give a cost without a sign
/// in their data and print it in parentheses.
const OTHER_SIGN: usize = 50;
/// The same numbers each time, so a failure can be repeated.
const SEED: u64 = 20_261_224;

/// The data files keep this many decimals, so a quotient has no more.
const DECIMALS: u32 = 8;

/// Chooses numbers in an order that looks random and is always the same.
struct Choice(u64);

impl Choice {
    /// The generator SplitMix64.
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^= mixed >> 31;
        usize::try_from(mixed % limit as u64).expect("below a small limit")
    }
}

/// Repeats the calculation of a figure from the inputs that the source panel shows.
fn repeat(formula: Formula, inputs: &[Figure]) -> Option<Decimal> {
    let numbers: Vec<Decimal> = inputs
        .iter()
        .map(|input| input.number().map_or(Decimal::ZERO, |(value, _)| value))
        .collect();
    let (first, others) = numbers.split_first()?;
    let quotient = || first.checked_div(others.iter().product());
    match formula {
        Formula::Sum => Some(numbers.iter().sum()),
        Formula::Difference => Some(first - others.iter().sum::<Decimal>()),
        Formula::Product => Some(numbers.iter().product::<Decimal>().round_dp(DECIMALS)),
        Formula::Quotient => Some(quotient()?.round_dp(DECIMALS)),
        Formula::Change => Some((quotient()? - Decimal::ONE).round_dp(DECIMALS)),
        Formula::Average => {
            let count = Decimal::from(numbers.len());
            Some((numbers.iter().sum::<Decimal>() / count).round_dp(DECIMALS))
        }
    }
}

/// Follows the inputs of a figure to a reported one, as a person does in the source panel. Returns nothing
/// for a number from outside the filings.
fn follow<'a>(mut figure: &'a Figure, choice: &mut Choice) -> Option<&'a Figure> {
    loop {
        match figure {
            Figure::Reported { .. } => return Some(figure),
            Figure::Calculated {
                value,
                formula,
                inputs,
                ..
            } => {
                let again = repeat(*formula, inputs).expect("a result");
                assert_eq!(again.normalize(), value.normalize(), "{figure:?}");
                let with_number: Vec<&Figure> = inputs
                    .iter()
                    .filter(|input| input.number().is_some())
                    .collect();
                figure = with_number[choice.below(with_number.len())];
            }
            _ => return None,
        }
    }
}

/// The main promise of the app: a click on any number opens the page where the same number is marked.
#[test]
#[ignore = "needs the published files"]
fn the_marked_place_of_a_number_shows_the_same_number() {
    let device = Device::new("places");
    let companies = device.library.companies().expect("companies");
    let mut choice = Choice(SEED);
    let (mut opened, mut other_sign, mut only_table, mut outside) = (0, 0, 0, 0);
    let mut wrong = Vec::new();
    for id in &companies {
        let read = |company: &Company| (company.facts(), company.lines());
        let (facts, lines) = device.library.read(id, read).expect("a company");
        let (facts, lines) = (facts.expect("facts"), lines.expect("lines"));
        let standard = device.calculate(id);
        let reported = reported_statements(&device.rules.splits, id, &facts, &lines);
        let has_number = |figure: &&Figure| figure.number().is_some();
        let standard: Vec<&Figure> = standard
            .columns
            .iter()
            .flat_map(|column| &column.figures)
            .filter(has_number)
            .collect();
        let reported: Vec<&Figure> = reported
            .iter()
            .flat_map(|(_, statement)| &statement.rows)
            .flat_map(|row| &row.figures)
            .filter(has_number)
            .collect();
        let mut of_company = 0;
        while of_company < OPENED / companies.len() {
            // Half of the numbers are from the statements as the company wrote them.
            let is_standard = of_company % 2 == 0;
            let from = if is_standard { &standard } else { &reported };
            let Some(figure) = follow(from[choice.below(from.len())], &mut choice) else {
                outside += 1;
                continue;
            };
            let Figure::Reported { value, source, .. } = figure else {
                unreachable!("only a reported number ends the way");
            };
            let place = &source.place;
            // Here the panel says that only the table is known, and it marks no number.
            let (Some(anchor), false) = (&place.anchor, place.kind == PlaceKind::Statement) else {
                only_table += 1;
                continue;
            };
            let page = device
                .library
                .read(id, |company| {
                    company.read_page(&place.accession, &place.document)
                })
                .expect("a company")
                .expect("a page");
            let parts = Parts::new(page);
            let part = parts.part_of(anchor).expect("a known place");
            let part = parts.render(part, Language::En, "").expect("a part");
            let found = printed(&part, anchor).expect("a marked element");
            let scale = Decimal::from_scientific(&format!("1e{}", source.scale)).expect("a power");
            let is_same = found.digits.map(|digits| digits * scale) == Some(value.abs());
            // A standardized number can have another sign, because all costs are positive there.
            let has_sign =
                is_standard || value.is_zero() || value.is_sign_negative() == found.is_negative;
            other_sign += usize::from(is_same && !has_sign);
            if !is_same {
                wrong.push(format!("{id} {value} {source:?} shows {found:?}"));
            }
            of_company += 1;
            opened += 1;
        }
    }
    println!(
        "{opened} numbers opened, {other_sign} with another sign. Not counted: {only_table} with only a table, {outside} from outside the filings"
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(
        other_sign * OTHER_SIGN <= opened,
        "{other_sign} have another sign"
    );
    assert_eq!(opened, OPENED);
}

/// Most that a market value changes between two prices of the SEC. A forgotten split changes it more.
const LARGEST_CHANGE: Decimal = Decimal::from_parts(5, 0, 0, false, 1);
/// The reports without a price in the month after them. The first prices are of the end of 2015.
const WITHOUT_PRICE: [(&str, Date); 1] = [("tsla", date(2018, 11, 2))];
const FIRST_PRICES: Date = date(2015, 12, 31);

#[tokio::test]
#[ignore = "needs the published files"]
async fn every_report_has_a_market_value_and_no_split_changes_it() {
    let device = Device::new("market");
    let index = Index::open(device.folder.join("index.sqlite"), device.library.clone())
        .await
        .expect("an index");
    for id in device.library.companies().expect("companies") {
        let market = index.market(&device.rules, &id).await.expect("a market");
        let mut days: Vec<Date> = device
            .library
            .read(&id, |company| {
                let filings = company.filings();
                filings.iter().map(|filing| filing.filed).collect()
            })
            .expect("a company");
        days.sort_unstable();

        let last = market.last_quote().expect("a price").day();
        let mut reports = 0;
        for day in days
            .iter()
            .filter(|day| (FIRST_PRICES..=last).contains(*day))
        {
            let Some(quote) = market.quote_since(*day) else {
                assert!(WITHOUT_PRICE.contains(&(id.as_str(), *day)), "{id}: {day}");
                continue;
            };
            reports += 1;
            let value = market.value(quote);
            assert!(
                matches!(value, Figure::Calculated { .. }),
                "{id}: {day} has {value:?}"
            );
        }

        let mut largest = (Decimal::ZERO, last);
        let mut before: Option<Decimal> = None;
        let mut count = 0;
        for quote in market.quotes().filter(|quote| quote.day() >= days[0]) {
            let Figure::Calculated { value, .. } = market.value(quote) else {
                panic!("{id}: no value on {}", quote.day());
            };
            if let Some(before) = before {
                let change = (value / before - Decimal::ONE).abs();
                largest = largest.max((change, quote.day()));
            }
            before = Some(value);
            count += 1;
        }
        println!(
            "{id}: {reports} reports, {count} days, largest change {:.3} on {}",
            largest.0, largest.1
        );
        assert!(largest.0 < LARGEST_CHANGE, "{id}: {largest:?}");
    }
    index.close().await;
}

/// Ratios that a company prints in its annual report, in percent, with one or no decimal. They have the same
/// definition as the ones of the app: Walmart divides its return by the average of the assets at the start and
/// at the end of the year.
const PRINTED: [(&str, &str, i16, &str); 20] = [
    ("aapl", "gross_margin", 2026, "48.8"),
    ("aapl", "gross_margin", 2025, "46.9"),
    ("aapl", "gross_margin", 2024, "46.2"),
    ("nvda", "gross_margin", 2026, "71.1"),
    ("nvda", "gross_margin", 2025, "75.0"),
    ("nke", "gross_margin", 2026, "42.9"),
    ("nke", "gross_margin", 2025, "42.7"),
    ("nke", "gross_margin", 2024, "44.6"),
    ("nke", "net_margin", 2026, "6.7"),
    ("nke", "net_margin", 2025, "7.0"),
    ("nke", "net_margin", 2024, "11.1"),
    ("tsla", "gross_margin", 2025, "18.0"),
    ("tsla", "gross_margin", 2024, "17.9"),
    ("nflx", "operating_margin", 2025, "29.5"),
    ("nflx", "operating_margin", 2024, "26.7"),
    ("mcd", "operating_margin", 2025, "46.1"),
    ("mcd", "operating_margin", 2024, "45.2"),
    ("googl", "operating_margin", 2025, "32"),
    ("wmt", "return_on_assets", 2026, "8.2"),
    ("wmt", "return_on_assets", 2025, "7.9"),
];
/// Longest time to open the ratios of a company that is in the index.
const OPENING_RATIOS: Duration = Duration::from_millis(100);
/// The panel shows inputs with eight decimals, so a repeated calculation differs from the exact one by less
/// than this part of the result.
const PRECISION: Decimal = Decimal::from_parts(1, 0, 0, false, 5);

/// Repeats every calculation behind a ratio.
fn check_ratio(figure: &Figure) {
    let (Figure::Calculated { inputs, .. } | Figure::NoResult { inputs, .. }) = figure else {
        return;
    };
    if let Figure::Calculated { value, formula, .. } = figure {
        assert!(
            inputs.iter().all(|input| input.number().is_some()),
            "{figure:?}"
        );
        let again = repeat(*formula, inputs).expect("a result");
        let room = value.abs().max(Decimal::ONE) * PRECISION;
        assert!((again - value).abs() <= room, "{again} {figure:?}");
    }
    inputs.iter().for_each(check_ratio);
}

#[tokio::test]
#[ignore = "needs the published files"]
async fn every_ratio_of_every_company_has_its_calculation_or_a_reason() {
    let device = Device::new("ratios");
    let index = Index::open(device.folder.join("index.sqlite"), device.library.clone())
        .await
        .expect("an index");
    let rules = &device.rules;
    let mut states: BTreeMap<&str, BTreeMap<String, usize>> = BTreeMap::new();
    for id in device.library.companies().expect("companies") {
        index
            .market(rules, &id)
            .await
            .expect("the first calculation");
        let start = Instant::now();
        let table = index.ratios(rules, &id, Periods::Quarters).await;
        let ratios = start.elapsed();
        table.expect("ratios");
        let start = Instant::now();
        let table = index.valuation(rules, &id, Periods::Quarters, None).await;
        let valuation = start.elapsed();
        let now = table.expect("a valuation").now.expect("a column of now");
        assert!(now.day.is_some(), "{id} has no price");
        println!(
            "{id}: ratios in {:.1} ms, valuation in {:.1} ms",
            ratios.as_secs_f64() * 1e3,
            valuation.as_secs_f64() * 1e3
        );
        assert!(ratios.max(valuation) < OPENING_RATIOS, "{id}");

        let market = index.market(rules, &id).await.expect("a market");
        let columns = device.calculate(&id).columns;
        let measures = rules.measures.measures.iter();
        let measures: Vec<String> = measures.map(|measure| measure.id.clone()).collect();
        let statements = Statements {
            measures: &measures,
            columns: &columns,
            market: &market,
        };
        let now = statements.ratios_now(RATIOS, None).expect("12 months");
        let past = columns
            .iter()
            .filter_map(|column| statements.ratios(RATIOS, column.year, column.span));
        for figures in past.chain([now]) {
            for (ratio, figure) in RATIOS.iter().zip(&figures) {
                check_ratio(figure);
                let state = figure.cause().map_or("number".to_owned(), |cause| {
                    let cause = serde_json::to_value(cause).expect("JSON");
                    cause["reason"].as_str().expect("a reason").to_owned()
                });
                *states
                    .entry(ratio.id)
                    .or_default()
                    .entry(state)
                    .or_default() += 1;
            }
            let of = |id: &str| {
                let place = RATIOS.iter().position(|ratio| ratio.id == id);
                let (value, _) = figures[place.expect("a ratio")].number()?;
                Some(value)
            };
            if let (Some(operating), Some(financial), Some(total)) = (
                of("operating_leverage"),
                of("financial_leverage"),
                of("total_leverage"),
            ) {
                let room = total.abs().max(Decimal::ONE) * PRECISION;
                let product = operating * financial;
                assert!((product - total).abs() <= room, "{id}: {product} {total}");
            }
        }
        for (_, ratio, year, printed) in PRINTED.iter().filter(|(company, ..)| *company == id) {
            let figure = index.ratio(rules, &id, *year, Span::Year, ratio).await;
            let figure = figure.expect("an answer").expect("a year");
            let (value, _) = figure.number().expect("a number");
            let printed: Decimal = printed.parse().expect("a number");
            let value = (value * Decimal::ONE_HUNDRED)
                .round_dp_with_strategy(printed.scale(), RoundingStrategy::MidpointAwayFromZero);
            assert_eq!(value, printed, "{id} {ratio} {year}");
        }
    }
    for (ratio, states) in states {
        println!("{ratio}: {states:?}");
    }
    index.close().await;
}

/// The measure that the app forecasts.
const FORECAST: &str = "revenue";
/// Days of the past from which a forecast must be the same with and without the later filings.
const PAST_DAYS: [Date; 3] = [date(2020, 6, 30), date(2022, 12, 31), date(2025, 6, 30)];
/// Part of the real numbers that all ranges together should hold, in percent. The ranges aim at 80.
const HELD: (usize, usize) = (65, 95);
/// A method that is worse than "same as last year" in more companies is not worth its place.
const WORSE_COMPANIES: usize = 15;

impl Device {
    fn known(&self, id: &str, until: Option<Date>) -> Vec<Known> {
        let measure = self.rules.measures.position(FORECAST).expect("a measure");
        self.standardize(id, until, |standardizer| known(standardizer, measure))
    }
}

fn percent(part: Option<Decimal>) -> String {
    part.map_or_else(
        || "none".to_owned(),
        |part| format!("{:.2}", part * Decimal::ONE_HUNDRED),
    )
}

/// Counts the real numbers that had a range before, and the ones inside.
fn held(made: &Forecast) -> (usize, usize) {
    let with_range = made
        .tests
        .iter()
        .filter_map(|test| test.range.map(|range| range.holds(test.actual)));
    let all: Vec<bool> = with_range.collect();
    (all.iter().filter(|inside| **inside).count(), all.len())
}

#[test]
#[ignore = "needs the published files"]
fn every_forecast_uses_only_what_was_public_and_its_range_holds() {
    let device = Device::new("forecast");
    let (mut inside, mut all) = (0, 0);
    let mut worse = [0; Method::ALL.len()];
    println!("company | method | error | last year | tests | days | held");
    for id in device.library.companies().expect("companies") {
        let states = device.known(&id, None);
        let made = forecast(&states).expect("a forecast");
        assert_eq!(forecast(&states).as_ref(), Ok(&made), "{id}");

        let last_year = made.scores[0].error;
        for (count, score) in worse.iter_mut().zip(&made.scores) {
            *count += usize::from(score.error > last_year);
        }
        let (held, ranges) = held(&made);
        inside += held;
        all += ranges;
        println!(
            "{id} | {:?} | {} | {} | {} | {} | {held} of {ranges}",
            made.method,
            percent(made.error),
            percent(last_year),
            made.tests.len(),
            made.days(),
        );

        for day in PAST_DAYS {
            let then: Vec<Known> = device.known(&id, Some(day));
            let same = states.iter().filter(|state| state.day <= day);
            assert!(same.eq(&then), "{id} knew something on {day}");
            let Ok(before) = forecast(&then) else {
                continue;
            };
            // Tests whose real number was public on that day.
            let done = made.tests.iter().filter(|test| {
                before
                    .tests
                    .iter()
                    .any(|one| (one.day, one.step) == (test.day, test.step))
            });
            assert!(done.eq(&before.tests), "{id} changed after {day}");
        }
    }
    println!("ranges: {inside} of {all}");
    println!("worse than last year: {worse:?}");
    let (least, most) = HELD;
    assert!((all * least..=all * most).contains(&(inside * 100)));
    assert!(worse.iter().all(|count| *count <= WORSE_COMPANIES));
}

/// Tests of the past between two that are checked. It is no multiple of the steps, so each step has its turn.
const BETWEEN_TESTS: usize = 7;

#[tokio::test]
#[ignore = "needs the published files"]
async fn an_explained_forecast_has_the_number_of_the_table() {
    let device = Device::new("explained");
    let rules = &device.rules;
    let index = Index::open(device.folder.join("index.sqlite"), device.library.clone())
        .await
        .expect("an index");
    let mut longest = Duration::ZERO;
    for id in device.library.companies().expect("companies") {
        let outlook = index.forecast(rules, &id).await.expect("an answer");
        let Outlook::Ready(made) = outlook else {
            panic!("{id} has no forecast");
        };
        for ahead in &made.ahead {
            let figure = index
                .forecast_figure(rules, &id, ahead.quarter, made.day)
                .await;
            let figure = figure.expect("an answer").expect("a forecast");
            let (value, _) = figure.number().expect("a number");
            assert_eq!(value, ahead.value, "{id} {:?}", ahead.quarter);
        }
        for test in made.tests.iter().step_by(BETWEEN_TESTS) {
            let start = Instant::now();
            let figure = index
                .forecast_figure(rules, &id, test.quarter, test.day)
                .await;
            longest = longest.max(start.elapsed());
            let figure = figure.expect("an answer").expect("a forecast");
            let (value, _) = figure.number().expect("a number");
            assert_eq!(value, test.forecast, "{id} {:?} {}", test.quarter, test.day);

            let actual = index
                .revenue_on(rules, &id, test.quarter, test.published)
                .await;
            let actual = actual.expect("an answer").expect("a number");
            let (value, _) = actual.number().expect("a number");
            assert_eq!(value, test.actual, "{id} {:?}", test.quarter);
        }
    }
    println!("longest wait for a past forecast: {longest:?}");
    index.close().await;
}

#[test]
#[ignore = "needs the published files"]
fn a_balance_sheet_keeps_its_equity_and_shows_the_restated_one() {
    /// Company, measure, fiscal year, quarter, and then the balance sheet and a later statement of
    /// equity in millions.
    const RESTATED: [(&str, &str, i16, u8, i64, i64); 4] = [
        ("ba", "total_equity", 2017, 2, -1978, -822),
        ("dal", "equity_of_parent", 2018, 2, 12856, 12634),
        ("msft", "equity_of_parent", 2017, 2, 68809, 81829),
        ("tsla", "total_equity", 2024, 2, 67191, 67610),
    ];
    let device = Device::new("equity");
    for (id, measure, year, quarter, own, later) in RESTATED {
        let table = device.calculate(id);
        let position = device.rules.measures.position(measure).expect("a measure");
        let column = table
            .columns
            .iter()
            .find(|column| column.year == year && column.span == Span::Quarter(quarter))
            .expect("a column");
        let millions = |figure: &Figure| {
            let (value, _) = figure.number().expect("a number");
            (value / Decimal::from(1_000_000)).normalize()
        };
        let figure = &column.figures[position];
        assert_eq!(millions(figure), Decimal::from(own), "{id}");
        let versions: Vec<Decimal> = figure.versions().iter().map(millions).collect();
        assert!(
            versions.contains(&Decimal::from(later)),
            "{id}: {versions:?}"
        );
    }
}

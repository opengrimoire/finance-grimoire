//! Maintainer tool that prepares, checks and signs the shared data. It never ships.

use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use fg_core::fact::Statement;
use fg_core::ratios;
use fg_core::standard::Span;
use fg_data::batch::Batch;
use fg_data::rows::{read_facts, read_second_reading};
use fg_data::rules::{Company, Comparison as Level, RulesError, read_companies, read_rules};
use fg_publish::compare::{Reference, compare};
use fg_publish::explain::{Explanations, report};
use fg_publish::import::import;
use fg_publish::pack::Published;
use fg_publish::prepare::SourceFolder;
use fg_publish::signing::keys::{SecretKey, read_public};
use fg_publish::signing::root::{is_test, newest_root, read_root, sign_root};
use fg_publish::signing::site::{Site, megabytes, undo};
use fg_publish::signing::{SigningError, Validity, expiry, password};
use fg_publish::source::Source;
use fg_publish::table::Table;
use fg_publish::verify::Public;
use jiff::Timestamp;

/// What the comparison says about a company whose annual reports also go to the SEC.
const ONLY_ITS_YEARS: &str =
    "only its years have a second reading, from the annual reports that it sends to the SEC";
/// What the comparison says about a company that sends no report to the SEC.
const ONLY_WITH_ITSELF: &str =
    "compared only with itself, because only the SEC publishes a second reading of the numbers";

const USAGE: &str = "Usage:
  fg-publish table <folder of the rules> <folder of all companies> <company> <income|balance|cash_flow|ratios|valuation> <year|quarter|last_twelve_months>
  fg-publish trace <folder of the rules> <folder of all companies> <company> <measure or ratio> <fiscal year>
  fg-publish gaps <folder of the rules> <folder of all companies> [company]...
  fg-publish compare <folder of the rules> <folder of all companies> [company]...
  fg-publish import <folder of the rules> <folder of the extracted data of Scriptorium> <folder of all companies> [company]...
  fg-publish pack [--renew] <folder of the rules> <folder of all companies> <published folder> [company]...

  fg-publish new-key <new key file>
  fg-publish test-keys <folder of the rules> <new folder>
  fg-publish root <folder of the rules> <folder of the roots> <main key file> <public half of the publishing key>
  fg-publish sign [--withdraw] <folder of the rules> <folder of all companies> <published folder> <page folder> <publishing key file>
  fg-publish undo <published folder> <page folder> <version of the list>
  fg-publish verify-files [--server <address>] <folder of the rules> <published folder> <page folder>
  fg-publish verify-page [--server <address>] <folder of the rules> <page folder>

Without a company, a command uses all companies of the rules. Passwords are always typed.";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&words) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(words: &[&str]) -> Result<String, Box<dyn Error>> {
    match words {
        ["table", rules, companies, company, statement, span] => {
            let wanted = match *span {
                "year" => |span| span == Span::Year,
                "quarter" => |span| matches!(span, Span::Quarter(_)),
                "last_twelve_months" => |span| matches!(span, Span::LastTwelveMonths(_)),
                _ => return Err(USAGE.into()),
            };
            let table = Table::read(Path::new(rules), Path::new(companies), company)?;
            Ok(match *statement {
                "ratios" => table.ratios(ratios::Table::Ratios, wanted),
                "valuation" => table.ratios(ratios::Table::Valuation, wanted),
                name => table.statement(Statement::from_name(name).ok_or(USAGE)?, wanted),
            })
        }
        ["trace", rules, companies, company, measure, year] => {
            let table = Table::read(Path::new(rules), Path::new(companies), company)?;
            Ok(table.trace(measure, year.parse()?))
        }
        ["gaps", rules, companies, wanted @ ..] => {
            let mut text = String::new();
            for company in chosen(Path::new(rules), wanted)? {
                let table = Table::read(Path::new(rules), Path::new(companies), &company)?;
                text.push_str(&format!("{company}\n{}\n", table.gaps()));
            }
            Ok(text)
        }
        ["import", rules, extracted, companies, wanted @ ..] => {
            let done = import(
                Path::new(rules),
                Path::new(extracted),
                Path::new(companies),
                wanted,
            )?;
            let lines: Vec<String> = done
                .iter()
                .map(|one| {
                    let reading = one.second_reading.map_or_else(String::new, |numbers| {
                        format!(", {numbers} numbers of a second reading")
                    });
                    let prices = one.prices.iter().flat_map(|prices| prices.lines());
                    let prices: String = prices.map(|line| format!("\n  {line}")).collect();
                    format!(
                        "{}: {} filings of {}, {} numbers and texts, {} lines{reading}{prices}",
                        one.company,
                        one.filings,
                        one.source.name(),
                        one.facts,
                        one.lines
                    )
                })
                .collect();
            Ok(lines.join("\n"))
        }
        ["compare", rules, companies, wanted @ ..] => {
            let (rules, companies) = (Path::new(rules), Path::new(companies));
            // A company that the maintainer named must be here. Without names, the rules can have more companies
            // than this device.
            let (here, absent): (Vec<String>, Vec<String>) = chosen(rules, wanted)?
                .into_iter()
                .partition(|company| !wanted.is_empty() || companies.join(company).is_dir());
            let mut text = compare_all(rules, companies, &by_second_reading(rules, here)?)?;
            if !absent.is_empty() {
                text.push_str(&format!("No files on this device: {}", absent.join(", ")));
            }
            Ok(text)
        }
        ["pack", rest @ ..] => {
            let (renew, rest) = match rest {
                ["--renew", rest @ ..] => (true, rest),
                rest => (false, rest),
            };
            let [rules, companies, published, wanted @ ..] = rest else {
                return Err(USAGE.into());
            };
            pack(
                Path::new(rules),
                Path::new(companies),
                &Published::new(*published),
                wanted,
                renew,
            )
        }
        ["new-key", path] => {
            let password = password::ask_new("Password for the new key")?;
            let public = SecretKey::make()?.save(Path::new(path), &password)?;
            Ok(format!(
                "Private key: {path}\nPublic half: {}",
                public.display()
            ))
        }
        ["test-keys", rules, folder] => test_keys(Path::new(rules), Path::new(folder)),
        ["root", rules, folder, main, publishing] => {
            let publishing = read_public(Path::new(publishing))?;
            let password = password::ask("Password of the main key")?;
            let main = SecretKey::open(Path::new(main), &password)?;
            let folder = Path::new(folder);
            // A test root is only followed by a test root.
            let test = match newest_root(folder)? {
                Some((_, path)) => is_test(&read_root(&path)?),
                None => false,
            };
            let expires = expiry(Timestamp::now(), validity(Path::new(rules))?.root_days)?;
            let path = wait(sign_root(folder, &main, &publishing, &expires, test))??;
            Ok(format!("{} is valid until {expires}", path.display()))
        }
        ["sign", rest @ ..] => {
            let (withdraw, rest) = match rest {
                ["--withdraw", rest @ ..] => (true, rest),
                rest => (false, rest),
            };
            let [rules, companies, published, site, key] = rest else {
                return Err(USAGE.into());
            };
            sign(
                Path::new(rules),
                Path::new(companies),
                &Published::new(*published),
                &Site::new(*site),
                Path::new(key),
                withdraw,
            )
        }
        ["undo", published, site, version] => {
            let catalog = undo(
                &Published::new(*published),
                &Site::new(*site),
                version.parse()?,
            )?;
            let batches = catalog.companies.values().map(Vec::len).sum::<usize>();
            Ok(format!(
                "The catalog is the one of version {version}, with {batches} batches. Sign it now with --withdraw."
            ))
        }
        ["verify-files", rest @ ..] => {
            let (server, rest) = server(rest);
            let [rules, published, page] = rest else {
                return Err(USAGE.into());
            };
            let public = Public::new(Path::new(rules), &Site::new(*page), server)?;
            let files = wait(public.check_files(&Published::new(*published)))??;
            Ok(format!("{files} public data files are right"))
        }
        ["verify-page", rest @ ..] => {
            let (server, rest) = server(rest);
            let [rules, page] = rest else {
                return Err(USAGE.into());
            };
            let page = Site::new(*page);
            let files = wait(Public::new(Path::new(rules), &page, server)?.check_page(&page))??;
            Ok(format!("{files} files of the public page are right"))
        }
        _ => Err(USAGE.into()),
    }
}

/// Reads the address of a server for tests, which only a page with test keys can use.
fn server<'a, 'b>(words: &'b [&'a str]) -> (Option<&'a str>, &'b [&'a str]) {
    match words {
        ["--server", server, rest @ ..] => (Some(server), rest),
        rest => (None, rest),
    }
}

/// Compares the numbers of some companies. A company with a second reading is compared with the numbers that the
/// SEC read from its filings or from its annual reports, and every company with itself. A difference without a
/// reason is an error.
fn compare_all(
    rules: &Path,
    companies: &Path,
    selection: &Selection,
) -> Result<String, Box<dyn Error>> {
    let explanations: Explanations = read_rules(&rules.join("differences.toml"))?;
    let mut text = String::new();
    let mut problems = 0;
    let list = read_companies(&rules.join("companies.toml"))?.companies;
    for company in selection.all() {
        let source =
            Source::read(rules, companies, company).map_err(|error| of_company(company, error))?;
        let level = list
            .iter()
            .find(|one| one.id == *company)
            .map_or(Level::OwnNumbers, Company::comparison);
        let folder = SourceFolder::new(companies, company);
        let numbers = match level {
            Level::SecondReading => read_facts(&folder.reference()),
            Level::AnnualReading => read_second_reading(&folder.second_reading()),
            Level::OwnNumbers => Ok(Vec::new()),
        }
        .map_err(|error| of_company(company, error))?;
        let reference = match level {
            Level::SecondReading => Reference::SameFilings(&numbers),
            Level::AnnualReading => Reference::OtherFilings(&numbers),
            Level::OwnNumbers => Reference::None,
        };
        let one = report(company, &compare(&source, reference), &explanations);
        text.push_str(&one.text);
        if level == Level::AnnualReading {
            text.push_str(&format!("  {ONLY_ITS_YEARS}\n"));
        }
        if level == Level::OwnNumbers {
            text.push_str(&format!("  {ONLY_WITH_ITSELF}\n"));
        }
        problems += one.problems;
    }
    if problems > 0 {
        return Err(format!("{text}{problems} problems need a reason or a change").into());
    }
    Ok(text)
}

/// Makes both keys and a root that no release of the app accepts.
fn test_keys(rules: &Path, folder: &Path) -> Result<String, Box<dyn Error>> {
    if folder.exists() {
        return Err(format!("{} already exists", folder.display()).into());
    }
    let password = password::ask_new("Password for both test keys")?;
    let (main, publishing) = (SecretKey::make()?, SecretKey::make()?);
    main.save(&folder.join("test-main.pem"), &password)?;
    publishing.save(&folder.join("test-publishing.pem"), &password)?;
    let expires = expiry(Timestamp::now(), validity(rules)?.root_days)?;
    let root = wait(sign_root(
        folder,
        &main,
        &publishing.public()?,
        &expires,
        true,
    ))??;
    Ok(format!(
        "TEST KEYS in {}. No release of the app accepts {}.",
        folder.display(),
        root.display()
    ))
}

/// Checks everything, shows a summary, and signs after the password is typed.
fn sign(
    rules: &Path,
    companies: &Path,
    published: &Published,
    site: &Site,
    key: &Path,
    withdraw: bool,
) -> Result<String, Box<dyn Error>> {
    let review = site.review(published, rules)?;
    let catalog = published.catalog()?;
    for (company, batches) in &catalog.companies {
        if !review.unchecked.contains(company) {
            continue;
        }
        let outdated = published.outdated(companies, company, batches)?;
        if !outdated.is_empty() {
            return Err(format!(
                "{company}: {} published filings have other rows now. The comparison would not check them.",
                outdated.len()
            )
            .into());
        }
    }
    let selection = by_second_reading(rules, review.unchecked.clone())?;
    compare_all(rules, companies, &selection)?;
    println!("{review}");
    if review.unchecked.is_empty() {
        println!("Comparison: not needed, because all numbers were signed before");
    }
    if !selection.with_reading.is_empty() {
        println!(
            "Comparison with the SEC: every difference has a reason, in {} of {} companies",
            selection.with_reading.len(),
            catalog.companies.len()
        );
    }
    if !selection.with_years.is_empty() {
        println!(
            "No difference looks like a reading mistake, but only the years of these companies have a second reading, from the annual reports that they send to the SEC: {}",
            selection.with_years.join(", ")
        );
    }
    if !selection.alone.is_empty() {
        println!(
            "Every difference has a reason, but each of these companies is {ONLY_WITH_ITSELF}: {}",
            selection.alone.join(", ")
        );
    }
    if !review.withdrawn.is_empty() && !withdraw {
        return Err(SigningError::Withdrawn(review.withdrawn.len()).into());
    }
    let password = password::ask("Password of the publishing key, to sign this list")?;
    let key = SecretKey::open(key, &password)?;
    let expires = expiry(Timestamp::now(), validity(rules)?.list_days)?;
    wait(site.sign(published, &review, &key, &expires, withdraw))??;
    Ok(format!(
        "Version {} is signed and valid until {expires}",
        review.version
    ))
}

fn validity(rules: &Path) -> Result<Validity, RulesError> {
    read_rules(&rules.join("publishing.toml"))
}

/// Runs one job of the signing library.
fn wait<T>(job: impl Future<Output = T>) -> std::io::Result<T> {
    Ok(tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(job))
}

/// Says which company an error is about.
fn of_company(company: &str, error: impl Error) -> String {
    format!("{company}: {error}")
}

/// Companies by what their numbers are compared with.
#[derive(Debug, PartialEq, Eq, Default)]
struct Selection {
    /// The SEC read the same filings.
    with_reading: Vec<String>,
    /// The SEC read only the annual reports that the company sends to it.
    with_years: Vec<String>,
    /// Nobody else read the numbers, so they are compared only with each other.
    alone: Vec<String>,
}

impl Selection {
    /// Returns every company, in the order of the summary.
    fn all(&self) -> impl Iterator<Item = &String> {
        self.with_reading
            .iter()
            .chain(&self.with_years)
            .chain(&self.alone)
    }
}

/// Sorts companies by the second reading that exists for their numbers.
fn by_second_reading(rules: &Path, companies: Vec<String>) -> Result<Selection, RulesError> {
    let list = read_companies(&rules.join("companies.toml"))?;
    let mut selection = Selection::default();
    for id in companies {
        let level = list
            .companies
            .iter()
            .find(|one| one.id == id)
            .map_or(Level::OwnNumbers, Company::comparison);
        match level {
            Level::SecondReading => selection.with_reading.push(id),
            Level::AnnualReading => selection.with_years.push(id),
            Level::OwnNumbers => selection.alone.push(id),
        }
    }
    Ok(selection)
}

/// Returns the wanted companies, or all of them.
fn chosen(rules: &Path, wanted: &[&str]) -> Result<Vec<String>, Box<dyn Error>> {
    let list = read_companies(&rules.join("companies.toml"))?;
    if wanted.is_empty() {
        return Ok(list.companies.into_iter().map(|one| one.id).collect());
    }
    for name in wanted {
        if !list.companies.iter().any(|one| one.id == *name) {
            return Err(format!("{name} is not in the list of companies").into());
        }
    }
    Ok(wanted.iter().map(|name| (*name).to_owned()).collect())
}

/// Publishes the new filings of some companies in one batch. With `renew`, a company gets one new batch
/// with all its filings, and the catalog forgets the older ones.
fn pack(
    rules: &Path,
    companies: &Path,
    published: &Published,
    wanted: &[&str],
    renew: bool,
) -> Result<String, Box<dyn Error>> {
    let mut catalog = published.catalog()?;
    let number = catalog.next_number();
    let mut absent = Vec::new();
    for company in chosen(rules, wanted)? {
        if wanted.is_empty() && !companies.join(&company).is_dir() {
            absent.push(company);
            continue;
        }
        let known = match catalog.companies.get(&company) {
            Some(batches) if !renew => batches.as_slice(),
            _ => &[],
        };
        let outdated = published
            .outdated(companies, &company, known)
            .map_err(|error| of_company(&company, error))?;
        if !outdated.is_empty() {
            println!(
                "{company}: {} published filings have other rows now. Use --renew.",
                outdated.len()
            );
        }
        let added = published
            .add(companies, &company, known, number)
            .map_err(|error| of_company(&company, error))?;
        match added {
            Some(batch) => {
                let files: Vec<String> = batch
                    .files
                    .iter()
                    .map(|file| format!("{} {}", megabytes(file.size), file.kind.suffix()))
                    .collect();
                let content = match batch.filings.len() {
                    0 => "new prices".to_owned(),
                    count => format!("{count} filings"),
                };
                println!(
                    "{company}: {content} in {}, {}",
                    batch.folder(),
                    files.join(", ")
                );
                if renew {
                    catalog.renew(&company, batch);
                } else {
                    catalog.add(&company, batch);
                }
            }
            None => println!("{company}: nothing new"),
        }
    }
    if !absent.is_empty() {
        println!("No files on this device: {}", absent.join(", "));
    }
    published.write_list(&catalog, rules)?;
    let size: u64 = catalog.companies.values().flatten().map(Batch::size).sum();
    Ok(format!("{} in total", megabytes(size)))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Selection, by_second_reading};

    #[test]
    fn companies_without_a_second_reading_are_compared_alone() {
        let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let names = ["aapl", "walmex", "kof", "msft", "unknown"]
            .map(str::to_owned)
            .to_vec();
        assert_eq!(
            by_second_reading(&rules, names).expect("valid rules"),
            Selection {
                with_reading: vec!["aapl".to_owned(), "msft".to_owned()],
                with_years: vec!["kof".to_owned()],
                alone: vec!["walmex".to_owned(), "unknown".to_owned()],
            }
        );
    }
}

//! Maintainer tool that prepares, checks and signs the shared data. It never ships.

use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use fg_core::fact::Statement;
use fg_core::standard::Span;
use fg_data::company::CompanyFolder;
use fg_data::rows::read_facts;
use fg_data::rules::{read_companies, read_rules};
use fg_publish::compare::compare;
use fg_publish::explain::{Explanations, report};
use fg_publish::pack::Published;
use fg_publish::prepare::prepare_company;
use fg_publish::source::Source;
use fg_publish::table::Table;
use fg_updates::catalog::Batch;

const USAGE: &str = "Usage:
  fg-publish prepare <folder from the pipeline> <new folder>
  fg-publish table <folder of the rules> <folder of all companies> <company> <income|balance|cash_flow> <year|quarter|last_twelve_months>
  fg-publish trace <folder of the rules> <folder of all companies> <company> <measure> <fiscal year>
  fg-publish gaps <folder of the rules> <folder of all companies> [company]...
  fg-publish compare <folder of the rules> <folder of all companies> [company]...
  fg-publish pack [--renew] <folder of the rules> <folder of all companies> <published folder> [company]...

Without a company, a command uses all companies of the rules.";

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
        ["prepare", source, target] => {
            let pages = prepare_company(Path::new(source), &CompanyFolder::new(*target))?;
            Ok(format!("{target}: {pages} pages"))
        }
        ["table", rules, companies, company, statement, span] => {
            let statement = Statement::from_name(statement).ok_or(USAGE)?;
            let wanted = match *span {
                "year" => |span| span == Span::Year,
                "quarter" => |span| matches!(span, Span::Quarter(_)),
                "last_twelve_months" => |span| matches!(span, Span::LastTwelveMonths(_)),
                _ => return Err(USAGE.into()),
            };
            let table = Table::read(Path::new(rules), Path::new(companies), company)?;
            Ok(table.statement(statement, wanted))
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
        ["compare", rules, companies, wanted @ ..] => {
            let rules = Path::new(rules);
            let explanations: Explanations = read_rules(&rules.join("differences.toml"))?;
            let mut text = String::new();
            let mut problems = 0;
            for company in chosen(rules, wanted)? {
                let source = Source::read(rules, Path::new(companies), &company)?;
                let reference = read_facts(
                    &Path::new(companies)
                        .join(&company)
                        .join("reference.parquet"),
                )?;
                let one = report(&company, &compare(&source, &reference), &explanations);
                text.push_str(&one.text);
                problems += one.problems;
            }
            if problems > 0 {
                return Err(format!("{text}{problems} problems need a reason or a change").into());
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
        _ => Err(USAGE.into()),
    }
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
    for company in chosen(rules, wanted)? {
        let known = match catalog.companies.get(&company) {
            Some(batches) if !renew => batches.as_slice(),
            _ => &[],
        };
        let outdated = published.outdated(companies, &company, known)?;
        if !outdated.is_empty() {
            println!(
                "{company}: {} published filings have other rows now. Use --renew.",
                outdated.len()
            );
        }
        match published.add(companies, &company, known, number)? {
            Some(batch) => {
                let files: Vec<String> = batch
                    .files
                    .iter()
                    .map(|file| format!("{:.2} MB {}", megabytes(file.size), file.kind.suffix()))
                    .collect();
                println!(
                    "{company}: {} filings in {}, {}",
                    batch.filings.len(),
                    batch.folder(),
                    files.join(", ")
                );
                if renew {
                    catalog.companies.remove(&company);
                }
                catalog.add(&company, batch);
            }
            None => println!("{company}: nothing new"),
        }
    }
    published.write_list(&catalog, rules)?;
    let size: u64 = catalog.companies.values().flatten().map(Batch::size).sum();
    Ok(format!("{:.2} MB in total", megabytes(size)))
}

/// Size for people. It is not exact.
fn megabytes(bytes: u64) -> f64 {
    bytes as f64 / 1e6
}

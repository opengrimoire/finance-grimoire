//! Maintainer tool that prepares, checks and signs the shared data. It never ships.

use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use fg_core::fact::Statement;
use fg_core::standard::Span;
use fg_data::company::CompanyFolder;
use fg_data::rows::read_facts;
use fg_data::rules::read_rules;
use fg_publish::compare::compare;
use fg_publish::explain::{Explanations, report};
use fg_publish::prepare::prepare_company;
use fg_publish::source::Source;
use fg_publish::table::Table;

const USAGE: &str = "Usage:
  fg-publish prepare <folder from the pipeline> <new folder>
  fg-publish table <folder of the rules> <folder of all companies> <company> <income|balance|cash_flow> <year|quarter|last_twelve_months>
  fg-publish trace <folder of the rules> <folder of all companies> <company> <measure> <fiscal year>
  fg-publish gaps <folder of the rules> <folder of all companies> <company>...
  fg-publish compare <folder of the rules> <folder of all companies> <company>...";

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
        ["gaps", rules, companies, wanted @ ..] if !wanted.is_empty() => {
            let mut text = String::new();
            for company in wanted {
                let table = Table::read(Path::new(rules), Path::new(companies), company)?;
                text.push_str(&format!("{company}\n{}\n", table.gaps()));
            }
            Ok(text)
        }
        ["compare", rules, companies, wanted @ ..] if !wanted.is_empty() => {
            let rules = Path::new(rules);
            let explanations: Explanations = read_rules(&rules.join("differences.toml"))?;
            let mut text = String::new();
            let mut problems = 0;
            for company in wanted {
                let source = Source::read(rules, Path::new(companies), company)?;
                let reference =
                    read_facts(&Path::new(companies).join(company).join("reference.parquet"))?;
                let one = report(company, &compare(&source, &reference), &explanations);
                text.push_str(&one.text);
                problems += one.problems;
            }
            if problems > 0 {
                return Err(format!("{text}{problems} problems need a reason or a change").into());
            }
            Ok(text)
        }
        _ => Err(USAGE.into()),
    }
}

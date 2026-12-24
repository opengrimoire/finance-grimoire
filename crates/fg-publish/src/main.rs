//! Maintainer tool that prepares, checks and signs the shared data. It never ships.

use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use fg_core::fact::Statement;
use fg_core::standard::Span;
use fg_data::company::CompanyFolder;
use fg_publish::prepare::prepare_company;
use fg_publish::table::Table;

const USAGE: &str = "Usage:
  fg-publish prepare <folder from the pipeline> <new folder>
  fg-publish table <folder of the rules> <folder of all companies> <company> <income|balance|cash_flow> <year|quarter|last_twelve_months>
  fg-publish gaps <folder of the rules> <folder of all companies> <company>...";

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
        ["gaps", rules, companies, wanted @ ..] if !wanted.is_empty() => {
            let mut text = String::new();
            for company in wanted {
                let table = Table::read(Path::new(rules), Path::new(companies), company)?;
                text.push_str(&format!("{company}\n{}\n", table.gaps()));
            }
            Ok(text)
        }
        _ => Err(USAGE.into()),
    }
}

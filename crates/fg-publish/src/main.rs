//! Maintainer tool that prepares, checks and signs the shared data. It never ships.

use std::path::Path;
use std::process::ExitCode;

use fg_data::company::CompanyFolder;
use fg_publish::prepare::prepare_company;

const USAGE: &str = "Usage: fg-publish prepare <folder from the pipeline> <new folder>";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["prepare", source, target] => {
            match prepare_company(Path::new(source), &CompanyFolder::new(*target)) {
                Ok(pages) => {
                    println!("{target}: {pages} pages");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

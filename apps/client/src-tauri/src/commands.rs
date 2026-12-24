//! Commands that the interface can call. Each one only reads its input and calls a crate.

use std::path::PathBuf;

use fg_core::fact::Statement;
use fg_core::reported::{ReportedStatement, reported_statement};
use fg_data::company::Filing;
use fg_data::library::Library;
use fg_data::rows::{RowError, read_facts, read_lines};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use thiserror::Error;

/// Name of the variable that lets a development build use another folder of data.
#[cfg(debug_assertions)]
const DATA_FOLDER_VARIABLE: &str = "FG_DATA_DIR";

/// Why a command failed. The interface has a text for each kind.
#[derive(Debug, Error, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum CommandError {
    /// There is no such company on the device.
    #[error("the company {0} is not on this device")]
    UnknownCompany(String),
    /// A data file is missing or damaged.
    #[error("the data cannot be read: {0}")]
    Unreadable(String),
}

impl From<RowError> for CommandError {
    fn from(error: RowError) -> Self {
        Self::Unreadable(error.to_string())
    }
}

/// Finds the folder with the companies.
///
/// # Errors
///
/// Fails if the system does not name a folder for the data of apps.
pub fn library_folder(app: &AppHandle) -> tauri::Result<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(folder) = std::env::var_os(DATA_FOLDER_VARIABLE) {
        return Ok(PathBuf::from(folder));
    }
    Ok(app.path().app_local_data_dir()?.join("companies"))
}

/// Lists the companies on the device.
#[tauri::command(async)]
pub fn companies(library: State<'_, Library>) -> Result<Vec<String>, CommandError> {
    library
        .companies()
        .map_err(|error| CommandError::Unreadable(error.to_string()))
}

/// Lists the filings of a company, with the newest first.
#[tauri::command(async)]
pub fn filings(library: State<'_, Library>, company: String) -> Result<Vec<Filing>, CommandError> {
    read_filings(&library, &company)
}

/// Returns a statement of each filing as the company wrote it, with the newest first.
#[tauri::command(async)]
pub fn reported_statements(
    library: State<'_, Library>,
    company: String,
    statement: Statement,
) -> Result<Vec<ReportedStatement>, CommandError> {
    read_statements(&library, &company, statement)
}

fn read_filings(library: &Library, company: &str) -> Result<Vec<Filing>, CommandError> {
    let folder = library
        .company(company)
        .ok_or_else(|| CommandError::UnknownCompany(company.to_owned()))?;
    folder
        .read_filings()
        .map_err(|error| CommandError::Unreadable(error.to_string()))
}

fn read_statements(
    library: &Library,
    company: &str,
    statement: Statement,
) -> Result<Vec<ReportedStatement>, CommandError> {
    let filings = read_filings(library, company)?;
    let folder = library
        .company(company)
        .ok_or_else(|| CommandError::UnknownCompany(company.to_owned()))?;
    let facts = read_facts(&folder.facts())?;
    let lines = read_lines(&folder.lines())?;
    Ok(filings
        .iter()
        .filter_map(|filing| reported_statement(&facts, &lines, &filing.accession, statement))
        .collect())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use fg_core::fact::PlaceKind;
    use fg_core::figure::Figure;

    use super::*;

    /// Set it to write the answers again after a wanted change.
    const UPDATE_VARIABLE: &str = "UPDATE_FIXTURES";

    fn fixtures() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures")
    }

    fn library() -> Library {
        Library::new(fixtures().join("companies"))
    }

    /// The interface is tested with these answers, so they must be what the commands return.
    #[test]
    fn the_recorded_answers_are_current() {
        let library = library();
        let mut answers = vec![
            (
                "companies".to_owned(),
                serde_json::to_string(&library.companies().expect("companies")),
            ),
            (
                "aapl/filings".to_owned(),
                serde_json::to_string(&read_filings(&library, "aapl").expect("filings")),
            ),
        ];
        for statement in Statement::ALL {
            let shown = read_statements(&library, "aapl", statement).expect("a statement");
            answers.push((
                format!("aapl/{}", statement.name()),
                serde_json::to_string(&shown),
            ));
        }
        for (name, answer) in answers {
            let path = fixtures().join("answers").join(format!("{name}.json"));
            let answer = answer.expect("JSON") + "\n";
            if std::env::var_os(UPDATE_VARIABLE).is_some() {
                fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
                fs::write(&path, &answer).expect("the answer is written");
            }
            let recorded = fs::read_to_string(&path).expect("a recorded answer");
            assert!(
                recorded == answer,
                "{name} changed. Set {UPDATE_VARIABLE}=1 to record it again."
            );
        }
    }

    #[test]
    fn a_number_that_can_be_marked_exists_in_its_page() {
        let library = library();
        let folder = library.company("aapl").expect("a company");
        let mut marked = 0;
        for statement in Statement::ALL {
            let shown = read_statements(&library, "aapl", statement).expect("a statement");
            for figure in shown
                .into_iter()
                .flat_map(|one| one.rows)
                .flat_map(|row| row.figures)
            {
                let Figure::Reported { source, .. } = figure else {
                    continue;
                };
                let place = source.place;
                let page = folder
                    .read_page(&place.accession, &place.document)
                    .expect("a page");
                let Some(anchor) = place.anchor else {
                    assert_eq!(place.kind, PlaceKind::Statement);
                    continue;
                };
                let mark = format!("id=\"{anchor}\"");
                assert!(String::from_utf8_lossy(&page).contains(&mark), "{anchor}");
                marked += 1;
            }
        }
        assert!(marked > 400, "{marked}");
    }

    /// Apple shows this line without a number. Every other empty place would be a lost number.
    #[test]
    fn only_a_line_without_numbers_is_empty() {
        let library = library();
        for statement in Statement::ALL {
            for shown in read_statements(&library, "aapl", statement).expect("a statement") {
                assert!(!shown.periods.is_empty() && shown.periods.len() <= 3);
                for row in shown.rows {
                    let empty = row
                        .figures
                        .iter()
                        .any(|figure| matches!(figure, Figure::Missing { .. }));
                    assert!(
                        !empty || row.label == "Commitments and contingencies",
                        "{} {}",
                        shown.filing.accession,
                        row.label
                    );
                }
            }
        }
    }

    #[test]
    fn an_unknown_company_has_a_clear_error() {
        for company in ["none", "../aapl"] {
            let error = read_filings(&library(), company).expect_err("no such company");
            assert!(!error.to_string().is_empty());
        }
        let error = read_filings(&library(), "../aapl").expect_err("no such company");
        assert_eq!(
            serde_json::to_string(&error).expect("JSON"),
            r#"{"kind":"unknown_company","detail":"../aapl"}"#
        );
    }
}

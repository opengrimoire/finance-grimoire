//! Makes the files of one company as the app has them on the device.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use fg_core::fact::{Fact, PlaceKind};
use fg_data::company::{CompanyFolder, Filing};
use fg_data::files::write_atomically;
use fg_data::rows::{RowError, read_facts};
use serde::Deserialize;
use thiserror::Error;

use crate::check::{fits, shown_digits};
use crate::page::{PageError, clean_page};

/// Level of zstd. The pages are compressed once and read many times.
const COMPRESSION: i32 = 19;

/// Why the files of a company could not be prepared.
#[derive(Debug, Error)]
pub enum PrepareError {
    /// A file cannot be read or written.
    #[error("{path}: {source}")]
    File {
        /// The file.
        path: PathBuf,
        /// What happened.
        source: io::Error,
    },
    /// The list of filings has another shape than expected.
    #[error("the list of filings is not valid: {0}")]
    Filings(#[from] serde_json::Error),
    /// The facts cannot be read.
    #[error("the facts are not valid: {0}")]
    Facts(#[from] RowError),
    /// A name in the list could lead outside the folder.
    #[error("the name of the document {0} is not valid")]
    Name(String),
    /// A page cannot show one of its numbers.
    #[error("{accession}/{document}: {source}")]
    Page {
        /// The filing.
        accession: String,
        /// The document.
        document: String,
        /// What happened.
        source: PageError,
    },
    /// The page shows another number at the place of a fact.
    #[error("{page}: {number}, but the page shows {shown}")]
    OtherNumber {
        /// The filing and the document.
        page: String,
        /// The place, the name of the number and its value.
        number: String,
        /// Digits at the place.
        shown: String,
    },
    /// Some facts name a document that the filings do not have.
    #[error("facts point at {0}, which is not in the list of filings")]
    UnknownDocument(String),
}

/// An entry of the list that the pipeline writes.
#[derive(Deserialize)]
struct SourceFiling {
    /// Folder of the original files on the maintainer machine. It is not published.
    folder: PathBuf,
    #[serde(flatten)]
    filing: Filing,
}

/// Prepares one company and returns how many pages it has.
///
/// `source` is a folder that the pipeline wrote. `target` is created or updated.
///
/// # Errors
///
/// Fails if a file is missing, if any known place is not in its page exactly once, or if the page shows
/// another number there.
pub fn prepare_company(source: &Path, target: &CompanyFolder) -> Result<usize, PrepareError> {
    let source = CompanyFolder::new(source);
    let filings: Vec<SourceFiling> = serde_json::from_slice(&read(&source.filings())?)?;
    let mut facts: BTreeMap<(String, String), Vec<Fact>> = BTreeMap::new();
    for fact in read_facts(&source.facts())? {
        let page = (fact.place.accession.clone(), fact.place.document.clone());
        facts.entry(page).or_default().push(fact);
    }
    let mut pages = 0;
    for SourceFiling { folder, filing } in &filings {
        for document in &filing.documents {
            let key = (filing.accession.clone(), document.name.clone());
            let shown = facts.remove(&key).unwrap_or_default();
            let anchors = shown
                .iter()
                .filter_map(|fact| fact.place.anchor.clone())
                .collect();
            let path = target
                .page(&filing.accession, &document.name)
                .map_err(|_| PrepareError::Name(document.name.clone()))?;
            let original = read(&folder.join(&document.name))?;
            let page = clean_page(&original, &anchors).map_err(|source| PrepareError::Page {
                accession: key.0,
                document: key.1,
                source,
            })?;
            check_numbers(&page, &shown)?;
            let packed = zstd::encode_all(page.as_bytes(), COMPRESSION).map_err(|source| {
                PrepareError::File {
                    path: path.clone(),
                    source,
                }
            })?;
            write(&path, &packed)?;
            pages += 1;
        }
    }
    if let Some((accession, document)) = facts.into_keys().next() {
        return Err(PrepareError::UnknownDocument(format!(
            "{accession}/{document}"
        )));
    }
    let filings: Vec<Filing> = filings.into_iter().map(|entry| entry.filing).collect();
    write(&target.filings(), &serde_json::to_vec(&filings)?)?;
    write(&target.lines(), &read(&source.lines())?)?;
    write(&target.facts(), &read(&source.facts())?)?;
    Ok(pages)
}

/// Compares every number that has its own cell with the text of the page.
fn check_numbers(page: &str, facts: &[Fact]) -> Result<(), PrepareError> {
    let shown = shown_digits(page);
    for fact in facts {
        let (Some(value), Some(anchor)) = (fact.value, &fact.place.anchor) else {
            continue;
        };
        let digits = shown.get(anchor.as_str()).map_or("", String::as_str);
        if fact.place.kind != PlaceKind::Statement && !fits(value, digits) {
            return Err(PrepareError::OtherNumber {
                page: format!("{}/{}", fact.place.accession, fact.place.document),
                number: format!("{} at {anchor} is {value}", fact.tag),
                shown: digits.to_owned(),
            });
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>, PrepareError> {
    std::fs::read(path).map_err(|source| PrepareError::File {
        path: path.to_owned(),
        source,
    })
}

fn write(path: &Path, content: &[u8]) -> Result<(), PrepareError> {
    write_atomically(path, content).map_err(|source| PrepareError::File {
        path: path.to_owned(),
        source,
    })
}

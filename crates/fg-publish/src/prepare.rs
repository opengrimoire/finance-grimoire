//! Makes the files of one company as the app has them on the device.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use fg_data::company::{CompanyFolder, Filing};
use fg_data::rows::{RowError, read_facts};
use serde::Deserialize;
use thiserror::Error;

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
/// Fails if a file is missing, or if any known place is not in its page exactly once.
pub fn prepare_company(source: &Path, target: &CompanyFolder) -> Result<usize, PrepareError> {
    let source = CompanyFolder::new(source);
    let filings: Vec<SourceFiling> = serde_json::from_slice(&read(&source.filings())?)?;
    let mut anchors: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for fact in read_facts(&source.facts())? {
        let page = anchors
            .entry((fact.place.accession, fact.place.document))
            .or_default();
        page.extend(fact.place.anchor);
    }
    let mut pages = 0;
    for SourceFiling { folder, filing } in &filings {
        for document in &filing.documents {
            let key = (filing.accession.clone(), document.name.clone());
            let wanted = anchors.remove(&key).unwrap_or_default();
            let path = target
                .page(&filing.accession, &document.name)
                .map_err(|_| PrepareError::Name(document.name.clone()))?;
            let original = read(&folder.join(&document.name))?;
            let page = clean_page(&original, &wanted).map_err(|source| PrepareError::Page {
                accession: key.0,
                document: key.1,
                source,
            })?;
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
    if let Some((accession, document)) = anchors.into_keys().next() {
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

fn read(path: &Path) -> Result<Vec<u8>, PrepareError> {
    std::fs::read(path).map_err(|source| PrepareError::File {
        path: path.to_owned(),
        source,
    })
}

fn write(path: &Path, content: &[u8]) -> Result<(), PrepareError> {
    let fail = |source| PrepareError::File {
        path: path.to_owned(),
        source,
    };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(fail)?;
    }
    std::fs::write(path, content).map_err(fail)
}

//! Makes the files of one company as the app has them on the device.

use std::collections::BTreeMap;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{io, thread};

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
#[derive(Debug, Deserialize)]
pub(crate) struct SourceFiling {
    /// Folder of the original files on the maintainer machine. It is not published.
    folder: PathBuf,
    /// The filing.
    #[serde(flatten)]
    pub filing: Filing,
}

/// A page that is ready to be stored.
pub(crate) struct PackedPage {
    /// The filing.
    pub accession: String,
    /// The document.
    pub document: String,
    /// The compressed page.
    pub content: Vec<u8>,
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
    let filings = source_filings(&source)?;
    let pages = make_pages(
        &filings.iter().collect::<Vec<_>>(),
        read_facts(&source.facts())?,
    )?;
    for page in &pages {
        let path = target
            .page(&page.accession, &page.document)
            .map_err(|_| PrepareError::Name(page.document.clone()))?;
        write(&path, &page.content)?;
    }
    let filings: Vec<Filing> = filings.into_iter().map(|entry| entry.filing).collect();
    write(&target.filings(), &serde_json::to_vec(&filings)?)?;
    write(&target.lines(), &read(&source.lines())?)?;
    write(&target.facts(), &read(&source.facts())?)?;
    Ok(pages.len())
}

/// Reads the list of filings that the pipeline wrote, oldest first.
pub(crate) fn source_filings(source: &CompanyFolder) -> Result<Vec<SourceFiling>, PrepareError> {
    let mut filings: Vec<SourceFiling> = serde_json::from_slice(&read(&source.filings())?)?;
    filings.sort_by(|one, other| {
        let order = |entry: &SourceFiling| (entry.filing.filed, entry.filing.accession.clone());
        order(one).cmp(&order(other))
    });
    Ok(filings)
}

/// Makes the pages of some filings, in their order. The facts tell which places the pages need.
///
/// # Errors
///
/// Fails like [`prepare_company`], and if a fact points at a document of another filing.
pub(crate) fn make_pages(
    filings: &[&SourceFiling],
    facts: Vec<Fact>,
) -> Result<Vec<PackedPage>, PrepareError> {
    let mut by_page: BTreeMap<(String, String), Vec<Fact>> = BTreeMap::new();
    for fact in facts {
        let page = (fact.place.accession.clone(), fact.place.document.clone());
        by_page.entry(page).or_default().push(fact);
    }
    let mut waiting = Vec::new();
    for source in filings {
        for document in &source.filing.documents {
            let key = (source.filing.accession.clone(), document.name.clone());
            let facts = by_page.remove(&key).unwrap_or_default();
            waiting.push((source.folder.join(&document.name), key, facts));
        }
    }
    if let Some((accession, document)) = by_page.into_keys().next() {
        return Err(PrepareError::UnknownDocument(format!(
            "{accession}/{document}"
        )));
    }
    in_parallel(&waiting, |(path, (accession, document), facts)| {
        Ok(PackedPage {
            accession: accession.clone(),
            document: document.clone(),
            content: make_page(path, accession, document, facts)?,
        })
    })
}

fn make_page(
    path: &Path,
    accession: &str,
    document: &str,
    facts: &[Fact],
) -> Result<Vec<u8>, PrepareError> {
    let anchors = facts
        .iter()
        .filter_map(|fact| fact.place.anchor.clone())
        .collect();
    let page = clean_page(&read(path)?, &anchors).map_err(|source| PrepareError::Page {
        accession: accession.to_owned(),
        document: document.to_owned(),
        source,
    })?;
    check_numbers(&page, facts)?;
    zstd::encode_all(page.as_bytes(), COMPRESSION).map_err(|source| PrepareError::File {
        path: path.to_owned(),
        source,
    })
}

/// Runs a job for each item on some threads, and keeps the order. Stops at the first error.
fn in_parallel<T: Sync, R: Send, E: Send>(
    items: &[T],
    job: impl Fn(&T) -> Result<R, E> + Sync,
) -> Result<Vec<R>, E> {
    // A large page needs much memory, so half of the processors must be enough.
    let workers = thread::available_parallelism().map_or(1, |count| count.get().div_ceil(2));
    let next = AtomicUsize::new(0);
    let done = thread::scope(|scope| {
        let workers: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let position = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(position) else {
                            return Ok(done);
                        };
                        let result = job(item).inspect_err(|_| {
                            next.store(items.len(), Ordering::Relaxed);
                        });
                        done.push((position, result?));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().unwrap_or_else(|panic| resume_unwind(panic)))
            .collect::<Result<Vec<_>, E>>()
    })?;
    let mut done: Vec<(usize, R)> = done.into_iter().flatten().collect();
    done.sort_by_key(|(position, _)| *position);
    Ok(done.into_iter().map(|(_, result)| result).collect())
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

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, PrepareError> {
    std::fs::read(path).map_err(|source| PrepareError::File {
        path: path.to_owned(),
        source,
    })
}

pub(crate) fn write(path: &Path, content: &[u8]) -> Result<(), PrepareError> {
    write_atomically(path, content).map_err(|source| PrepareError::File {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parallel_job_keeps_the_order_and_gives_the_error() {
        let items: Vec<usize> = (0..100).collect();
        let double = in_parallel(&items, |item| Ok::<_, ()>(item * 2)).expect("no error");
        assert_eq!(double, (0..200).step_by(2).collect::<Vec<_>>());
        let failed = in_parallel(&items, |item| if *item == 40 { Err(40) } else { Ok(()) });
        assert_eq!(failed, Err(40));
    }
}

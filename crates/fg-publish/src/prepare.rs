//! Makes the pages of a company from what the pipeline wrote.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{io, thread};

use fg_core::fact::{Fact, PlaceKind};
use fg_core::market::Price;
use fg_data::company::Filing;
use fg_data::files::write_atomically;
use fg_data::rows::{RowError, read_prices};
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
    /// A filing whose documents become pages has no folder.
    #[error("the list of filings does not say where the documents of {0} are")]
    NoFolder(String),
}

/// Files of one company, as the pipeline wrote them or as they came from Scriptorium.
#[derive(Clone, Debug)]
pub struct SourceFolder(PathBuf);

impl SourceFolder {
    /// Names the folder of a company inside the folder of all companies.
    #[must_use]
    pub fn new(companies: &Path, company: &str) -> Self {
        Self(companies.join(company))
    }

    /// Returns the file with all facts.
    #[must_use]
    pub fn facts(&self) -> PathBuf {
        self.0.join("facts.parquet")
    }

    /// Returns the file with the lines of each statement.
    #[must_use]
    pub fn lines(&self) -> PathBuf {
        self.0.join("lines.parquet")
    }

    /// Returns the file with the prices. A company without a source of prices has no such file.
    #[must_use]
    pub fn prices(&self) -> PathBuf {
        self.0.join("prices.parquet")
    }

    /// Returns the file with the list of filings.
    #[must_use]
    pub fn list(&self) -> PathBuf {
        self.0.join("filings.json")
    }

    /// Returns the file with the numbers that the SEC read from the same filings. Only a company of the SEC
    /// has it, and it is never published.
    #[must_use]
    pub fn reference(&self) -> PathBuf {
        self.0.join("reference.parquet")
    }

    /// Returns the file with the numbers that another reader published for the reports of the company. Only a
    /// company with such a reader has it, and it is never published.
    #[must_use]
    pub fn second_reading(&self) -> PathBuf {
        self.0.join("second-reading.parquet")
    }

    /// Returns the file with what funds told the SEC about the shares of the company. Scriptorium writes it
    /// for a company whose shares funds report, and it is never published: the prices come from it.
    #[must_use]
    pub fn fund_holdings(&self) -> PathBuf {
        self.0.join("fund-holdings.parquet")
    }

    /// Reads the prices. A company without the file has none.
    ///
    /// # Errors
    ///
    /// Fails if the file is there and cannot be read.
    pub fn read_prices(&self) -> Result<Vec<Price>, RowError> {
        let path = self.prices();
        if path.try_exists()? {
            read_prices(&path)
        } else {
            Ok(Vec::new())
        }
    }

    /// Reads the list of filings, oldest first.
    pub(crate) fn filings(&self) -> Result<Vec<SourceFiling>, PrepareError> {
        let text = read(&self.list())?;
        let mut filings: Vec<SourceFiling> = serde_json::from_slice(&text)?;
        filings.sort_by(|one, other| {
            let order = |entry: &SourceFiling| (entry.filing.filed, entry.filing.accession.clone());
            order(one).cmp(&order(other))
        });
        Ok(filings)
    }
}

/// An entry of the list of filings of a company.
#[derive(Debug, Deserialize)]
pub(crate) struct SourceFiling {
    /// Folder of the original files on the maintainer machine. It is not published. Only a source whose
    /// documents become pages needs it.
    #[serde(default)]
    folder: Option<PathBuf>,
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

/// Makes the pages of some filings, in their order. The facts tell which places the pages need. A filing of
/// a source without pages gets none, and its facts are not looked for.
///
/// # Errors
///
/// Fails if any known place is not in its page exactly once, if the page shows another number there, or if a
/// fact points at a document of another filing, or if the list does not say where the documents are.
pub(crate) fn make_pages(
    filings: &[&SourceFiling],
    facts: Vec<Fact>,
) -> Result<Vec<PackedPage>, PrepareError> {
    let mut by_page: BTreeMap<(String, String), Vec<Fact>> = BTreeMap::new();
    let without_pages: BTreeSet<&str> = filings
        .iter()
        .filter(|source| !source.filing.source.has_pages())
        .map(|source| source.filing.accession.as_str())
        .collect();
    for fact in facts {
        if without_pages.contains(fact.place.accession.as_str()) {
            continue;
        }
        let page = (fact.place.accession.clone(), fact.place.document.clone());
        by_page.entry(page).or_default().push(fact);
    }
    let mut waiting = Vec::new();
    for source in filings {
        if !source.filing.source.has_pages() {
            continue;
        }
        let folder = source
            .folder
            .as_ref()
            .ok_or_else(|| PrepareError::NoFolder(source.filing.accession.clone()))?;
        for document in &source.filing.documents {
            let key = (source.filing.accession.clone(), document.name.clone());
            let facts = by_page.remove(&key).unwrap_or_default();
            waiting.push((folder.join(&document.name), key, facts));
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

/// Removes a file that no longer stands for anything. A file that does not exist is no error.
pub(crate) fn remove(path: &Path) -> Result<(), PrepareError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(PrepareError::File {
            path: path.to_owned(),
            source,
        }),
    }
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

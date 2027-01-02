//! Files that were published together for one company. The catalog and the device describe them alike.

use std::collections::BTreeSet;
use std::fs::File;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

use crate::company::{Filing, is_file_name};
use crate::hash::sha256_of;

/// Form of the files of a batch. An app does not read files with a higher number.
pub const SCHEMA_VERSION: u32 = 4;

const HASH_LENGTH: usize = 64;

/// Why a batch cannot be used.
#[derive(Debug, PartialEq, Eq, Error)]
pub enum BatchError {
    /// A name could lead outside its folder, or a hash or an address is not valid.
    #[error("the name, hash or address {0:?} is not valid")]
    Text(String),
    /// A file is missing, or something is there twice.
    #[error("batch {0} is not complete")]
    Incomplete(u32),
}

/// What a file has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    /// Numbers and texts, in Parquet.
    Facts,
    /// Lines of the statements, in Parquet.
    Lines,
    /// Compressed pages of the filings, in a `tar`.
    Pages,
    /// Closing prices of the shares, in Parquet. The newest file has all days, so older ones do not count.
    Prices,
}

impl FileKind {
    /// Every kind.
    pub const ALL: [Self; 4] = [Self::Facts, Self::Lines, Self::Pages, Self::Prices];
    /// The kinds that a batch with these filings has. Only a source with pages gives the file of pages.
    #[must_use]
    pub fn of_filings<'a>(filings: impl IntoIterator<Item = &'a Filing>) -> Vec<Self> {
        let mut kinds = vec![Self::Facts, Self::Lines];
        if filings.into_iter().any(|filing| filing.source.has_pages()) {
            kinds.push(Self::Pages);
        }
        kinds
    }

    /// Returns the end of the file name.
    #[must_use]
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Facts => "facts.parquet",
            Self::Lines => "lines.parquet",
            Self::Pages => "pages.tar",
            Self::Prices => "prices.parquet",
        }
    }
}

/// A published file. It never changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataFile {
    /// What it has.
    pub kind: FileKind,
    /// Its name, which no other file has.
    pub name: String,
    /// Size in bytes.
    pub size: u64,
    /// SHA-256 as lowercase hexadecimal digits.
    pub sha256: String,
}

impl DataFile {
    /// Tells whether a file on the device is the one that was signed. A file that is not there is not.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read.
    pub fn is_at(&self, path: &Path) -> io::Result<bool> {
        let content = match File::open(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            content => content?,
        };
        Ok(content.metadata()?.len() == self.size && sha256_of(content)? == self.sha256)
    }
}

/// Files that were published together for one company.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    /// Number of the publication. All companies of one publication share it.
    pub number: u32,
    /// Form of the files.
    pub schema: u32,
    /// The files.
    pub files: Vec<DataFile>,
    /// The filings that they have, oldest first. A batch can also have only new prices.
    pub filings: Vec<Filing>,
}

impl Batch {
    /// Returns the name of the folder, or of the release, that has the files.
    #[must_use]
    pub fn folder(&self) -> String {
        batch_folder(self.number)
    }

    /// Checks every name, hash and address, and that each kind of file and each page is there once.
    ///
    /// # Errors
    ///
    /// Fails if the batch is not safe or not complete.
    pub fn check(&self) -> Result<(), BatchError> {
        for file in &self.files {
            expect(is_file_name(&file.name), &file.name)?;
            expect(is_hash(&file.sha256), &file.sha256)?;
        }
        for filing in &self.filings {
            expect(filing.is_named_by_its_source(), &filing.accession)?;
            for document in &filing.documents {
                expect(is_file_name(&document.name), &document.name)?;
                expect(is_hash(&document.sha256), &document.sha256)?;
                expect(is_web_address(&document.url), &document.url)?;
            }
        }
        if self.is_complete() {
            Ok(())
        } else {
            Err(BatchError::Incomplete(self.number))
        }
    }

    fn is_complete(&self) -> bool {
        let needed = if self.filings.is_empty() {
            vec![FileKind::Prices]
        } else {
            FileKind::of_filings(&self.filings)
        };
        let kinds: BTreeSet<FileKind> = self.files.iter().map(|file| file.kind).collect();
        let pages = self.page_names();
        let distinct: BTreeSet<String> =
            pages.iter().map(|name| name.to_ascii_lowercase()).collect();
        let mut others = kinds
            .iter()
            .filter(|kind| !needed.contains(kind) && **kind != FileKind::Prices);
        self.schema > 0
            && needed.iter().all(|kind| kinds.contains(kind))
            && others.next().is_none()
            && kinds.len() == self.files.len()
            && distinct.len() == pages.len()
    }

    /// Tells whether the batch has prices and no filing.
    #[must_use]
    pub fn is_only_prices(&self) -> bool {
        self.filings.is_empty()
    }

    /// Returns the file of one kind, if the batch has it.
    #[must_use]
    pub fn file(&self, kind: FileKind) -> Option<&DataFile> {
        self.files.iter().find(|file| file.kind == kind)
    }

    /// Returns the size of all files in bytes.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// Lists the names that the file with the pages has, in order.
    #[must_use]
    pub fn page_names(&self) -> Vec<String> {
        self.filings
            .iter()
            .filter(|filing| filing.source.has_pages())
            .flat_map(|filing| {
                filing
                    .documents
                    .iter()
                    .map(|document| page_name(&filing.accession, &document.name))
            })
            .collect()
    }
}

/// Returns the name of the folder of a batch.
#[must_use]
pub fn batch_folder(number: u32) -> String {
    format!("batch-{number}")
}

/// Returns the name of a published file.
#[must_use]
pub fn file_name(company: &str, number: u32, kind: FileKind) -> String {
    format!("{company}-{number}-{}", kind.suffix())
}

/// Tells whether a name is the one of a published file of a company.
#[must_use]
pub fn is_file_of(company: &str, name: &str) -> bool {
    let number = name
        .strip_prefix(company)
        .and_then(|rest| rest.strip_prefix('-')?.split('-').next()?.parse().ok());
    number.is_some_and(|number| {
        FileKind::ALL
            .iter()
            .any(|kind| file_name(company, number, *kind) == name)
    })
}

/// Returns the number of a batch from the name of its folder.
#[must_use]
pub fn folder_number(folder: &str) -> Option<u32> {
    let number = folder.strip_prefix("batch-")?.parse().ok()?;
    (batch_folder(number) == folder).then_some(number)
}

/// Returns the name of a compressed page inside the file with the pages.
#[must_use]
pub fn page_name(accession: &str, document: &str) -> String {
    format!("{accession}/{document}.zst")
}

fn expect(valid: bool, text: &str) -> Result<(), BatchError> {
    if valid {
        Ok(())
    } else {
        Err(BatchError::Text(text.to_owned()))
    }
}

/// Tells whether a text is the plain address of a public page.
fn is_web_address(text: &str) -> bool {
    Url::parse(text).is_ok_and(|url| {
        url.scheme() == "https"
            && url.domain().is_some()
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

fn is_hash(text: &str) -> bool {
    text.len() == HASH_LENGTH
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_published_names_belong_to_a_company() {
        for kind in FileKind::ALL {
            assert!(is_file_of("brk-b", &file_name("brk-b", 12, kind)));
        }
        for name in [
            "aapl-1-facts.parquet",
            "brk-b-01-facts.parquet",
            "brk-b-1-notes.txt",
            "brk-b-facts.parquet",
            "facts.parquet",
        ] {
            assert!(!is_file_of("brk-b", name), "{name}");
        }
    }
}

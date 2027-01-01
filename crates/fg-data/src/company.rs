//! One company on the device. Its folder has the published files as they are, and `installed.json`.
//!
//! The list in `installed.json` is written last and in one step, so a company is there completely or not at
//! all.

use std::path::{Path, PathBuf};
use std::{fs, io};

pub use fg_core::fact::Source;
use fg_core::fact::{Fact, Line};
use fg_core::market::Price;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::batch::{Batch, BatchError, DataFile, FileKind, SCHEMA_VERSION, page_name};
use crate::files::{is_device, write_atomically};
use crate::pages::{PageError, read_page};
use crate::rows::{RowError, read_facts, read_lines, read_prices};

/// Form of `installed.json`. An app does not read a file with a higher number.
const INSTALLED_VERSION: u32 = 2;
const INSTALLED: &str = "installed.json";

/// Why a company cannot be opened.
#[derive(Debug, Error)]
pub enum CompanyError {
    /// The company is not on the device.
    #[error("the company {0} is not on this device")]
    Missing(String),
    /// A newer app wrote the files.
    #[error("the data needs a newer version of the app")]
    Newer,
    /// The list of files cannot be read or written.
    #[error("the list of files cannot be read or written: {0}")]
    File(#[from] io::Error),
    /// The list of files has another shape than expected.
    #[error("the list of files is damaged: {0}")]
    Json(#[from] serde_json::Error),
    /// The list names something that is not safe or not complete.
    #[error("the list of files is damaged: {0}")]
    Batch(#[from] BatchError),
}

/// A document of a filing that the app can show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    /// Name of the file at the SEC.
    pub name: String,
    /// Type that the filing gives, for example `10-K` or `EX-13`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Address of the original at the SEC.
    pub url: String,
    /// Hash of the original.
    pub sha256: String,
    /// Size of the original in bytes.
    pub size: u64,
}

/// A filing with the documents that the app can show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filing {
    /// Where it was published. A list from before the second source has only filings of the SEC.
    #[serde(default)]
    pub source: Source,
    /// Identifier of the filer at the SEC. A filing of another source has none.
    #[serde(default)]
    pub cik: Option<i64>,
    /// Identifier of the filing.
    pub accession: String,
    /// For example `10-K`.
    pub form: String,
    /// Day on which it became public.
    pub filed: jiff::civil::Date,
    /// Last day of the period that it reports.
    pub period: jiff::civil::Date,
    /// The main document comes first.
    pub documents: Vec<Document>,
}

impl Filing {
    /// Tells whether the filing has the identifiers that its source gives. The SEC also numbers the filer.
    #[must_use]
    pub fn is_named_by_its_source(&self) -> bool {
        self.source.names_filing(&self.accession)
            && (self.source != Source::Sec || self.cik.is_some())
    }
}

/// Content of `installed.json`.
#[derive(Debug, Serialize, Deserialize)]
struct Installed {
    version: u32,
    batches: Vec<Batch>,
}

/// Only the version, which never changes its place.
#[derive(Deserialize)]
struct Version {
    version: u32,
}

/// A company that is completely on the device.
#[derive(Clone, Debug)]
pub struct Company {
    folder: PathBuf,
    batches: Vec<Batch>,
}

impl Company {
    /// Opens a company. Returns nothing if it is not on the device, also when a download is not complete.
    ///
    /// # Errors
    ///
    /// Fails if the list of files is damaged, or if it comes from a newer app.
    pub fn open(folder: impl Into<PathBuf>) -> Result<Option<Self>, CompanyError> {
        let folder = folder.into();
        let text = match fs::read(folder.join(INSTALLED)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let Version { version } = serde_json::from_slice(&text)?;
        if version > INSTALLED_VERSION {
            return Err(CompanyError::Newer);
        }
        let Installed { batches, .. } = serde_json::from_slice(&text)?;
        for batch in &batches {
            batch.check()?;
            if batch.schema > SCHEMA_VERSION {
                return Err(CompanyError::Newer);
            }
        }
        Ok(Some(Self { folder, batches }))
    }

    /// Makes a company visible, after all its files are in the folder and verified.
    ///
    /// # Errors
    ///
    /// Fails if a batch is not right or the list cannot be written.
    pub fn install(folder: impl Into<PathBuf>, batches: Vec<Batch>) -> Result<Self, CompanyError> {
        let folder = folder.into();
        for batch in &batches {
            batch.check()?;
        }
        let installed = Installed {
            version: INSTALLED_VERSION,
            batches,
        };
        write_atomically(&folder.join(INSTALLED), &serde_json::to_vec(&installed)?)?;
        Ok(Self {
            folder,
            batches: installed.batches,
        })
    }

    /// Hides a company, before its files go. Nothing happens if it is not there.
    ///
    /// # Errors
    ///
    /// Fails if the list of files cannot be removed.
    pub fn uninstall(folder: &Path) -> io::Result<()> {
        match fs::remove_file(folder.join(INSTALLED)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Tells whether a name belongs to the list of files, also while the app writes it.
    #[must_use]
    pub fn is_list_of_files(name: &str) -> bool {
        name.strip_prefix(INSTALLED)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    }

    /// Returns the batches, oldest first.
    #[must_use]
    pub fn batches(&self) -> &[Batch] {
        &self.batches
    }

    /// Returns the place of a file.
    #[must_use]
    pub fn path(&self, file: &DataFile) -> PathBuf {
        self.folder.join(&file.name)
    }

    /// Tells whether the files of a kind are the ones that were installed.
    ///
    /// # Errors
    ///
    /// Fails if a file cannot be read.
    pub fn is_right(&self, kind: FileKind) -> io::Result<bool> {
        for file in self.batches.iter().filter_map(|batch| batch.file(kind)) {
            if !file.is_at(&self.path(file))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Lists the filings, with the newest first.
    #[must_use]
    pub fn filings(&self) -> Vec<&Filing> {
        let mut filings: Vec<&Filing> = self.batches.iter().flat_map(|one| &one.filings).collect();
        filings.sort_by(|a, b| (b.filed, &b.accession).cmp(&(a.filed, &a.accession)));
        filings
    }

    /// Reads the facts of all filings.
    ///
    /// # Errors
    ///
    /// Fails if a file is missing or damaged.
    pub fn facts(&self) -> Result<Vec<Fact>, RowError> {
        self.rows(FileKind::Facts, read_facts)
    }

    /// Reads the lines of all statements.
    ///
    /// # Errors
    ///
    /// Fails if a file is missing or damaged.
    pub fn lines(&self) -> Result<Vec<Line>, RowError> {
        self.rows(FileKind::Lines, read_lines)
    }

    /// Reads the closing prices. Only the newest file counts, because it has all days. A company from before
    /// the prices has none.
    ///
    /// # Errors
    ///
    /// Fails if the file is missing or damaged.
    pub fn prices(&self) -> Result<Vec<Price>, RowError> {
        let newest = self.batches.iter().rev();
        let mut files = newest.filter_map(|batch| batch.file(FileKind::Prices));
        files
            .next()
            .map_or_else(|| Ok(Vec::new()), |file| read_prices(&self.path(file)))
    }

    fn rows<T>(
        &self,
        kind: FileKind,
        read: impl Fn(&Path) -> Result<Vec<T>, RowError>,
    ) -> Result<Vec<T>, RowError> {
        let mut rows = Vec::new();
        for file in self.batches.iter().filter_map(|batch| batch.file(kind)) {
            rows.extend(read(&self.path(file))?);
        }
        Ok(rows)
    }

    /// Reads the page of a document. The names can come from a web address.
    ///
    /// # Errors
    ///
    /// Fails if the company has no such document, or if its page is damaged or too large.
    pub fn read_page(&self, accession: &str, document: &str) -> Result<String, PageError> {
        read_page(
            &self.page_file(accession, document)?,
            &page_name(accession, document),
        )
    }

    /// Returns the file that has the page of a document. A published file never changes, so the path also
    /// tells whether a page that was read before is still the right one.
    ///
    /// # Errors
    ///
    /// Fails if the company has no such document, or if the source of the filing gives no pages.
    pub fn page_file(&self, accession: &str, document: &str) -> Result<PathBuf, PageError> {
        let (batch, filing) = self
            .batches
            .iter()
            .find_map(|batch| {
                let filing = batch.filings.iter().find(|filing| {
                    filing.accession == accession
                        && filing.documents.iter().any(|one| one.name == document)
                })?;
                Some((batch, filing))
            })
            .ok_or(PageError::Missing)?;
        if !filing.source.has_pages() {
            return Err(PageError::NoPages);
        }
        let pages = batch.file(FileKind::Pages).ok_or(PageError::Missing)?;
        Ok(self.path(pages))
    }
}

/// Tells whether a text is a plain file name on every system.
#[must_use]
pub fn is_file_name(name: &str) -> bool {
    // Windows drops a dot at the end, so two names could mean one file.
    !name.starts_with('.')
        && !name.ends_with('.')
        && !name.is_empty()
        && !is_device(name)
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_stays_inside_the_folder() {
        assert!(Source::Sec.names_filing("0000320193-26-000026"));
        assert!(Source::Cnbv.names_filing("477391"));
        for name in ["..", "0000320193-26-00002/", "477391"] {
            assert!(!Source::Sec.names_filing(name), "{name}");
        }
        for name in ["", "..", "47739/", "0000320193-26-000026"] {
            assert!(!Source::Cnbv.names_filing(name), "{name}");
        }
        assert!(is_file_name("aapl-20260926.htm"));
        for name in [
            "",
            "../a.htm",
            "..\\a.htm",
            ".hidden",
            "a.htm:stream",
            "/etc/passwd",
            "aux.htm",
        ] {
            assert!(!is_file_name(name), "{name}");
        }
    }

    #[test]
    fn a_company_needs_its_list_of_files() {
        let folder = std::env::temp_dir().join(format!("fg-company-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("acme-1-facts.parquet"), "half").expect("a file");
        assert!(Company::open(&folder).expect("no error").is_none());
        for (text, newer) in [("{", false), (r#"{"version": 3}"#, true)] {
            fs::write(folder.join(INSTALLED), text).expect("a file");
            let error = Company::open(&folder).expect_err("another form");
            assert_eq!(matches!(error, CompanyError::Newer), newer, "{error}");
        }
        for _ in 0..2 {
            Company::uninstall(&folder).expect("no error");
        }
        assert!(Company::open(&folder).expect("no error").is_none());
        fs::remove_dir_all(folder).expect("the folder can go");
    }
}

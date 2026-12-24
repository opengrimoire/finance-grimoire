//! Writes the files that everybody downloads, and the catalog that lists them.
//!
//! A published file never changes. A new filing goes into a new batch with its own files.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use fg_core::fact::FilingKey;
use fg_data::company::CompanyFolder;
use fg_data::rows::{RowError, read_facts, read_lines};
use fg_updates::catalog::{
    Batch, Catalog, CatalogError, DataFile, FileKind, SCHEMA_VERSION, batch_folder, page_name,
};
use fg_updates::hash::sha256;
use thiserror::Error;

use crate::columns::copy_rows;
use crate::prepare::{PackedPage, PrepareError, make_pages, read, source_filings, write};

/// Rules that the app needs beside the numbers. The list and the rules are published together.
const RULES: [&str; 3] = ["companies.toml", "measures.toml", "splits.toml"];
const FILE_MODE: u32 = 0o644;

/// Why the files could not be written.
#[derive(Debug, Error)]
pub enum PackError {
    /// A file or a page is not right.
    #[error(transparent)]
    Prepare(#[from] PrepareError),
    /// The rows of the pipeline cannot be read.
    #[error("the rows are not valid: {0}")]
    Rows(#[from] RowError),
    /// The rows of the new batch cannot be written.
    #[error("the rows cannot be copied: {0}")]
    Columns(#[from] parquet::errors::ParquetError),
    /// The catalog of the last run is not valid.
    #[error("{0}")]
    Catalog(#[from] CatalogError),
    /// The catalog cannot become a text.
    #[error("the catalog cannot be written: {0}")]
    Json(#[from] serde_json::Error),
    /// The file with the pages cannot be made.
    #[error("the pages cannot be joined: {0}")]
    Tar(io::Error),
    /// The pipeline changed or lost a filing that is already published.
    #[error("{0} is published, but the pipeline now has something else. Renew the company.")]
    Changed(String),
}

/// Folder with everything that is published.
#[derive(Clone, Debug)]
pub struct Published(PathBuf);

impl Published {
    /// Names the folder. It does not need to exist.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// Returns the folder with the files that change: the catalog and the rules.
    #[must_use]
    pub fn list(&self) -> PathBuf {
        self.0.join("list")
    }

    /// Returns the place of a file of a batch.
    #[must_use]
    pub fn file(&self, number: u32, name: &str) -> PathBuf {
        self.0.join(batch_folder(number)).join(name)
    }

    fn catalog_path(&self) -> PathBuf {
        self.list().join("catalog.json")
    }

    /// Reads the catalog of the last run. Without one, the catalog is empty.
    ///
    /// # Errors
    ///
    /// Fails if the file exists and is not a valid catalog.
    pub fn catalog(&self) -> Result<Catalog, PackError> {
        let path = self.catalog_path();
        if !path.exists() {
            return Ok(Catalog::default());
        }
        Ok(Catalog::parse(&read(&path)?)?)
    }

    /// Writes the catalog and the rules.
    ///
    /// # Errors
    ///
    /// Fails if a file cannot be read or written.
    pub fn write_list(&self, catalog: &Catalog, rules: &Path) -> Result<(), PackError> {
        for name in RULES {
            write(&self.list().join(name), &read(&rules.join(name))?)?;
        }
        write(&self.catalog_path(), &serde_json::to_vec(catalog)?)?;
        Ok(())
    }

    /// Writes the files of the filings that are not published yet, as the batch `number`.
    ///
    /// Returns nothing when there is no new filing. The catalog does not change here, so that a stop in
    /// the middle has no effect.
    ///
    /// # Errors
    ///
    /// Fails if a file cannot be read or written, if a page is not right, or if a published filing changed.
    pub fn add(
        &self,
        source: &Path,
        company: &str,
        published: &[Batch],
        number: u32,
    ) -> Result<Option<Batch>, PackError> {
        let source = CompanyFolder::new(source.join(company));
        let filings = source_filings(&source)?;
        let known: BTreeSet<&str> = published
            .iter()
            .flat_map(|batch| &batch.filings)
            .map(|filing| filing.accession.as_str())
            .collect();
        for old in published.iter().flat_map(|batch| &batch.filings) {
            if !filings.iter().any(|entry| entry.filing == *old) {
                return Err(PackError::Changed(old.accession.clone()));
            }
        }
        let new: Vec<_> = filings
            .iter()
            .filter(|entry| !known.contains(entry.filing.accession.as_str()))
            .collect();
        if new.is_empty() {
            return Ok(None);
        }
        let is_new = |filing: &FilingKey| !known.contains(filing.accession.as_str());
        let facts = read_facts(&source.facts())?;
        let keep_facts: Vec<bool> = facts.iter().map(|fact| is_new(&fact.filing)).collect();
        let keep_lines: Vec<bool> = read_lines(&source.lines())?
            .iter()
            .map(|line| is_new(&line.filing))
            .collect();
        let facts = facts
            .into_iter()
            .filter(|fact| is_new(&fact.filing))
            .collect();
        let pages = make_pages(&new, facts)?;
        let mut files = Vec::new();
        for kind in FileKind::ALL {
            let content = match kind {
                FileKind::Facts => copy_rows(&source.facts(), &keep_facts)?,
                FileKind::Lines => copy_rows(&source.lines(), &keep_lines)?,
                FileKind::Pages => join_pages(&pages).map_err(PackError::Tar)?,
            };
            let name = format!("{company}-{number}-{}", kind.suffix());
            write(&self.file(number, &name), &content)?;
            files.push(DataFile {
                kind,
                size: content.len() as u64,
                sha256: sha256(&content),
                name,
            });
        }
        Ok(Some(Batch {
            number,
            schema: SCHEMA_VERSION,
            files,
            filings: new.iter().map(|entry| entry.filing.clone()).collect(),
        }))
    }

    /// Lists the published filings whose numbers or lines the pipeline now writes in another way.
    ///
    /// A published file never changes. After an improvement of the pipeline, this tells the maintainer
    /// that the company needs a renewal. It does not compare the pages.
    ///
    /// # Errors
    ///
    /// Fails if a file cannot be read.
    pub fn outdated(
        &self,
        source: &Path,
        company: &str,
        published: &[Batch],
    ) -> Result<BTreeSet<String>, PackError> {
        let source = CompanyFolder::new(source.join(company));
        let (facts, lines) = (read_facts(&source.facts())?, read_lines(&source.lines())?);
        let facts = by_filing(&facts, |fact| &fact.filing);
        let lines = by_filing(&lines, |line| &line.filing);
        let mut outdated = BTreeSet::new();
        for batch in published {
            for file in &batch.files {
                let path = self.file(batch.number, &file.name);
                match file.kind {
                    FileKind::Facts => {
                        let old = read_facts(&path)?;
                        let old = by_filing(&old, |fact| &fact.filing);
                        outdated.extend(changed(batch, &old, &facts));
                    }
                    FileKind::Lines => {
                        let old = read_lines(&path)?;
                        let old = by_filing(&old, |line| &line.filing);
                        outdated.extend(changed(batch, &old, &lines));
                    }
                    FileKind::Pages => {}
                }
            }
        }
        Ok(outdated)
    }
}

/// Rows of each filing, in their order.
type Rows<'a, T> = BTreeMap<&'a str, Vec<&'a T>>;

fn by_filing<T>(rows: &[T], filing: impl Fn(&T) -> &FilingKey) -> Rows<'_, T> {
    let mut filings = Rows::new();
    for row in rows {
        let rows: &mut Vec<&T> = filings.entry(filing(row).accession.as_str()).or_default();
        rows.push(row);
    }
    filings
}

/// Returns the filings of a batch that have other rows now.
fn changed<T: PartialEq>(batch: &Batch, old: &Rows<'_, T>, now: &Rows<'_, T>) -> Vec<String> {
    batch
        .filings
        .iter()
        .map(|filing| filing.accession.as_str())
        .filter(|filing| old.get(filing) != now.get(filing))
        .map(str::to_owned)
        .collect()
}

/// Joins the pages in one `tar`. It has no dates and no owners, so the same pages give the same bytes.
fn join_pages(pages: &[PackedPage]) -> io::Result<Vec<u8>> {
    let mut archive = tar::Builder::new(Vec::new());
    for page in pages {
        let mut header = tar::Header::new_ustar();
        header.set_size(page.content.len() as u64);
        header.set_mode(FILE_MODE);
        header.set_mtime(0);
        archive.append_data(
            &mut header,
            page_name(&page.accession, &page.document),
            page.content.as_slice(),
        )?;
    }
    archive.into_inner()
}

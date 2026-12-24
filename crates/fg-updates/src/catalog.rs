//! The list of all published files. The app reads it to know what it can download.

use std::collections::{BTreeMap, BTreeSet};

use fg_data::company::{Filing, is_accession, is_file_name};
use fg_data::library::is_id;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Form of the catalog itself. An app refuses a catalog with a higher number.
pub const CATALOG_VERSION: u32 = 1;
/// Form of the files of a batch. An app does not read files with a higher number.
pub const SCHEMA_VERSION: u32 = 1;

const HASH_LENGTH: usize = 64;

/// Why a catalog cannot be used.
#[derive(Debug, Error)]
pub enum CatalogError {
    /// The text is not a catalog.
    #[error("the catalog is not valid")]
    Json(#[from] serde_json::Error),
    /// A newer app is needed.
    #[error("the catalog has version {0}, which needs a newer app")]
    Newer(u32),
    /// A name could lead outside its folder, or a hash is not a hash.
    #[error("the catalog has the invalid name or hash {0:?}")]
    Text(String),
    /// The batches of a company contradict each other.
    #[error("the batches of {0} are not valid")]
    Batches(String),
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
}

impl FileKind {
    /// Every kind that a batch of filings has.
    pub const ALL: [Self; 3] = [Self::Facts, Self::Lines, Self::Pages];

    /// Returns the end of the file name.
    #[must_use]
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Facts => "facts.parquet",
            Self::Lines => "lines.parquet",
            Self::Pages => "pages.tar",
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

/// Files that were published together for one company.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    /// Number of the publication. All companies of one publication share it.
    pub number: u32,
    /// Form of the files.
    pub schema: u32,
    /// The files.
    pub files: Vec<DataFile>,
    /// The filings that they have, oldest first.
    pub filings: Vec<Filing>,
}

impl Batch {
    /// Returns the name of the folder, or of the release, that has the files.
    #[must_use]
    pub fn folder(&self) -> String {
        batch_folder(self.number)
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

/// Returns the name of a compressed page inside the file with the pages.
#[must_use]
pub fn page_name(accession: &str, document: &str) -> String {
    format!("{accession}/{document}.zst")
}

/// Every published file that is in use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    /// Form of the catalog.
    pub version: u32,
    /// Batches of each company, oldest first.
    pub companies: BTreeMap<String, Vec<Batch>>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self {
            version: CATALOG_VERSION,
            companies: BTreeMap::new(),
        }
    }
}

/// Only the version, which never changes its place.
#[derive(Deserialize)]
struct Version {
    version: u32,
}

impl Catalog {
    /// Reads a catalog and checks every name in it.
    ///
    /// # Errors
    ///
    /// Fails if the catalog is damaged, needs a newer app, or has a name that is not safe on every system.
    pub fn parse(text: &[u8]) -> Result<Self, CatalogError> {
        let Version { version } = serde_json::from_slice(text)?;
        if version > CATALOG_VERSION {
            return Err(CatalogError::Newer(version));
        }
        let catalog: Self = serde_json::from_slice(text)?;
        let mut names = BTreeSet::new();
        for (company, batches) in &catalog.companies {
            expect(is_id(company), company)?;
            let mut filings = BTreeSet::new();
            for batch in batches {
                for file in &batch.files {
                    expect(is_file_name(&file.name), &file.name)?;
                    expect(is_hash(&file.sha256), &file.sha256)?;
                }
                for filing in &batch.filings {
                    expect(is_accession(&filing.accession), &filing.accession)?;
                    for document in &filing.documents {
                        expect(is_file_name(&document.name), &document.name)?;
                    }
                }
                let new_files = batch.files.iter().all(|file| names.insert(&file.name));
                let new_filings = batch
                    .filings
                    .iter()
                    .all(|filing| filings.insert(&filing.accession));
                if !new_files || !new_filings {
                    return Err(CatalogError::Batches(company.clone()));
                }
            }
            if !batches.is_sorted_by(|one, next| one.number < next.number) {
                return Err(CatalogError::Batches(company.clone()));
            }
        }
        Ok(catalog)
    }

    /// Returns the number of the next publication.
    #[must_use]
    pub fn next_number(&self) -> u32 {
        self.companies
            .values()
            .flatten()
            .map(|batch| batch.number)
            .max()
            .unwrap_or_default()
            + 1
    }
}

fn expect(valid: bool, text: &str) -> Result<(), CatalogError> {
    if valid {
        Ok(())
    } else {
        Err(CatalogError::Text(text.to_owned()))
    }
}

fn is_hash(text: &str) -> bool {
    text.len() == HASH_LENGTH
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use fg_data::company::Document;
    use jiff::civil::date;

    use super::*;
    use crate::hash::sha256;

    fn catalog() -> Catalog {
        let batch = |number: u32, accession: &str| Batch {
            number,
            schema: SCHEMA_VERSION,
            files: vec![DataFile {
                kind: FileKind::Facts,
                name: format!("acme-{number}-facts.parquet"),
                size: 3,
                sha256: sha256(b"abc"),
            }],
            filings: vec![Filing {
                cik: 1,
                accession: accession.to_owned(),
                form: "10-K".to_owned(),
                filed: date(2026, 2, 1),
                period: date(2025, 12, 31),
                documents: vec![Document {
                    name: "report.htm".to_owned(),
                    kind: "10-K".to_owned(),
                    url: "https://www.sec.gov/report.htm".to_owned(),
                    sha256: sha256(b""),
                    size: 0,
                }],
            }],
        };
        Catalog {
            version: CATALOG_VERSION,
            companies: BTreeMap::from([(
                "acme".to_owned(),
                vec![
                    batch(1, "0000000001-26-000001"),
                    batch(3, "0000000001-26-000002"),
                ],
            )]),
        }
    }

    fn parse(catalog: &Catalog) -> Result<Catalog, CatalogError> {
        Catalog::parse(&serde_json::to_vec(catalog).expect("a text"))
    }

    #[test]
    fn a_catalog_keeps_its_content() {
        let catalog = catalog();
        assert_eq!(parse(&catalog).expect("valid"), catalog);
        assert_eq!(catalog.next_number(), 4);
        assert_eq!(Catalog::default().next_number(), 1);
        assert_eq!(
            catalog.companies["acme"][0].page_names(),
            ["0000000001-26-000001/report.htm.zst"]
        );
    }

    #[test]
    fn a_newer_catalog_is_recognized_even_if_its_form_changed() {
        let result = Catalog::parse(br#"{"version": 2, "companies": "somewhere else"}"#);
        assert!(matches!(result, Err(CatalogError::Newer(2))));
    }

    #[test]
    fn a_dangerous_name_is_refused() {
        let changes: [fn(&mut Batch); 5] = [
            |batch| batch.files[0].name = "../facts.parquet".to_owned(),
            |batch| batch.files[0].sha256 = "abc".to_owned(),
            |batch| batch.filings[0].accession = "..".to_owned(),
            |batch| batch.filings[0].documents[0].name = "/etc/passwd".to_owned(),
            |batch| batch.filings[0].documents[0].name = "con.htm".to_owned(),
        ];
        for change in changes {
            let mut catalog = catalog();
            change(&mut catalog.companies.get_mut("acme").expect("a company")[1]);
            assert!(matches!(parse(&catalog), Err(CatalogError::Text(_))));
        }
        let mut other = catalog();
        let batches = other.companies.remove("acme").expect("a company");
        other.companies.insert("../acme".to_owned(), batches);
        assert!(matches!(parse(&other), Err(CatalogError::Text(_))));
    }

    #[test]
    fn a_file_or_a_filing_belongs_to_one_batch() {
        let changes: [fn(&mut [Batch]); 3] = [
            |batches| batches[1].files = batches[0].files.clone(),
            |batches| batches[1].filings = batches[0].filings.clone(),
            |batches| batches[1].number = 1,
        ];
        for change in changes {
            let mut catalog = catalog();
            change(catalog.companies.get_mut("acme").expect("a company"));
            assert!(matches!(parse(&catalog), Err(CatalogError::Batches(_))));
        }
    }
}

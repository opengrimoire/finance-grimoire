//! The list of all published files. The app reads it to know what it can download.

use std::collections::{BTreeMap, BTreeSet};

use fg_data::batch::{Batch, BatchError, FileKind};
use fg_data::library::is_id;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Form of the catalog itself. An app refuses a catalog with a higher number.
pub const CATALOG_VERSION: u32 = 2;

/// Why a catalog cannot be used.
#[derive(Debug, Error)]
pub enum CatalogError {
    /// The text is not a catalog.
    #[error("the catalog is not valid")]
    Json(#[from] serde_json::Error),
    /// A newer app is needed.
    #[error("the catalog has version {0}, which needs a newer app")]
    Newer(u32),
    /// The identifier of a company could lead outside its folder.
    #[error("the catalog has the invalid company {0:?}")]
    Company(String),
    /// A batch is not safe or not complete.
    #[error("the batches of {company} are not valid: {source}")]
    Batch {
        /// The company.
        company: String,
        /// What is wrong.
        source: BatchError,
    },
    /// The batches of a company contradict each other.
    #[error("the batches of {0} are not valid")]
    Batches(String),
}

/// Every published file that is in use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    /// Form of the catalog.
    pub version: u32,
    /// Highest number that a batch ever had. It never goes down, so that no name is used twice, not even
    /// after a batch is withdrawn.
    pub last_batch: u32,
    /// Batches of each company, oldest first.
    pub companies: BTreeMap<String, Vec<Batch>>,
    /// Hashes of the files of good batches that a newer batch replaced. A device keeps them until it has
    /// the newer one. A batch that is neither here nor in `companies` was withdrawn.
    #[serde(default)]
    pub replaced: BTreeSet<String>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self {
            version: CATALOG_VERSION,
            last_batch: 0,
            companies: BTreeMap::new(),
            replaced: BTreeSet::new(),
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
            if !is_id(company) {
                return Err(CatalogError::Company(company.clone()));
            }
            let mut filings = BTreeSet::new();
            let mut last = 0;
            for batch in batches {
                batch.check().map_err(|source| CatalogError::Batch {
                    company: company.clone(),
                    source,
                })?;
                // Some systems do not tell `A` from `a` in the name of a file.
                let new_files = batch
                    .files
                    .iter()
                    .all(|file| names.insert(file.name.to_ascii_lowercase()));
                let new_filings = batch
                    .filings
                    .iter()
                    .all(|filing| filings.insert(&filing.accession));
                let in_order = batch.number > last && batch.number <= catalog.last_batch;
                if !(new_files && new_filings && in_order) {
                    return Err(CatalogError::Batches(company.clone()));
                }
                last = batch.number;
            }
            // Prices alone are not a company that the app can open.
            if filings.is_empty() {
                return Err(CatalogError::Batches(company.clone()));
            }
        }
        Ok(catalog)
    }

    /// Returns the number of the next publication.
    #[must_use]
    pub fn next_number(&self) -> u32 {
        self.last_batch + 1
    }

    /// Adds the newest batch of a company. If it has prices, it replaces older batches with only prices, so
    /// that a device does not get a file for each week.
    pub fn add(&mut self, company: &str, batch: Batch) {
        self.version = CATALOG_VERSION;
        self.last_batch = self.last_batch.max(batch.number);
        let batches = self.companies.entry(company.to_owned()).or_default();
        if batch.file(FileKind::Prices).is_some() {
            let old = batches.extract_if(.., |old| old.is_only_prices());
            self.replaced.extend(hashes(old));
        }
        batches.push(batch);
    }

    /// Replaces all batches of a company with a new one that has the same filings.
    pub fn renew(&mut self, company: &str, batch: Batch) {
        let old = self.companies.remove(company).unwrap_or_default();
        self.replaced.extend(hashes(old));
        self.add(company, batch);
    }

    /// Tells whether a batch on a device may not be used any more. This is also so for a batch that this
    /// catalog never had, for example from a stolen key.
    #[must_use]
    pub fn is_withdrawn(&self, company: &str, batch: &Batch) -> bool {
        let is_listed = self
            .companies
            .get(company)
            .is_some_and(|batches| batches.contains(batch));
        let is_replaced = batch
            .files
            .iter()
            .all(|file| self.replaced.contains(&file.sha256));
        !is_listed && !is_replaced
    }
}

/// Lists the hashes of all files of some batches.
fn hashes(batches: impl IntoIterator<Item = Batch>) -> impl Iterator<Item = String> {
    batches
        .into_iter()
        .flat_map(|batch| batch.files)
        .map(|file| file.sha256)
}

#[cfg(test)]
mod tests {
    use fg_data::batch::{DataFile, FileKind, SCHEMA_VERSION};
    use fg_data::company::{Document, Filing};
    use fg_data::hash::sha256;
    use jiff::civil::date;

    use super::*;

    fn catalog() -> Catalog {
        let batch = |number: u32, accession: &str| Batch {
            number,
            schema: SCHEMA_VERSION,
            files: FileKind::ALL
                .map(|kind| DataFile {
                    kind,
                    name: format!("acme-{number}-{}", kind.suffix()),
                    size: 3,
                    sha256: sha256(b"abc"),
                })
                .to_vec(),
            filings: vec![Filing {
                source: fg_data::company::Source::Sec,
                cik: Some(1),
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
            last_batch: 4,
            companies: BTreeMap::from([(
                "acme".to_owned(),
                vec![
                    batch(1, "0000000001-26-000001"),
                    batch(3, "0000000001-26-000002"),
                ],
            )]),
            replaced: BTreeSet::new(),
        }
    }

    fn parse(catalog: &Catalog) -> Result<Catalog, CatalogError> {
        Catalog::parse(&serde_json::to_vec(catalog).expect("a text"))
    }

    #[test]
    fn a_catalog_keeps_its_content() {
        let catalog = catalog();
        assert_eq!(parse(&catalog).expect("valid"), catalog);
        assert_eq!(catalog.next_number(), 5);
        assert_eq!(Catalog::default().next_number(), 1);
        assert_eq!(
            catalog.companies["acme"][0].page_names(),
            ["0000000001-26-000001/report.htm.zst"]
        );
    }

    #[test]
    fn a_newer_catalog_is_recognized_even_if_its_form_changed() {
        let newer = CATALOG_VERSION + 1;
        let text = format!(r#"{{"version": {newer}, "companies": "somewhere else"}}"#);
        let result = Catalog::parse(text.as_bytes());
        assert!(matches!(result, Err(CatalogError::Newer(version)) if version == newer));
    }

    #[test]
    fn a_dangerous_name_is_refused() {
        let changes: [fn(&mut Batch); 9] = [
            |batch| batch.files[0].name = "../facts.parquet".to_owned(),
            |batch| batch.files[0].sha256 = "abc".to_owned(),
            |batch| batch.filings[0].accession = "..".to_owned(),
            |batch| batch.filings[0].documents[0].name = "/etc/passwd".to_owned(),
            |batch| batch.filings[0].documents[0].name = "con.htm".to_owned(),
            |batch| batch.filings[0].documents[0].name = "report.".to_owned(),
            |batch| batch.filings[0].documents[0].sha256 = "0".to_owned(),
            |batch| batch.filings[0].documents[0].url = "http://www.sec.gov/a".to_owned(),
            |batch| batch.filings[0].documents[0].url = "https://a@127.0.0.1:8/".to_owned(),
        ];
        for change in changes {
            let mut catalog = catalog();
            change(&mut catalog.companies.get_mut("acme").expect("a company")[1]);
            assert!(matches!(
                parse(&catalog),
                Err(CatalogError::Batch {
                    source: BatchError::Text(_),
                    ..
                })
            ));
        }
        let mut other = catalog();
        let batches = other.companies.remove("acme").expect("a company");
        other.companies.insert("../acme".to_owned(), batches);
        assert!(matches!(parse(&other), Err(CatalogError::Company(_))));
    }

    #[test]
    fn a_number_is_never_used_again() {
        let mut catalog = catalog();
        let batch = catalog.companies["acme"][1].clone();
        catalog.companies.clear();
        assert_eq!(catalog.next_number(), 5);
        catalog.add("acme", Batch { number: 5, ..batch });
        assert_eq!(catalog.next_number(), 6);
        assert_eq!(parse(&catalog).expect("valid"), catalog);
    }

    #[test]
    fn a_replaced_batch_is_not_a_withdrawn_one() {
        let mut catalog = catalog();
        let old = catalog.companies["acme"].clone();
        let mut new = old[1].clone();
        new.number = 5;
        for file in &mut new.files {
            file.sha256 = sha256(b"new");
        }
        assert!(!catalog.is_withdrawn("acme", &old[0]));
        assert!(catalog.is_withdrawn("acme", &new) && catalog.is_withdrawn("other", &old[0]));
        catalog.renew("acme", new.clone());
        let known = [&old[0], &old[1], &new];
        assert!(
            !known
                .iter()
                .any(|batch| catalog.is_withdrawn("acme", batch))
        );
        assert_eq!(catalog.companies["acme"].len(), 1);

        // A catalog from before this field knows no replaced batches.
        let text = r#"{"version": 1, "last_batch": 1, "companies": {}}"#;
        let older = Catalog::parse(text.as_bytes()).expect("valid");
        assert!(older.replaced.is_empty());
    }

    #[test]
    fn newer_prices_replace_a_batch_with_only_prices() {
        let mut catalog = catalog();
        catalog.version = 1;
        let mut prices = |number: u32| {
            let mut batch = catalog.companies["acme"][0].clone();
            batch.number = number;
            batch.filings.clear();
            batch.files.retain(|file| file.kind == FileKind::Prices);
            batch.files[0].name = format!("acme-{number}-prices.parquet");
            batch.files[0].sha256 = sha256(&number.to_le_bytes());
            catalog.add("acme", batch.clone());
            batch
        };
        let (old, new) = (prices(5), prices(6));
        let numbers: Vec<u32> = catalog.companies["acme"]
            .iter()
            .map(|batch| batch.number)
            .collect();
        assert_eq!(numbers, [1, 3, 6]);
        assert!(!catalog.is_withdrawn("acme", &old));
        assert_eq!(catalog.version, CATALOG_VERSION);
        assert_eq!(parse(&catalog).expect("valid"), catalog);

        catalog.companies.insert("acme".to_owned(), vec![new]);
        assert!(matches!(parse(&catalog), Err(CatalogError::Batches(_))));
    }

    #[test]
    fn a_file_or_a_filing_belongs_to_one_batch() {
        let changes: [fn(&mut [Batch]); 10] = [
            |batches| batches[1].files = batches[0].files.clone(),
            |batches| batches[1].filings = batches[0].filings.clone(),
            |batches| batches[1].number = 1,
            |batches| batches[0].number = 0,
            |batches| batches[1].number = 5,
            |batches| batches[1].schema = 0,
            |batches| batches[1].files.truncate(2),
            |batches| batches[1].files[0].kind = FileKind::Pages,
            |batches| batches[1].files[0].name = "ACME-1-facts.parquet".to_owned(),
            |batches| {
                let documents = &mut batches[1].filings[0].documents;
                let mut same = documents[0].clone();
                same.name = "Report.htm".to_owned();
                documents.push(same);
            },
        ];
        for change in changes {
            let mut catalog = catalog();
            change(catalog.companies.get_mut("acme").expect("a company"));
            assert!(matches!(
                parse(&catalog),
                Err(CatalogError::Batches(_)
                    | CatalogError::Batch {
                        source: BatchError::Incomplete(_),
                        ..
                    })
            ));
        }
    }
}

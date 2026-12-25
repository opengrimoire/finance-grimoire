//! Signs the list. The folder that comes out is the static page that the app reads.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use fg_data::batch::Batch;
use fg_data::hash::sha256;
use fg_updates::catalog::{Catalog, CatalogError};
use fg_updates::layout::{CATALOG, METADATA, RULES, TARGETS, signed_files};
use serde::de::DeserializeOwned;
use tough::editor::RepositoryEditor;
use tough::editor::signed::PathExists;
use tough::key_source::KeySource;
use tough::schema::{RoleType, Signed, Targets};
use tough::{FilesystemTransport, IntoVec, RepositoryLoader, TargetName};

use super::keys::SecretKey;
use super::root::{has_role, is_test, newest, newest_root, read_root};
use super::{SigningError, next};
use crate::pack::{PackError, Published};
use crate::prepare::{PrepareError, read, write};

/// The file that names all other files. The app sees a new list only after this file changes.
const TIMESTAMP: &str = "timestamp.json";
const TARGETS_FILE: &str = ".targets.json";

/// Folder of the static page, with the signatures and the signed files.
#[derive(Clone, Debug)]
pub struct Site(PathBuf);

/// What a signature would publish.
#[derive(Clone, Debug, Default)]
pub struct Review {
    /// Version of the new list.
    pub version: u64,
    /// Whether the root is one for tests.
    pub test: bool,
    /// New filings and bytes to upload, by company.
    pub new: BTreeMap<String, (usize, u64)>,
    /// Filings that were signed before and are not in the new list.
    pub withdrawn: BTreeSet<String>,
    /// Batches that every device removes when it reads the new list.
    pub removed: BTreeSet<String>,
    /// Companies that need the comparison with the SEC. The other ones have only batches that were signed
    /// before, and the same rules as in the last list.
    pub unchecked: Vec<String>,
    /// Files of the list that change.
    pub changed: Vec<&'static str>,
    /// Number of data files.
    pub files: usize,
    /// Bytes of all data files.
    pub size: u64,
    /// Hashes of the files of the list, taken before the first check. Only these files are signed.
    list: BTreeMap<&'static str, String>,
}

impl fmt::Display for Review {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.test {
            writeln!(
                formatter,
                "TEST KEYS. No release of the app accepts this list."
            )?;
        }
        writeln!(formatter, "Version {} of the list", self.version)?;
        if self.new.is_empty() {
            writeln!(formatter, "New filings: none")?;
        }
        for (company, (filings, bytes)) in &self.new {
            writeln!(
                formatter,
                "New filings of {company}: {filings}, {}",
                megabytes(*bytes)
            )?;
        }
        for filing in &self.withdrawn {
            writeln!(formatter, "WITHDRAWN: {filing}")?;
        }
        for batch in &self.removed {
            writeln!(formatter, "REMOVED FROM EVERY DEVICE: {batch}")?;
        }
        let changed = if self.changed.is_empty() {
            "none, this only renews the date".to_owned()
        } else {
            self.changed.join(", ")
        };
        writeln!(formatter, "Changed files of the list: {changed}")?;
        write!(
            formatter,
            "In total: {} data files, {}",
            self.files,
            megabytes(self.size)
        )
    }
}

/// Size for people. It is not exact.
#[must_use]
pub fn megabytes(bytes: u64) -> String {
    format!("{:.2} MB", bytes as f64 / 1e6)
}

/// Files of the list that were signed last.
struct Last {
    version: u64,
    files: BTreeMap<String, Vec<u8>>,
}

impl Site {
    /// Names the folder. It must have a root before the first signature.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// Returns the folder with the signatures.
    #[must_use]
    pub fn metadata(&self) -> PathBuf {
        self.0.join(METADATA)
    }

    /// Returns the folder with the signed files.
    #[must_use]
    pub fn targets(&self) -> PathBuf {
        self.0.join(TARGETS)
    }

    /// Returns the folder for files that are not checked yet. It is beside the page, never inside.
    fn staging(&self) -> PathBuf {
        let mut path = self.0.as_os_str().to_owned();
        path.push(".new");
        path.into()
    }

    fn root(&self) -> Result<PathBuf, SigningError> {
        newest_root(&self.metadata())?
            .map(|(_, path)| path)
            .ok_or_else(|| SigningError::NoRoot(self.metadata()))
    }

    /// Reads the files of a signed version of the list.
    ///
    /// The folder belongs to the maintainer, so this checks the hashes and not the signatures. A
    /// signature of a replaced publishing key would not pass.
    fn read_version(&self, version: u64) -> Result<BTreeMap<String, Vec<u8>>, SigningError> {
        let list: Signed<Targets> =
            read_json(&self.metadata().join(format!("{version}{TARGETS_FILE}")))?;
        let mut files = BTreeMap::new();
        for (name, target) in &list.signed.targets {
            let hash = hexadecimal(&target.hashes.sha256);
            let path = self.targets().join(format!("{hash}.{}", name.resolved()));
            let content = read(&path)?;
            if sha256(&content) != hash {
                return Err(SigningError::OtherFile(path));
            }
            files.insert(name.resolved().to_owned(), content);
        }
        Ok(files)
    }

    /// Reads the newest list. A list without its timestamp was never complete, but its number is used.
    fn last(&self) -> Result<Option<Last>, SigningError> {
        let version = newest(&self.metadata(), |name| name.strip_suffix(TARGETS_FILE))?;
        version
            .map(|version| {
                Ok(Last {
                    version,
                    files: self.read_version(version)?,
                })
            })
            .transpose()
    }

    /// Checks every published file and compares the catalog with the last signed one.
    ///
    /// # Errors
    ///
    /// Fails if a file is not the one of the catalog, if the rules changed after the last pack, or if a
    /// signed batch changed.
    pub fn review(&self, published: &Published, rules: &Path) -> Result<Review, SigningError> {
        let mut list = BTreeMap::new();
        for name in signed_files() {
            list.insert(name, sha256(&read(&published.list().join(name))?));
        }
        let root = read_root(&self.root()?)?;
        let last = self.last()?;
        let catalog = published.catalog()?;
        check_rules(published, rules)?;
        check_files(published, &catalog)?;
        let mut review = Review {
            version: next(last.as_ref().map_or(0, |last| last.version))?.get(),
            test: is_test(&root),
            list,
            ..Review::default()
        };
        let signed = match last.as_ref().and_then(|last| last.files.get(CATALOG)) {
            Some(text) => Catalog::parse(text).map_err(PackError::Catalog)?,
            None => Catalog::default(),
        };
        if catalog.last_batch < signed.last_batch {
            return Err(SigningError::OldCatalog {
                now: catalog.last_batch,
                signed: signed.last_batch,
            });
        }
        let mut unsigned = BTreeSet::new();
        for (company, batches) in &catalog.companies {
            let before = signed.companies.get(company).map_or(&[][..], Vec::as_slice);
            for batch in batches {
                review.files += batch.files.len();
                review.size += batch.size();
                match before.iter().find(|old| old.number == batch.number) {
                    Some(old) if old == batch => {}
                    Some(_) => return Err(changed_batch(company, batch)),
                    // A number that is used can only come back with the same files, because everybody who
                    // has the old list would refuse other ones.
                    None => {
                        if !self.was_signed(company, batch)? {
                            if batch.number <= signed.last_batch {
                                return Err(changed_batch(company, batch));
                            }
                            unsigned.insert(company);
                        }
                        let new = review.new.entry(company.clone()).or_default();
                        new.0 += batch.filings.len();
                        new.1 += batch.size();
                    }
                }
            }
        }
        let kept = accessions(&catalog);
        review.withdrawn = accessions(&signed)
            .difference(&kept)
            .map(|filing| (*filing).to_owned())
            .collect();
        for name in signed_files() {
            let content = read(&published.list().join(name))?;
            if last.as_ref().and_then(|last| last.files.get(name)) != Some(&content) {
                review.changed.push(name);
            }
        }
        let has_other_rules = review.changed.iter().any(|name| *name != CATALOG);
        review.unchecked = catalog
            .companies
            .keys()
            .filter(|company| has_other_rules || unsigned.contains(company))
            .cloned()
            .collect();
        for (company, batches) in &signed.companies {
            let gone = batches
                .iter()
                .filter(|batch| catalog.is_withdrawn(company, batch));
            review
                .removed
                .extend(gone.map(|batch| format!("{company}, {}", batch.folder())));
        }
        Ok(review)
    }

    /// Tells whether an older list had the same batch. This is so after an undo.
    fn was_signed(&self, company: &str, batch: &Batch) -> Result<bool, SigningError> {
        let newest = newest(&self.metadata(), |name| name.strip_suffix(TARGETS_FILE))?;
        for version in (1..=newest.unwrap_or(0)).rev() {
            let old = self.catalog(version)?;
            let batches = old.companies.get(company);
            if batches.is_some_and(|batches| batches.contains(batch)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Reads the catalog of a signed version.
    ///
    /// # Errors
    ///
    /// Fails if the version does not exist or a file of it changed.
    pub fn catalog(&self, version: u64) -> Result<Catalog, SigningError> {
        let files = self.read_version(version)?;
        let text = files
            .get(CATALOG)
            .ok_or_else(|| SigningError::Missing(CATALOG.to_owned()))?;
        Ok(Catalog::parse(text).map_err(PackError::Catalog)?)
    }

    /// Checks that the key can sign the list.
    ///
    /// # Errors
    ///
    /// Fails if the newest root names another publishing key.
    pub fn check_key(&self, key: &SecretKey) -> Result<(), SigningError> {
        let root = read_root(&self.root()?)?;
        if has_role(&root, RoleType::Targets, &key.public()?) {
            Ok(())
        } else {
            Err(SigningError::OtherPublishingKey)
        }
    }

    /// Signs the list that was reviewed.
    ///
    /// All files are first written beside the page and read back like the app does. The timestamp comes
    /// last, so a stop in the middle leaves the old list in use.
    ///
    /// # Errors
    ///
    /// Fails if the key is another one, if filings disappear without `withdraw`, or if a file cannot be
    /// written.
    pub async fn sign(
        &self,
        published: &Published,
        review: &Review,
        key: &SecretKey,
        expires: &str,
        withdraw: bool,
    ) -> Result<(), SigningError> {
        if !review.withdrawn.is_empty() && !withdraw {
            return Err(SigningError::Withdrawn(review.withdrawn.len()));
        }
        self.check_key(key)?;
        let version = next(review.version - 1)?;
        let root = self.root()?;
        let mut editor = RepositoryEditor::new(&root).await?;
        editor
            .targets_version(version)?
            .targets_expires(expires.parse().map_err(|_| SigningError::Date)?)?
            .snapshot_version(version)
            .snapshot_expires(expires.parse().map_err(|_| SigningError::Date)?)
            .timestamp_version(version)
            .timestamp_expires(expires.parse().map_err(|_| SigningError::Date)?);
        for name in signed_files() {
            editor.add_target_path(published.list().join(name)).await?;
        }
        let keys: [Box<dyn KeySource>; 1] = [Box::new(key.clone())];
        let signed = editor.sign(&keys).await?;

        let staging = Self::new(self.staging());
        remove(&staging.0)?;
        signed.write(staging.metadata()).await?;
        signed
            .copy_targets(published.list(), staging.targets(), PathExists::Fail)
            .await?;
        check_staging(&staging, &root, review).await?;
        move_files(&staging.targets(), &self.targets())?;
        move_files(&staging.metadata(), &self.metadata())?;
        remove(&staging.0)
    }
}

/// Goes back to the catalog of a signed version. The numbers of the withdrawn batches stay used.
///
/// Nothing is signed here. The next signature publishes it as a new, higher version.
///
/// # Errors
///
/// Fails if the version does not exist or the catalog cannot be written.
pub fn undo(published: &Published, site: &Site, version: u64) -> Result<Catalog, SigningError> {
    let mut catalog = site.catalog(version)?;
    let last = site.last()?.map(|last| last.version).unwrap_or(version);
    catalog.last_batch = published
        .catalog()?
        .last_batch
        .max(site.catalog(last)?.last_batch);
    write(&published.catalog_path(), &serde_json::to_vec(&catalog)?)?;
    Ok(catalog)
}

fn changed_batch(company: &str, batch: &Batch) -> SigningError {
    SigningError::ChangedBatch(format!("{company}, {}", batch.folder()))
}

fn accessions(catalog: &Catalog) -> BTreeSet<&str> {
    catalog
        .companies
        .values()
        .flatten()
        .flat_map(|batch| &batch.filings)
        .map(|filing| filing.accession.as_str())
        .collect()
}

/// The rules of the list must be the ones that the comparison with the SEC used.
fn check_rules(published: &Published, rules: &Path) -> Result<(), SigningError> {
    for name in RULES {
        if read(&published.list().join(name))? != read(&rules.join(name))? {
            return Err(SigningError::OldRules(name.to_owned()));
        }
    }
    Ok(())
}

/// Reads every data file again and compares it with the catalog.
fn check_files(published: &Published, catalog: &Catalog) -> Result<(), SigningError> {
    for batch in catalog.companies.values().flatten() {
        for file in &batch.files {
            let path = published.file(batch.number, &file.name);
            let content = read(&path)?;
            if content.len() as u64 != file.size || sha256(&content) != file.sha256 {
                return Err(SigningError::OtherFile(path));
            }
        }
    }
    Ok(())
}

/// Opens the new files as the app does. They must be the ones of the review, because another build can replace
/// the list while the maintainer types the password.
async fn check_staging(staging: &Site, root: &Path, review: &Review) -> Result<(), SigningError> {
    let folder = |path: PathBuf| {
        let path = fs::canonicalize(&path).map_err(|source| PrepareError::File {
            path: path.clone(),
            source,
        })?;
        url::Url::from_directory_path(&path).map_err(|()| SigningError::OtherFile(path))
    };
    let repository = RepositoryLoader::new(
        &read(root)?,
        folder(staging.metadata())?,
        folder(staging.targets())?,
    )
    .transport(FilesystemTransport)
    .load()
    .await?;
    for name in signed_files() {
        let content = repository
            .read_target(&TargetName::new(name)?)
            .await?
            .ok_or_else(|| SigningError::Missing(name.to_owned()))?
            .into_vec()
            .await?;
        if review.list.get(name) != Some(&sha256(&content)) {
            return Err(SigningError::NotReviewed(name.to_owned()));
        }
    }
    Ok(())
}

/// Copies checked files to their place, the timestamp last.
fn move_files(from: &Path, to: &Path) -> Result<(), SigningError> {
    let failed = |source| PrepareError::File {
        path: from.to_owned(),
        source,
    };
    let mut names = Vec::new();
    for entry in fs::read_dir(from).map_err(failed)? {
        names.push(entry.map_err(failed)?.file_name());
    }
    names.sort_by_key(|name| name == TIMESTAMP);
    for name in names {
        write(&to.join(&name), &read(&from.join(&name))?)?;
    }
    Ok(())
}

fn remove(folder: &Path) -> Result<(), SigningError> {
    if folder.exists() {
        fs::remove_dir_all(folder).map_err(|source| PrepareError::File {
            path: folder.to_owned(),
            source,
        })?;
    }
    Ok(())
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, SigningError> {
    serde_json::from_slice(&read(path)?)
        .map_err(|error| SigningError::Metadata(path.to_owned(), error))
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl From<CatalogError> for SigningError {
    fn from(error: CatalogError) -> Self {
        Self::Pack(PackError::Catalog(error))
    }
}

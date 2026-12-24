//! The signed list of data: getting a new one, checking it, and keeping the last good one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::{fs, io};

use fg_data::files::write_atomically;
use fg_data::rules::{RULES, Rules, RulesError};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tough::error::Error as TufError;
use tough::schema::{Root, Signed};
use tough::{ExpirationEnforcement, IntoVec, Repository, RepositoryLoader, TargetName, Transport};
use url::Url;

use crate::catalog::{Catalog, CatalogError};
use crate::layout::{CATALOG, signed_files};
use crate::source::{Source, SourceError};
use crate::transport::{Files, Memory, Recorder};
use crate::web::{Web, WebError};

/// The file with the last good list and its signatures.
const KEPT: &str = "list.json";
/// Folder that exists only while a list is checked.
const CHECK: &str = "check";
/// Base of the addresses of the files that are already here. Nothing ever asks the network for it.
const HERE: &str = "https://kept.invalid/";
const ROOT: &str = "root.json";
const TIMESTAMP: &str = "timestamp.json";

/// Why there is no new list. The last good one stays in use.
#[derive(Debug, Error)]
pub enum ListError {
    /// The list cannot be downloaded.
    #[error(transparent)]
    Web(#[from] WebError),
    /// The addresses of the source are wrong.
    #[error(transparent)]
    Source(#[from] SourceError),
    /// The time of the list is over. The maintainer signs a new one before that.
    #[error("the list of data has expired")]
    Expired,
    /// The server has an older list than the one that this device already had.
    #[error("the server has an older list of data than this device")]
    Older,
    /// The signature is not valid, or a file is not the one that was signed.
    #[error("the list of data does not have a valid signature: {0}")]
    Signature(String),
    /// The list has a form that this app does not know.
    #[error("the list of data needs a newer version of the app")]
    NewerApp,
    /// The list is signed, and it is still not usable.
    #[error("the list of data is not usable: {0}")]
    Content(String),
    /// A file cannot be read or written on this device.
    #[error("the list of data cannot be stored: {0}")]
    Disk(#[from] io::Error),
}

impl From<TufError> for ListError {
    fn from(error: TufError) -> Self {
        match error {
            TufError::ExpiredMetadata { .. } => Self::Expired,
            TufError::OlderMetadata { .. } | TufError::SnapshotRoleRollback { .. } => Self::Older,
            TufError::DatastoreInit { .. }
            | TufError::DatastoreCreate { .. }
            | TufError::DatastoreOpen { .. }
            | TufError::DatastoreRemove { .. } => Self::Disk(io::Error::other(error.to_string())),
            _ => match WebError::inside(&error) {
                Some(found) => Self::Web(found.clone()),
                None => Self::Signature(error.to_string()),
            },
        }
    }
}

impl From<CatalogError> for ListError {
    fn from(error: CatalogError) -> Self {
        match error {
            CatalogError::Newer(_) => Self::NewerApp,
            other => Self::Content(other.to_string()),
        }
    }
}

impl From<RulesError> for ListError {
    fn from(error: RulesError) -> Self {
        match error {
            RulesError::Newer { .. } => Self::NewerApp,
            other => Self::Content(other.to_string()),
        }
    }
}

/// A list with a valid signature.
#[derive(Clone, Debug)]
pub struct List {
    /// It grows with every signature.
    pub version: u64,
    /// The moment until which the list is good without a new signature.
    pub expires: Timestamp,
    /// The publishing key was replaced after this list. Its data stays readable, and nothing new may be
    /// downloaded with it.
    pub revoked: bool,
    /// All files that can be downloaded.
    pub catalog: Catalog,
    /// Companies, measures and splits.
    pub rules: Arc<Rules>,
}

/// The signed files, with the root that accepted them.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct KeptList {
    root: String,
    files: Files,
}

/// All that this device remembers about lists. It is one file, so it changes at once or not at all.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Kept {
    /// Newest root that was ever seen. A replaced publishing key must stay refused, also when the server
    /// hides the root that replaced it.
    root: Option<String>,
    list: Option<KeptList>,
}

/// The list of data on this device.
#[derive(Debug)]
pub struct ListStore {
    folder: PathBuf,
    source: Source,
}

impl ListStore {
    /// Names the folder of the list. It does not need to exist.
    #[must_use]
    pub fn new(folder: impl Into<PathBuf>, source: Source) -> Self {
        Self {
            folder: folder.into(),
            source,
        }
    }

    /// Returns the place that the list comes from.
    #[must_use]
    pub fn source(&self) -> &Source {
        &self.source
    }

    /// Opens the last good list without any network. An expired one is fine here.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read, was changed, or needs a newer app.
    pub async fn open(&self) -> Result<Option<List>, ListError> {
        let kept = self.read_kept()?;
        match kept.list {
            Some(list) => self.open_kept(kept.root.as_deref(), &list).await.map(Some),
            None => Ok(None),
        }
    }

    async fn open_kept(&self, root: Option<&str>, list: &KeptList) -> Result<List, ListError> {
        let newest = self.source.newest_root(root);
        match load_kept(&newest, list).await {
            Ok(repository) => read_list(&repository, false).await,
            Err(ListError::Signature(_)) => {
                let repository = load_kept(list.root.as_bytes(), list).await?;
                read_list(&repository, true).await
            }
            Err(error) => Err(error),
        }
    }

    /// Gets the newest list, checks it completely and keeps it.
    ///
    /// # Errors
    ///
    /// Fails if there is no network, or if the new list is expired, older, not signed by the right key, or
    /// not usable. The last good list stays in every case.
    pub async fn refresh(&self, web: &Web) -> Result<List, ListError> {
        // A damaged file must not block a new list.
        let mut kept = self.read_kept().unwrap_or_default();
        let root = self.source.newest_root(kept.root.as_deref());
        let old = match kept.list.take() {
            Some(list) => still_valid(&root, list).await,
            None => Files::new(),
        };
        let check = CheckFolder::new(self.folder.join(CHECK), &old)?;
        let recorder = Recorder::new(
            web.clone(),
            &self.source.metadata()?,
            &self.source.targets()?,
            old,
        );
        let result = self.download(&root, &check, &recorder).await;
        let newest = check.root(&root)?;
        match result {
            Ok(list) => {
                let kept = Kept {
                    root: Some(newest.clone()),
                    list: Some(KeptList {
                        root: newest,
                        files: recorder.files()?,
                    }),
                };
                self.write_kept(&kept)?;
                Ok(list)
            }
            Err(error) => {
                if newest.as_bytes() != root {
                    let mut kept = self.read_kept().unwrap_or_default();
                    kept.root = Some(newest);
                    self.write_kept(&kept)?;
                }
                Err(error)
            }
        }
    }

    async fn download(
        &self,
        root: &[u8],
        check: &CheckFolder,
        recorder: &Recorder,
    ) -> Result<List, ListError> {
        let repository =
            RepositoryLoader::new(&root, self.source.metadata()?, self.source.targets()?)
                .transport(recorder.clone())
                .datastore(&check.0)
                .expiration_enforcement(ExpirationEnforcement::Safe)
                .load()
                .await?;
        read_list(&repository, false).await
    }

    fn read_kept(&self) -> Result<Kept, ListError> {
        match fs::read(self.folder.join(KEPT)) {
            Ok(text) => Ok(serde_json::from_slice(&text).map_err(io::Error::from)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Kept::default()),
            Err(error) => Err(error.into()),
        }
    }

    /// Removes what a crash left in the middle of a write. Only one app at a time writes here.
    fn remove_partial(&self) -> io::Result<()> {
        for entry in fs::read_dir(&self.folder)? {
            let entry = entry?;
            let name = entry.file_name();
            let rest = name.to_str().and_then(|name| name.strip_prefix(KEPT));
            if rest.is_some_and(|rest| !rest.is_empty()) {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    fn write_kept(&self, kept: &Kept) -> Result<(), ListError> {
        let text = serde_json::to_vec(kept).map_err(io::Error::from)?;
        write_atomically(&self.folder.join(KEPT), &text)?;
        Ok(self.remove_partial()?)
    }
}

/// What `tough` compares a new list with.
///
/// It gets a new folder for each check, filled from the one file that is always complete. A folder of its
/// own could be cut in the middle of a write, and `tough` ignores a damaged file there.
struct CheckFolder(PathBuf);

impl CheckFolder {
    fn new(path: PathBuf, old: &Files) -> io::Result<Self> {
        remove(&path)?;
        fs::create_dir_all(&path)?;
        let folder = Self(path);
        for (name, text) in old {
            // The files have a version in their name, such as `3.snapshot.json`.
            let role = match name.split_once('.') {
                Some((version, role)) if version.parse::<u64>().is_ok() => role,
                _ => name,
            };
            if [TIMESTAMP, "snapshot.json", "targets.json"].contains(&role) {
                fs::write(folder.0.join(role), text)?;
            }
        }
        Ok(folder)
    }

    /// Returns the newest root with a valid signature, or the one before if nothing new came.
    fn root(&self, before: &[u8]) -> Result<String, ListError> {
        let version = |text: &[u8]| {
            serde_json::from_slice::<Signed<Root>>(text)
                .ok()
                .map(|root| root.signed.version)
        };
        let found = match fs::read(self.0.join(ROOT)) {
            Ok(text) if version(&text) > version(before) => text,
            _ => before.to_vec(),
        };
        String::from_utf8(found).map_err(|error| ListError::Content(error.to_string()))
    }
}

impl Drop for CheckFolder {
    fn drop(&mut self) {
        // The next check removes it too, and the files in it are public.
        let _ = remove(&self.0);
    }
}

fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Returns the files that a new check may use again.
///
/// A list with a wrong signature gives nothing. If only the signed files are damaged, the signatures stay,
/// because they show which version this device already had.
async fn still_valid(root: &[u8], list: KeptList) -> Files {
    let Ok(repository) = load_kept(root, &list).await else {
        return Files::new();
    };
    let mut files = list.files;
    if read_list(&repository, false).await.is_err() {
        files.retain(|name, _| !signed_files().any(|signed| name.ends_with(signed)));
    }
    files
}

async fn load_kept(root: &[u8], list: &KeptList) -> Result<Repository, ListError> {
    let here = Url::parse(HERE).map_err(|error| ListError::Content(error.to_string()))?;
    load(root, &here, &here, Memory(Arc::new(list.files.clone()))).await
}

async fn load(
    root: &[u8],
    metadata: &Url,
    targets: &Url,
    transport: impl Transport + 'static,
) -> Result<Repository, ListError> {
    Ok(
        RepositoryLoader::new(&root, metadata.clone(), targets.clone())
            .transport(transport)
            .expiration_enforcement(ExpirationEnforcement::Unsafe)
            .load()
            .await?,
    )
}

/// Reads the signed files. `tough` compares each one with its signed hash.
async fn read_list(repository: &Repository, revoked: bool) -> Result<List, ListError> {
    let mut files = BTreeMap::new();
    for name in signed_files() {
        let target = TargetName::new(name)?;
        let stream = repository
            .read_target(&target)
            .await?
            .ok_or_else(|| ListError::Content(format!("{name} is missing")))?;
        let content = stream
            .into_vec()
            .await
            .map_err(|error| match WebError::inside(&error) {
                Some(found) => ListError::Web(found.clone()),
                None => ListError::Signature(error.to_string()),
            })?;
        let text =
            String::from_utf8(content).map_err(|error| ListError::Content(error.to_string()))?;
        files.insert(name, text);
    }
    let catalog = Catalog::parse(files[CATALOG].as_bytes())?;
    let rules = Rules::parse(RULES.map(|name| files[name].as_str()))?;
    check_companies(&catalog, &rules)?;
    Ok(List {
        version: repository.timestamp().signed.version.get(),
        expires: expiry(repository)?,
        revoked,
        catalog,
        rules: Arc::new(rules),
    })
}

/// Every company with data needs its name and its fiscal year.
fn check_companies(catalog: &Catalog, rules: &Rules) -> Result<(), ListError> {
    let known: BTreeSet<&str> = rules
        .companies
        .companies
        .iter()
        .map(|company| company.id.as_str())
        .collect();
    match catalog
        .companies
        .keys()
        .find(|company| !known.contains(company.as_str()))
    {
        Some(company) => Err(ListError::Content(format!("{company} has no description"))),
        None => Ok(()),
    }
}

/// Returns the first moment at which a part of the list expires.
fn expiry(repository: &Repository) -> Result<Timestamp, ListError> {
    let first = [
        repository.root().signed.expires,
        repository.timestamp().signed.expires,
        repository.snapshot().signed.expires,
        repository.targets().signed.expires,
    ]
    .into_iter()
    .min()
    .map(|moment| moment.to_string())
    .unwrap_or_default();
    // `tough` uses an older version of the same library, so the value goes through its text.
    first
        .parse()
        .map_err(|_| ListError::Content(format!("{first} is not a moment")))
}

/// Guards a value that no code leaves half changed.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

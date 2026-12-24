//! All companies on the device.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::{fs, io};

use crate::company::{Company, CompanyError};
use crate::files::is_device;

/// The folder with one folder for each company.
///
/// Every copy shares the same locks. Windows does not replace or delete an open file, so a change of a
/// company waits until nobody reads it.
#[derive(Clone, Debug)]
pub struct Library {
    path: PathBuf,
    locks: Arc<Mutex<BTreeMap<String, Arc<RwLock<()>>>>>,
}

impl Library {
    /// Names the folder. It does not need to exist.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            locks: Arc::default(),
        }
    }

    /// Returns the folder itself.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Lists the identifiers of the companies that are complete, in order. A damaged company is also in
    /// the list, so that opening it can say what is wrong.
    ///
    /// # Errors
    ///
    /// Fails if the folder exists and cannot be read.
    pub fn companies(&self) -> io::Result<Vec<String>> {
        let mut companies = self.folders()?;
        companies.retain(|id| !matches!(Company::open(self.path.join(id)), Ok(None)));
        Ok(companies.into_iter().collect())
    }

    /// Lists every folder that can be the one of a company, also when it is not complete.
    ///
    /// # Errors
    ///
    /// Fails if the folder exists and cannot be read.
    pub fn folders(&self) -> io::Result<BTreeSet<String>> {
        let entries = match fs::read_dir(&self.path) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
            Err(error) => return Err(error),
        };
        let mut names = BTreeSet::new();
        for entry in entries {
            let entry = entry?;
            if let Ok(name) = entry.file_name().into_string()
                && is_id(&name)
                && entry.file_type()?.is_dir()
            {
                names.insert(name);
            }
        }
        Ok(names)
    }

    /// Reads a company. It does not change until the job ends.
    ///
    /// # Errors
    ///
    /// Fails if the company is not on the device or its list of files is damaged.
    pub fn read<T>(&self, id: &str, job: impl FnOnce(&Company) -> T) -> Result<T, CompanyError> {
        let missing = || CompanyError::Missing(id.to_owned());
        let folder = self.folder(id).ok_or_else(missing)?;
        let lock = self.lock(id);
        let _reading = lock.read().unwrap_or_else(PoisonError::into_inner);
        Ok(job(&Company::open(folder)?.ok_or_else(missing)?))
    }

    /// Changes the folder of a company while nobody reads it.
    ///
    /// # Errors
    ///
    /// Fails if the text is not an identifier.
    pub fn change<T>(&self, id: &str, job: impl FnOnce(&Path) -> T) -> Result<T, CompanyError> {
        let folder = self
            .folder(id)
            .ok_or_else(|| CompanyError::Missing(id.to_owned()))?;
        let lock = self.lock(id);
        let _changing = lock.write().unwrap_or_else(PoisonError::into_inner);
        Ok(job(&folder))
    }

    /// Returns the folder of a company, or none if the text cannot be an identifier. The text can come
    /// from a web address, so it must not lead outside the library.
    #[must_use]
    pub fn folder(&self, id: &str) -> Option<PathBuf> {
        is_id(id).then(|| self.path.join(id))
    }

    fn lock(&self, id: &str) -> Arc<RwLock<()>> {
        let mut locks = self.locks.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(locks.entry(id.to_owned()).or_default())
    }
}

/// Tells whether a text is an identifier, such as `aapl` or `brk-b`.
#[must_use]
pub fn is_id(text: &str) -> bool {
    !is_device(text)
        && text.starts_with(|first: char| first.is_ascii_lowercase())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identifier_stays_inside_the_library() {
        let library = Library::new("data");
        assert_eq!(
            library.folder("brk-b"),
            Some(PathBuf::from("data").join("brk-b"))
        );
        for id in [
            "", "..", "a/b", "a\\b", "AAPL", "/etc", "-a", "a.b", "a:b", "nul",
        ] {
            assert!(library.folder(id).is_none(), "{id}");
        }
    }

    #[test]
    fn a_missing_library_is_empty() {
        let library =
            Library::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("no-such-folder"));
        assert_eq!(library.companies().expect("no error"), Vec::<String>::new());
    }
}

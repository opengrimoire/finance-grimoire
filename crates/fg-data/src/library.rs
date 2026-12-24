//! All companies on the device.

use std::path::PathBuf;
use std::{fs, io};

use crate::company::CompanyFolder;
use crate::files::is_device;

/// The folder with one folder for each company.
#[derive(Clone, Debug)]
pub struct Library(PathBuf);

impl Library {
    /// Names the folder. It does not need to exist.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// Lists the identifiers of the companies that have data, in order.
    ///
    /// # Errors
    ///
    /// Fails if the folder exists and cannot be read.
    pub fn companies(&self) -> io::Result<Vec<String>> {
        let entries = match fs::read_dir(&self.0) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut names = Vec::new();
        for entry in entries {
            let name = entry?.file_name();
            if let Some(name) = name.to_str()
                && self
                    .company(name)
                    .is_some_and(|company| company.facts().is_file())
            {
                names.push(name.to_owned());
            }
        }
        names.sort();
        Ok(names)
    }

    /// Returns the folder of a company, or none if the text cannot be an identifier. The text can come
    /// from a web address, so it must not lead outside the library.
    #[must_use]
    pub fn company(&self, id: &str) -> Option<CompanyFolder> {
        is_id(id).then(|| CompanyFolder::new(self.0.join(id)))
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
        let company = library.company("brk-b").expect("a valid identifier");
        assert_eq!(company.path(), PathBuf::from("data").join("brk-b"));
        for id in [
            "", "..", "a/b", "a\\b", "AAPL", "/etc", "-a", "a.b", "a:b", "nul",
        ] {
            assert!(library.company(id).is_none(), "{id}");
        }
    }

    #[test]
    fn a_missing_library_is_empty() {
        let library =
            Library::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("no-such-folder"));
        assert_eq!(library.companies().expect("no error"), Vec::<String>::new());
    }
}

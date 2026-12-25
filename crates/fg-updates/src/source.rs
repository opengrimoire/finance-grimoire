//! Where the data comes from, and the root that the app trusts from the start.

use serde::Deserialize;
use thiserror::Error;
use tough::schema::{RoleType, Root, Signed};
use url::Url;

use crate::TEST_MARK;
use crate::layout::{METADATA, TARGETS};
use fg_data::batch::batch_folder;

/// Folder of the page inside a source for tests.
const TEST_PAGE: &str = "page/";
/// Folder of the releases inside a source for tests. It has the form of GitHub.
const TEST_RELEASES: &str = "releases/download/";

/// Why a source cannot be used.
#[derive(Debug, Error)]
pub enum SourceError {
    /// The root is not one.
    #[error("the trusted root is not valid")]
    Root(#[from] serde_json::Error),
    /// The text of the addresses has another shape than expected.
    #[error("the addresses of the data are not valid")]
    Shape(#[from] toml::de::Error),
    /// An address is not one.
    #[error("{0} is not the address of a folder")]
    Address(String),
    /// Only a build with a root for tests can use another source.
    #[error("only a build with a test root can use another source")]
    NotForTests,
}

/// Addresses of the two folders, each with a slash at the end.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Addresses {
    /// The static page with the signed list.
    pub page: Url,
    /// The folder with one release for each batch.
    pub releases: Url,
    /// Hosts that the releases send a download to. Each one stands for the hosts below it too.
    pub downloads: Vec<String>,
}

impl Addresses {
    /// Reads the addresses from TOML.
    ///
    /// # Errors
    ///
    /// Fails if the text has another shape than expected or an address is not one of a folder.
    pub fn parse(text: &str) -> Result<Self, SourceError> {
        let addresses: Self = toml::from_str(text)?;
        for address in [&addresses.page, &addresses.releases] {
            if address.cannot_be_a_base() || !address.path().ends_with('/') {
                return Err(SourceError::Address(address.to_string()));
            }
        }
        Ok(addresses)
    }

    /// Returns the addresses inside a server for tests.
    ///
    /// # Errors
    ///
    /// Fails if the text is not the address of a folder.
    pub fn of_test_server(base: &str) -> Result<Self, SourceError> {
        let invalid = || SourceError::Address(base.to_owned());
        let base = Url::parse(base).map_err(|_| invalid())?;
        if base.cannot_be_a_base() || !base.path().ends_with('/') {
            return Err(invalid());
        }
        Ok(Self {
            page: base.join(TEST_PAGE).map_err(|_| invalid())?,
            releases: base.join(TEST_RELEASES).map_err(|_| invalid())?,
            downloads: Vec::new(),
        })
    }
}

/// A place with signed data.
#[derive(Clone, Debug)]
pub struct Source {
    root: Vec<u8>,
    version: u64,
    test: bool,
    addresses: Addresses,
}

impl Source {
    /// Joins the root, which the build chose, with the addresses.
    ///
    /// # Errors
    ///
    /// Fails if the root is damaged.
    pub fn new(root: Vec<u8>, addresses: Addresses) -> Result<Self, SourceError> {
        let parsed: Signed<Root> = serde_json::from_slice(&root)?;
        Ok(Self {
            version: parsed.signed.version.get(),
            test: parsed.signed._extra.contains_key(TEST_MARK),
            root,
            addresses,
        })
    }

    /// Uses a server on this device.
    ///
    /// # Errors
    ///
    /// Fails if the root is not one for tests, or if the text is not the address of a folder.
    pub fn with_test_server(mut self, base: &str) -> Result<Self, SourceError> {
        if !self.test {
            return Err(SourceError::NotForTests);
        }
        self.addresses = Addresses::of_test_server(base)?;
        Ok(self)
    }

    /// Tells whether the root was made for tests.
    #[must_use]
    pub fn is_test(&self) -> bool {
        self.test
    }

    /// Returns the address of the page with the signed list.
    #[must_use]
    pub fn page(&self) -> &Url {
        &self.addresses.page
    }

    /// Returns the hosts that the app uses for data, also after a redirect.
    #[must_use]
    pub fn hosts(&self) -> Vec<&str> {
        let mut hosts: Vec<&str> = [&self.addresses.page, &self.addresses.releases]
            .into_iter()
            .filter_map(Url::host_str)
            .chain(self.addresses.downloads.iter().map(String::as_str))
            .collect();
        hosts.dedup();
        hosts
    }

    /// Returns the folder with the signatures.
    ///
    /// # Errors
    ///
    /// Fails if the address of the page is not one of a folder.
    pub fn metadata(&self) -> Result<Url, SourceError> {
        folder(&self.addresses.page, METADATA)
    }

    /// Returns the folder with the signed files of the list.
    ///
    /// # Errors
    ///
    /// Fails if the address of the page is not one of a folder.
    pub fn targets(&self) -> Result<Url, SourceError> {
        folder(&self.addresses.page, TARGETS)
    }

    /// Returns the address of a data file.
    ///
    /// # Errors
    ///
    /// Fails if the name is not the plain name of a file. The catalog never has such a name.
    pub fn data_file(&self, batch: u32, name: &str) -> Result<Url, SourceError> {
        let release = folder(&self.addresses.releases, &batch_folder(batch))?;
        let file = release
            .join(name)
            .map_err(|_| SourceError::Address(name.to_owned()))?;
        if file.path().strip_prefix(release.path()) == Some(name) {
            Ok(file)
        } else {
            Err(SourceError::Address(name.to_owned()))
        }
    }

    /// Chooses between the root of the build and the last one that the app accepted.
    ///
    /// The accepted one is newer after a change of the publishing key. A new release of the app can bring a
    /// newer one, or one with another main key, which replaces everything that was accepted before.
    pub(crate) fn newest_root(&self, accepted: Option<&str>) -> Vec<u8> {
        let known = accepted.filter(|accepted| {
            let (Ok(own), Ok(known)) = (
                serde_json::from_slice::<Signed<Root>>(&self.root),
                serde_json::from_str::<Signed<Root>>(accepted),
            ) else {
                return false;
            };
            known.signed.version.get() > self.version
                && own
                    .signed
                    .keys(RoleType::Root)
                    .eq(known.signed.keys(RoleType::Root))
        });
        known.map_or_else(|| self.root.clone(), |known| known.as_bytes().to_vec())
    }
}

fn folder(base: &Url, name: &str) -> Result<Url, SourceError> {
    base.join(&format!("{name}/"))
        .map_err(|_| SourceError::Address(base.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_names_a_folder() {
        let text = |page: &str| {
            format!("page = \"{page}\"\nreleases = \"https://b.org/r/\"\ndownloads = []\n")
        };
        assert!(Addresses::parse(&text("https://a.org/data/")).is_ok());
        for page in ["https://a.org/data", "mailto:a@b.org", "a/b/"] {
            assert!(Addresses::parse(&text(page)).is_err(), "{page}");
            assert!(Addresses::of_test_server(page).is_err(), "{page}");
        }
    }

    #[test]
    fn the_addresses_of_the_repository_are_valid() {
        let text = include_str!("../../../data/source.toml");
        let addresses = Addresses::parse(text).expect("valid addresses");
        assert_eq!(addresses.page.scheme(), "https");
        assert_eq!(addresses.releases.scheme(), "https");
    }
}

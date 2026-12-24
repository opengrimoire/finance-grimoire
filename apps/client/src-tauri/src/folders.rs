//! Where the app stores its data, and where new data comes from.

use std::env;
use std::path::PathBuf;

use fg_updates::source::{Addresses, Source, SourceError};
use tauri::{AppHandle, Manager};

/// Name of the variable that lets a development build use another folder for all its data.
#[cfg(debug_assertions)]
const DATA_VARIABLE: &str = "FG_APP_DATA";
/// Name of the variable that lets a build with a test root use a server on this device.
const SERVER_VARIABLE: &str = "FG_TEST_SERVER";
/// A build with a test root never touches the data of a real one.
const TEST_FOLDER: &str = "test";

/// The root that the build script checked. It is empty in a development build without one.
const TRUSTED_ROOT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/root.json"));
const ADDRESSES: &str = include_str!("../../../../data/source.toml");

/// Folders of the app.
#[derive(Clone, Debug)]
pub struct Folders {
    /// Company data. All of it can be downloaded again.
    pub data: PathBuf,
    /// Choices of the user.
    pub user: PathBuf,
}

impl Folders {
    /// Finds the folders that the system gives to this app.
    ///
    /// # Errors
    ///
    /// Fails if the system does not name a folder for the data of apps.
    pub fn find(app: &AppHandle, source: Option<&Source>) -> tauri::Result<Self> {
        #[cfg(debug_assertions)]
        if let Some(folder) = env::var_os(DATA_VARIABLE).filter(|folder| !folder.is_empty()) {
            let folder = PathBuf::from(folder);
            return Ok(Self {
                user: folder.clone(),
                data: folder,
            });
        }
        let paths = app.path();
        let (data, user) = (paths.app_local_data_dir()?, paths.app_data_dir()?);
        Ok(if source.is_some_and(Source::is_test) {
            Self {
                data: data.join(TEST_FOLDER),
                user: user.join(TEST_FOLDER),
            }
        } else {
            Self { data, user }
        })
    }
}

/// Returns the place that this build gets its data from.
///
/// # Errors
///
/// Fails if the build has a damaged root or wrong addresses, or if the server for tests has no valid
/// address.
pub fn source() -> Result<Option<Source>, SourceError> {
    if TRUSTED_ROOT.is_empty() {
        return Ok(None);
    }
    let source = Source::new(TRUSTED_ROOT.to_vec(), Addresses::parse(ADDRESSES)?)?;
    match env::var(SERVER_VARIABLE) {
        Ok(server) if source.is_test() => source.with_test_server(&server).map(Some),
        _ => Ok(Some(source)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_addresses_of_the_repository_are_valid() {
        let addresses = Addresses::parse(ADDRESSES).expect("two folders");
        assert_eq!(addresses.page.scheme(), "https");
        assert_eq!(addresses.releases.scheme(), "https");
    }
}

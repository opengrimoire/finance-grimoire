//! Compares the files at the public addresses with the ones of the maintainer, over the same client as the
//! app.

use std::fs;
use std::path::{Path, PathBuf};

use fg_data::hash::sha256;
use fg_updates::source::{Addresses, Source, SourceError};
use fg_updates::web::{Web, WebError, WebSettings};
use thiserror::Error;
use url::Url;

use crate::pack::{PackError, Published};
use crate::signing::SigningError;
use crate::signing::root::newest_root;
use crate::signing::site::Site;

/// Name of the file with the public addresses, in the folder of the rules.
const ADDRESSES: &str = "source.toml";

/// Why the public files cannot be compared.
#[derive(Debug, Error)]
pub enum VerifyError {
    /// The local list cannot be read.
    #[error(transparent)]
    Pack(#[from] PackError),
    /// The local page cannot be read.
    #[error(transparent)]
    Signing(#[from] SigningError),
    /// The root or an address is not valid.
    #[error(transparent)]
    Source(#[from] SourceError),
    /// The client cannot start.
    #[error("the certificates of the system cannot be used: {0}")]
    Client(String),
    /// A local file cannot be read.
    #[error("{0} cannot be read: {1}")]
    File(PathBuf, std::io::Error),
    /// Public files are missing or different.
    #[error("{} of {all} files are not right:\n{}", .wrong.len(), .wrong.join("\n"))]
    Different {
        /// How many files were compared.
        all: usize,
        /// The address of each wrong file, with the reason.
        wrong: Vec<String>,
    },
}

/// The public side of the data.
#[derive(Debug)]
pub struct Public {
    source: Source,
    web: Web,
}

impl Public {
    /// Reads the public addresses and the newest root of the page.
    ///
    /// # Errors
    ///
    /// Fails if the page has no root, if an address is not valid, or if a `server` is given for a real root.
    pub fn new(rules: &Path, page: &Site, server: Option<&str>) -> Result<Self, VerifyError> {
        let (_, root) =
            newest_root(&page.metadata())?.ok_or_else(|| SigningError::NoRoot(page.metadata()))?;
        let addresses = Addresses::parse(&text(&rules.join(ADDRESSES))?)?;
        let mut source = Source::new(read(&root)?, addresses)?;
        if let Some(server) = server {
            source = source.with_test_server(server)?;
        }
        let settings = WebSettings {
            loopback: source.is_test(),
            ..WebSettings::default()
        };
        let web = Web::new(settings, &source.hosts())
            .map_err(|error| VerifyError::Client(error.to_string()))?;
        Ok(Self { source, web })
    }

    /// Checks the size and the hash of every data file that the catalog names. Returns how many there are.
    ///
    /// # Errors
    ///
    /// Fails if a file is missing or different.
    pub async fn check_files(&self, published: &Published) -> Result<usize, VerifyError> {
        let catalog = published.catalog()?;
        let mut result = Comparison::default();
        for batch in catalog.companies.values().flatten() {
            for file in &batch.files {
                let address = self.source.data_file(batch.number, &file.name)?;
                self.compare(&mut result, &address, file.size, &file.sha256)
                    .await;
            }
        }
        result.finish()
    }

    /// Checks that every file of the local page is public with the same content. Returns how many there
    /// are.
    ///
    /// # Errors
    ///
    /// Fails if a file is missing or different. A page that was just uploaded can need some minutes.
    pub async fn check_page(&self, page: &Site) -> Result<usize, VerifyError> {
        let mut result = Comparison::default();
        for (folder, public) in [
            (page.metadata(), self.source.metadata()?),
            (page.targets(), self.source.targets()?),
        ] {
            for (name, path) in files(&folder)? {
                let content = read(&path)?;
                let address = public.join(&name).map_err(|_| SourceError::Address(name))?;
                self.compare(
                    &mut result,
                    &address,
                    content.len() as u64,
                    &sha256(&content),
                )
                .await;
            }
        }
        result.finish()
    }

    async fn compare(&self, result: &mut Comparison, address: &Url, size: u64, hash: &str) {
        let limit = usize::try_from(size).unwrap_or(usize::MAX);
        result.all += 1;
        let reason = match self.web.read(address, limit).await {
            Ok(content) if content.len() as u64 == size && sha256(&content) == hash => return,
            Ok(_) | Err(WebError::TooLong(_)) => format!("{address} has another content"),
            Err(error) => error.to_string(),
        };
        result.wrong.push(reason);
    }
}

#[derive(Default)]
struct Comparison {
    all: usize,
    wrong: Vec<String>,
}

impl Comparison {
    fn finish(self) -> Result<usize, VerifyError> {
        if self.wrong.is_empty() {
            return Ok(self.all);
        }
        Err(VerifyError::Different {
            all: self.all,
            wrong: self.wrong,
        })
    }
}

/// Lists the files of a folder by name.
fn files(folder: &Path) -> Result<Vec<(String, PathBuf)>, VerifyError> {
    let failed = |error| VerifyError::File(folder.to_owned(), error);
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        files.push((name, entry.path()));
    }
    files.sort();
    Ok(files)
}

fn read(path: &Path) -> Result<Vec<u8>, VerifyError> {
    fs::read(path).map_err(|error| VerifyError::File(path.to_owned(), error))
}

fn text(path: &Path) -> Result<String, VerifyError> {
    fs::read_to_string(path).map_err(|error| VerifyError::File(path.to_owned(), error))
}

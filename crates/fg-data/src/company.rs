//! The folder of one company on the device.

use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::files::is_device;

/// Largest page that the app opens. A compressed file can claim any size, so it needs a limit.
const MAX_PAGE_BYTES: u64 = 128 * 1024 * 1024;
const VIEWER_STYLE: &str = include_str!("viewer_style.css");

/// Why the page of a filing could not be opened.
#[derive(Debug, Error)]
pub enum PageError {
    /// The name cannot be the name of a filing or of a document.
    #[error("the name of the page is not valid")]
    Name,
    /// The file is missing or damaged.
    #[error("the page cannot be read")]
    Read(#[from] io::Error),
    /// The page is larger than the app accepts.
    #[error("the page is too large")]
    TooLarge,
}

/// A document of a filing that the app can show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    /// Name of the file at the SEC.
    pub name: String,
    /// Type that the filing gives, for example `10-K` or `EX-13`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Address of the original at the SEC.
    pub url: String,
    /// Hash of the original.
    pub sha256: String,
    /// Size of the original in bytes.
    pub size: u64,
}

/// A filing with the documents that the app can show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filing {
    /// Identifier of the filer at the SEC.
    pub cik: i64,
    /// Identifier of the filing.
    pub accession: String,
    /// For example `10-K`.
    pub form: String,
    /// Day on which it became public.
    pub filed: jiff::civil::Date,
    /// Last day of the period that it reports.
    pub period: jiff::civil::Date,
    /// The main document comes first.
    pub documents: Vec<Document>,
}

/// Paths of the files of one company.
#[derive(Clone, Debug)]
pub struct CompanyFolder(PathBuf);

impl CompanyFolder {
    /// Names the folder. It does not need to exist.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// Returns the folder itself.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Returns the file with all facts.
    #[must_use]
    pub fn facts(&self) -> PathBuf {
        self.0.join("facts.parquet")
    }

    /// Returns the file with the lines of each statement.
    #[must_use]
    pub fn lines(&self) -> PathBuf {
        self.0.join("lines.parquet")
    }

    /// Returns the list of filings.
    #[must_use]
    pub fn filings(&self) -> PathBuf {
        self.0.join("filings.json")
    }

    /// Reads the list of filings, with the newest first.
    ///
    /// # Errors
    ///
    /// Fails if the file is missing or has another shape than expected.
    pub fn read_filings(&self) -> Result<Vec<Filing>, io::Error> {
        let mut filings: Vec<Filing> =
            serde_json::from_reader(BufReader::new(File::open(self.filings())?))?;
        filings.sort_by(|a, b| (b.filed, &b.accession).cmp(&(a.filed, &a.accession)));
        Ok(filings)
    }

    /// Returns the compressed page of one document.
    ///
    /// # Errors
    ///
    /// Fails if a name could lead outside the folder. The names can come from a web address.
    pub fn page(&self, accession: &str, document: &str) -> Result<PathBuf, PageError> {
        if !is_accession(accession) || !is_file_name(document) {
            return Err(PageError::Name);
        }
        Ok(self
            .0
            .join("pages")
            .join(accession)
            .join(format!("{document}.zst")))
    }

    /// Reads a page and adds the style of the marker.
    ///
    /// # Errors
    ///
    /// Fails if the page does not exist, is damaged or is too large.
    pub fn read_page(&self, accession: &str, document: &str) -> Result<Vec<u8>, PageError> {
        let file = File::open(self.page(accession, document)?)?;
        let mut page = Vec::new();
        zstd::Decoder::new(file)?
            .take(MAX_PAGE_BYTES + 1)
            .read_to_end(&mut page)?;
        if u64::try_from(page.len()).map_or(true, |size| size > MAX_PAGE_BYTES) {
            return Err(PageError::TooLarge);
        }
        Ok(with_viewer_style(page))
    }
}

/// Adds our style at the end of the head. A clean page has exactly one, and it comes first.
fn with_viewer_style(page: Vec<u8>) -> Vec<u8> {
    const END: &[u8] = b"</head>";
    let Some(position) = page.windows(END.len()).position(|part| part == END) else {
        return page;
    };
    let style = format!("<style>{VIEWER_STYLE}</style>");
    let mut styled = Vec::with_capacity(page.len() + style.len());
    styled.extend_from_slice(&page[..position]);
    styled.extend_from_slice(style.as_bytes());
    styled.extend_from_slice(&page[position..]);
    styled
}

/// Tells whether a text has the form `0000320193-26-000026`.
#[must_use]
pub fn is_accession(name: &str) -> bool {
    name.len() == 20
        && name
            .bytes()
            .enumerate()
            .all(|(position, byte)| match position {
                10 | 13 => byte == b'-',
                _ => byte.is_ascii_digit(),
            })
}

/// Tells whether a text is a plain file name on every system.
#[must_use]
pub fn is_file_name(name: &str) -> bool {
    // Windows drops a dot at the end, so two names could mean one file.
    !name.starts_with('.')
        && !name.ends_with('.')
        && !name.is_empty()
        && !is_device(name)
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCESSION: &str = "0000320193-26-000026";

    #[test]
    fn a_page_stays_inside_the_folder() {
        let folder = CompanyFolder::new("aapl");
        let page = folder
            .page(ACCESSION, "aapl-20260926.htm")
            .expect("a valid name");
        assert_eq!(
            page,
            Path::new("aapl/pages")
                .join(ACCESSION)
                .join("aapl-20260926.htm.zst")
        );
        for (accession, document) in [
            ("..", "a.htm"),
            ("0000320193-26-00002/", "a.htm"),
            (ACCESSION, ""),
            (ACCESSION, "../a.htm"),
            (ACCESSION, "..\\a.htm"),
            (ACCESSION, ".hidden"),
            (ACCESSION, "a.htm:stream"),
            (ACCESSION, "/etc/passwd"),
            (ACCESSION, "aux.htm"),
        ] {
            assert!(
                matches!(folder.page(accession, document), Err(PageError::Name)),
                "{document}"
            );
        }
    }

    #[test]
    fn the_style_goes_into_the_head() {
        let page = with_viewer_style(b"<html><head></head><body>&lt;/head></body></html>".to_vec());
        let page = String::from_utf8(page).expect("text");
        assert!(page.starts_with("<html><head><style>/* Added"), "{page}");
        assert!(
            page.ends_with("</style></head><body>&lt;/head></body></html>"),
            "{page}"
        );
    }
}

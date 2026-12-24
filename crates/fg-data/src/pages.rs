//! The file with the pages of a batch: a `tar` with one compressed page for each document.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek};
use std::path::Path;

use thiserror::Error;

/// Largest page that the app opens. A compressed file can claim any size, so it needs a limit.
const MAX_PAGE_BYTES: u64 = 128 * 1024 * 1024;
const VIEWER_STYLE: &str = include_str!("viewer_style.css");

/// Why the page of a filing could not be opened.
#[derive(Debug, Error)]
pub enum PageError {
    /// The company has no such filing or document.
    #[error("there is no such page")]
    Missing,
    /// The file is missing or damaged.
    #[error("the page cannot be read: {0}")]
    Read(#[from] io::Error),
    /// The page is larger than the app accepts.
    #[error("the page is too large")]
    TooLarge,
    /// The file has something that the catalog does not list, or a page is not there.
    #[error("the file of the pages has other content than the catalog: {0:?}")]
    Other(String),
}

/// Reads a page and adds the style of the marker.
///
/// # Errors
///
/// Fails if the file has no such page, is damaged, or the page is too large.
pub fn read_page(archive: &Path, name: &str) -> Result<Vec<u8>, PageError> {
    let mut archive = tar::Archive::new(BufReader::new(File::open(archive)?));
    for entry in archive.entries_with_seek()? {
        let entry = entry?;
        if entry.header().entry_type().is_file() && *entry.path_bytes() == *name.as_bytes() {
            return Ok(with_viewer_style(decompress(entry, MAX_PAGE_BYTES)?));
        }
    }
    Err(PageError::Missing)
}

/// Checks that a file has exactly the pages of the catalog, and nothing else.
///
/// The app never writes the entries as files, so a name cannot lead anywhere. A strange name is still a
/// reason to refuse the whole file.
///
/// # Errors
///
/// Fails if a page is missing, is there twice, or is not a plain file, or if the file is damaged.
pub fn check_pages(archive: impl Read + Seek, names: &[String]) -> Result<(), PageError> {
    let mut missing: BTreeSet<&[u8]> = names.iter().map(String::as_bytes).collect();
    let mut archive = tar::Archive::new(archive);
    for entry in archive.entries_with_seek()? {
        let entry = entry?;
        let name = entry.path_bytes();
        if !entry.header().entry_type().is_file() || !missing.remove(&*name) {
            return Err(PageError::Other(
                String::from_utf8_lossy(&name).into_owned(),
            ));
        }
    }
    match missing.first() {
        None => Ok(()),
        Some(name) => Err(PageError::Other(String::from_utf8_lossy(name).into_owned())),
    }
}

fn decompress(content: impl Read, limit: u64) -> Result<Vec<u8>, PageError> {
    let mut page = Vec::new();
    zstd::Decoder::new(content)?
        .take(limit + 1)
        .read_to_end(&mut page)?;
    if u64::try_from(page.len()).map_or(true, |size| size > limit) {
        return Err(PageError::TooLarge);
    }
    Ok(page)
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

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use tar::{Builder, EntryType, Header};

    use super::*;

    const PAGE: &str = "0000000001-26-000001/a.htm.zst";
    const OTHER: &str = "0000000001-26-000001/b.htm.zst";

    /// Joins entries. The name is written as it is, because a usual writer refuses a dangerous one.
    fn archive(entries: &[(&str, EntryType)]) -> Cursor<Vec<u8>> {
        let mut builder = Builder::new(Vec::new());
        for (name, kind) in entries {
            let mut header = Header::new_ustar();
            header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
            header.set_entry_type(*kind);
            header.set_size(3);
            header.set_cksum();
            builder.append(&header, &b"abc"[..]).expect("an entry");
        }
        Cursor::new(builder.into_inner().expect("a file"))
    }

    fn check(entries: &[(&str, EntryType)]) -> Result<(), PageError> {
        check_pages(archive(entries), &[PAGE.to_owned(), OTHER.to_owned()])
    }

    #[test]
    fn only_the_pages_of_the_catalog_are_accepted() {
        let file = EntryType::Regular;
        assert!(check(&[(PAGE, file), (OTHER, file)]).is_ok());
        for wrong in [
            "../b.htm.zst",
            "/etc/passwd",
            "0000000001-26-000001/B.htm.zst",
            "0000000001-26-000001\\b.htm.zst",
            "./0000000001-26-000001/b.htm.zst",
            PAGE,
        ] {
            let result = check(&[(PAGE, file), (wrong, file), (OTHER, file)]);
            assert!(matches!(result, Err(PageError::Other(name)) if name == wrong));
        }
        for kind in [EntryType::Symlink, EntryType::Link, EntryType::Directory] {
            assert!(check(&[(PAGE, file), (OTHER, kind)]).is_err());
        }
        let result = check(&[(PAGE, file)]);
        assert!(matches!(result, Err(PageError::Other(name)) if name == OTHER));
        assert!(check_pages(Cursor::new(vec![7; 2048]), &[PAGE.to_owned()]).is_err());
    }

    #[test]
    fn a_page_cannot_grow_without_limit() {
        let limit = 1000;
        for (size, good) in [(1000, true), (1001, false), (5_000_000, false)] {
            let small = zstd::encode_all(&vec![0; size][..], 1).expect("a compressed page");
            let result = decompress(&small[..], limit);
            assert_eq!(result.is_ok(), good, "{size}");
            assert!(good || matches!(result, Err(PageError::TooLarge)));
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

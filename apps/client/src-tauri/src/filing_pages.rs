//! Serves the pages of filings to a frame that can do nothing but show them.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use fg_data::company::CompanyError;
use fg_data::library::Library;
use fg_data::pages::{PageError, VIEWER_STYLE};
use fg_data::parts::Parts;
use fg_data::user::Language;
use tauri::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HeaderValue, REFERRER_POLICY,
    X_CONTENT_TYPE_OPTIONS,
};
use tauri::http::{Response, StatusCode};
use thiserror::Error;

/// Name of the protocol. Linux uses `filing://localhost/` and Windows `http://filing.localhost/`. The
/// policy of the window in `tauri.conf.json` allows both.
pub const PROTOCOL: &str = "filing";

/// The page is not trusted, even after it was cleaned. The policy stops scripts, network and forms, and
/// the empty `sandbox` also holds if the page is ever opened outside our frame.
const POLICY: &str = include_str!("../filing-policy.txt").trim_ascii();

/// Documents that stay in memory. The user often goes back and forth between the inputs of a number.
const KEPT: usize = 2;

/// Why a page cannot be shown.
#[derive(Debug, Error)]
pub enum FindError {
    /// The company is not on the device, or its list of files is damaged.
    #[error(transparent)]
    Company(#[from] CompanyError),
    /// The company has no such page, or the page is damaged.
    #[error(transparent)]
    Page(#[from] PageError),
}

/// A document that stays in memory, with its file, its filing and its name.
type Kept = ((PathBuf, String, String), Arc<Parts>);

/// The documents that were read last, cut into parts. A part takes a few milliseconds this way, and a large
/// document would take 100 for each one.
#[derive(Clone, Debug, Default)]
pub struct Pages(Arc<Mutex<VecDeque<Kept>>>);

impl Pages {
    /// Reads a document of a filing. A company that was removed has none, also when it is still in memory.
    ///
    /// # Errors
    ///
    /// Fails if the company or the document is not there or is damaged.
    pub fn find(
        &self,
        library: &Library,
        company: &str,
        accession: &str,
        document: &str,
    ) -> Result<Arc<Parts>, FindError> {
        let found = library.read(company, |company| {
            // A published file never changes, so the same path has the same document.
            let file = company.page_file(accession, document)?;
            let key = (file, accession.to_owned(), document.to_owned());
            if let Some(parts) = self.take(&key) {
                return Ok(parts);
            }
            let parts = Arc::new(Parts::new(company.read_page(accession, document)?));
            self.keep(key, &parts);
            Ok::<_, PageError>(parts)
        })?;
        Ok(found?)
    }

    fn take(&self, key: &(PathBuf, String, String)) -> Option<Arc<Parts>> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = kept.iter().position(|(other, _)| other == key)?;
        let found = kept.remove(at)?;
        let parts = Arc::clone(&found.1);
        kept.push_front(found);
        Some(parts)
    }

    fn keep(&self, key: (PathBuf, String, String), parts: &Arc<Parts>) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|(other, _)| *other != key);
        kept.push_front((key, Arc::clone(parts)));
        kept.truncate(KEPT);
    }
}

/// Answers a request for `/<company>/<accession>/<document>?part=<number>&language=<en or es>`. The first part
/// has the number 1.
#[must_use]
pub fn respond(
    pages: &Pages,
    library: &Library,
    path: &str,
    query: Option<&str>,
) -> Response<Vec<u8>> {
    match read(pages, library, path, query) {
        Ok(page) => response(
            StatusCode::OK,
            "text/html; charset=utf-8",
            page.into_bytes(),
        ),
        Err(status) => response(status, "text/plain; charset=utf-8", Vec::new()),
    }
}

fn read(
    pages: &Pages,
    library: &Library,
    path: &str,
    query: Option<&str>,
) -> Result<String, StatusCode> {
    let names: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let [company, accession, document] = names[..] else {
        return Err(StatusCode::NOT_FOUND);
    };
    let (part, language) = wanted(query.unwrap_or_default()).ok_or(StatusCode::NOT_FOUND)?;
    pages
        .find(library, company, accession, document)
        .map_err(|error| match error {
            FindError::Company(CompanyError::Missing(_)) | FindError::Page(PageError::Missing) => {
                StatusCode::NOT_FOUND
            }
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })?
        .render(part, language, VIEWER_STYLE)
        .ok_or(StatusCode::NOT_FOUND)
}

/// Reads the part, counted from 0, and the language of the links between parts.
fn wanted(query: &str) -> Option<(usize, Language)> {
    let (mut part, mut language) = (0, Language::En);
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        match pair.split_once('=')? {
            ("part", number) => part = number.parse::<usize>().ok()?.checked_sub(1)?,
            ("language", "en") => language = Language::En,
            ("language", "es") => language = Language::Es,
            _ => return None,
        }
    }
    Some((part, language))
}

fn response(status: StatusCode, content_type: &'static str, body: Vec<u8>) -> Response<Vec<u8>> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    for (name, value) in [
        (CONTENT_TYPE, content_type),
        (CONTENT_SECURITY_POLICY, POLICY),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (REFERRER_POLICY, "no-referrer"),
        (CACHE_CONTROL, "no-store"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    const ACCESSION: &str = "0000320193-26-000026";

    #[test]
    fn the_policy_allows_nothing_but_styles() {
        let mut parts: Vec<&str> = POLICY.split(';').map(str::trim).collect();
        parts.sort_unstable();
        assert_eq!(
            parts,
            [
                "base-uri 'none'",
                "default-src 'none'",
                "form-action 'none'",
                "sandbox",
                "style-src 'unsafe-inline'",
            ]
        );
    }

    #[test]
    fn only_pages_of_filings_are_served() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/companies");
        let library = Library::new(fixtures);
        let pages = Pages::default();
        let ask = |path: &str, query| respond(&pages, &library, path, query);
        let page = format!("/aapl/{ACCESSION}/aapl-20260926.htm");

        let good = ask(&page, None);
        assert_eq!(good.status(), StatusCode::OK);
        assert!(good.body().trim_ascii_end().ends_with(b"</html>"));
        assert_eq!(good.headers()[CONTENT_TYPE], "text/html; charset=utf-8");

        for path in [
            "/".to_owned(),
            format!("/aapl/{ACCESSION}/none.htm"),
            format!("/aapl/{ACCESSION}/aapl-20260926.htm/"),
            format!("/none/{ACCESSION}/aapl-20260926.htm"),
            format!("/../aapl/{ACCESSION}/aapl-20260926.htm"),
            format!("/aapl/{ACCESSION}/..%2Faapl-20260926.htm"),
            format!("/aapl/{ACCESSION}/../{ACCESSION}/aapl-20260926.htm"),
        ] {
            let bad = ask(&path, None);
            assert_eq!(bad.status(), StatusCode::NOT_FOUND, "{path}");
            assert!(bad.body().is_empty());
            assert_eq!(bad.headers()[CONTENT_SECURITY_POLICY], POLICY);
        }

        let first = ask(&page, Some("part=1&language=en"));
        assert!(first.body() == good.body());
        let second = ask(&page, Some("part=2&language=es"));
        assert_eq!(second.status(), StatusCode::OK);
        assert!(String::from_utf8_lossy(second.body()).contains("<span>Parte 2 de "));
        for query in [
            "part=0",
            "part=99",
            "part=-1",
            "part=x",
            "part",
            "language=fr",
            "other=1",
        ] {
            let bad = ask(&page, Some(query));
            assert_eq!(bad.status(), StatusCode::NOT_FOUND, "{query}");
        }
    }

    #[test]
    fn only_the_last_documents_stay_in_memory() {
        let pages = Pages::default();
        let key = |name: &str| (PathBuf::from("file"), String::new(), name.to_owned());
        let parts = Arc::new(Parts::new(String::new()));
        for name in ["a", "b"] {
            pages.keep(key(name), &parts);
        }
        assert!(pages.take(&key("a")).is_some());
        pages.keep(key("c"), &parts);
        assert!(pages.take(&key("a")).is_some());
        assert!(pages.take(&key("b")).is_none());
    }
}

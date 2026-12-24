//! Serves the pages of filings to a frame that can do nothing but show them.

use fg_data::company::PageError;
use fg_data::library::Library;
use tauri::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HeaderValue, REFERRER_POLICY,
    X_CONTENT_TYPE_OPTIONS,
};
use tauri::http::{Response, StatusCode};

/// Name of the protocol. Linux uses `filing://localhost/` and Windows `http://filing.localhost/`. The
/// policy of the window in `tauri.conf.json` allows both.
pub const PROTOCOL: &str = "filing";

/// The page is not trusted, even after it was cleaned. The policy stops scripts, network and forms, and
/// the empty `sandbox` also holds if the page is ever opened outside our frame.
const POLICY: &str = include_str!("../filing-policy.txt").trim_ascii();

/// Answers a request for `/<company>/<accession>/<document>`.
#[must_use]
pub fn respond(library: &Library, path: &str) -> Response<Vec<u8>> {
    match read(library, path) {
        Ok(page) => response(StatusCode::OK, "text/html; charset=utf-8", page),
        Err(status) => response(status, "text/plain; charset=utf-8", Vec::new()),
    }
}

fn read(library: &Library, path: &str) -> Result<Vec<u8>, StatusCode> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let [company, accession, document] = parts[..] else {
        return Err(StatusCode::NOT_FOUND);
    };
    let folder = library.company(company).ok_or(StatusCode::NOT_FOUND)?;
    folder
        .read_page(accession, document)
        .map_err(|error| match error {
            PageError::Name => StatusCode::NOT_FOUND,
            PageError::Read(error) if error.kind() == std::io::ErrorKind::NotFound => {
                StatusCode::NOT_FOUND
            }
            PageError::Read(_) | PageError::TooLarge => StatusCode::INTERNAL_SERVER_ERROR,
        })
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
    use std::fs;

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
        let folder = std::env::temp_dir().join(format!("fg-pages-{}", std::process::id()));
        let pages = folder.join("aapl/pages").join(ACCESSION);
        fs::create_dir_all(&pages).expect("a folder");
        let page = zstd::encode_all(&b"<html><head></head><body>1</body></html>"[..], 1);
        fs::write(pages.join("a.htm.zst"), page.expect("a compressed page")).expect("a page");
        let library = Library::new(&folder);

        let good = respond(&library, &format!("/aapl/{ACCESSION}/a.htm"));
        assert_eq!(good.status(), StatusCode::OK);
        assert!(good.body().ends_with(b"<body>1</body></html>"));
        assert_eq!(good.headers()[CONTENT_TYPE], "text/html; charset=utf-8");

        for path in [
            "/".to_owned(),
            format!("/aapl/{ACCESSION}/b.htm"),
            format!("/aapl/{ACCESSION}/a.htm/"),
            format!("/../aapl/{ACCESSION}/a.htm"),
            format!("/aapl/{ACCESSION}/..%2Fa.htm"),
            format!("/aapl/{ACCESSION}/../{ACCESSION}/a.htm"),
        ] {
            let bad = respond(&library, &path);
            assert_eq!(bad.status(), StatusCode::NOT_FOUND, "{path}");
            assert!(bad.body().is_empty());
            assert_eq!(bad.headers()[CONTENT_SECURITY_POLICY], POLICY);
        }
    }
}

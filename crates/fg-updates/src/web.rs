//! The only way of the app to the network. Every address, also of a redirect, follows one rule.

use std::error::Error;
use std::time::Duration;

use reqwest::header::RANGE;
use reqwest::{Client, Response, StatusCode, redirect};
use thiserror::Error;
use url::{Host, Url};

/// Name of the app for the servers. It says nothing about the user.
const USER_AGENT: &str = "finance-grimoire";
/// A release at GitHub needs one redirect.
const MAX_REDIRECTS: usize = 5;

/// Why an address could not be read.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum WebError {
    /// The address, or one that a server named, is not a secure one or belongs to an unknown host.
    #[error("{0} is not an address that the app may use")]
    Address(String),
    /// There is no network, or the server does not answer, or the connection broke.
    #[error("{address} cannot be reached: {reason}")]
    Connection {
        /// The address that the app asked for.
        address: String,
        /// What happened.
        reason: String,
    },
    /// The server refused the request.
    #[error("{address} answered with the status {status}")]
    Status {
        /// The address that the app asked for.
        address: String,
        /// Status of HTTP.
        status: u16,
    },
    /// The answer is longer than it can be.
    #[error("the answer of {0} is too long")]
    TooLong(String),
    /// A server sends the app from one address to the next.
    #[error("{0} leads to too many other addresses")]
    Redirects(String),
}

impl WebError {
    /// Finds this error inside another one.
    #[must_use]
    pub fn inside<'a>(error: &'a (dyn Error + 'static)) -> Option<&'a Self> {
        let mut next = Some(error);
        while let Some(error) = next {
            if let Some(found) = error.downcast_ref() {
                return Some(found);
            }
            next = error.source();
        }
        None
    }

    /// Tells whether the file does not exist.
    #[must_use]
    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Status { status, .. } if *status == StatusCode::NOT_FOUND.as_u16())
    }
}

/// How the app uses the network.
#[derive(Clone, Copy, Debug)]
pub struct WebSettings {
    /// Accept plain HTTP from this device. Only a build with a test root may do this.
    pub loopback: bool,
    /// Longest time to find the server.
    pub connect: Duration,
    /// Longest time without any new byte.
    pub silence: Duration,
    /// Longest time for the whole list. A download of a company has no such limit.
    pub list: Duration,
}

impl Default for WebSettings {
    fn default() -> Self {
        Self {
            loopback: false,
            connect: Duration::from_secs(15),
            silence: Duration::from_secs(30),
            list: Duration::from_secs(120),
        }
    }
}

/// The client that all requests share.
#[derive(Clone, Debug)]
pub struct Web {
    client: Client,
    loopback: bool,
}

impl Web {
    /// Makes the client. A redirect can only lead to one of the hosts, or to a host below one of them.
    ///
    /// # Errors
    ///
    /// Fails if the certificates of the system cannot be used.
    pub fn new(settings: WebSettings, hosts: &[&str]) -> Result<Self, reqwest::Error> {
        let hosts: Vec<String> = hosts.iter().map(|&host| host.to_owned()).collect();
        let loopback = settings.loopback;
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .no_proxy()
            .referer(false)
            .connect_timeout(settings.connect)
            .read_timeout(settings.silence)
            .redirect(redirect::Policy::custom(move |attempt| {
                let first = attempt.previous().first().unwrap_or(attempt.url());
                if attempt.previous().len() > MAX_REDIRECTS {
                    let error = WebError::Redirects(first.to_string());
                    attempt.error(error)
                } else if is_allowed(attempt.url(), loopback) && is_known(attempt.url(), &hosts) {
                    attempt.follow()
                } else {
                    let error = WebError::Address(without_query(attempt.url()));
                    attempt.error(error)
                }
            }))
            .build()?;
        Ok(Self { client, loopback })
    }

    /// Asks for a file, from a position on. The caller checks the status.
    ///
    /// # Errors
    ///
    /// Fails if an address is not allowed or the server cannot be reached.
    pub async fn get(&self, address: &Url, from: u64) -> Result<Response, WebError> {
        if !is_allowed(address, self.loopback) {
            return Err(WebError::Address(without_query(address)));
        }
        let mut request = self.client.get(address.clone());
        if from > 0 {
            request = request.header(RANGE, format!("bytes={from}-"));
        }
        request
            .send()
            .await
            .map_err(|error| failure(address, &error))
    }

    /// Reads a small file completely.
    ///
    /// # Errors
    ///
    /// Fails if [`Web::get`] fails, the status is not 200, the connection breaks, or the file is longer
    /// than the limit.
    pub async fn read(&self, address: &Url, limit: usize) -> Result<Vec<u8>, WebError> {
        let mut response = self.get(address, 0).await?;
        if response.status() != StatusCode::OK {
            return Err(WebError::Status {
                address: address.to_string(),
                status: response.status().as_u16(),
            });
        }
        let mut content = Vec::new();
        while let Some(part) = response
            .chunk()
            .await
            .map_err(|error| failure(address, &error))?
        {
            if content.len() + part.len() > limit {
                return Err(WebError::TooLong(address.to_string()));
            }
            content.extend_from_slice(&part);
        }
        Ok(content)
    }
}

/// Accepts HTTPS, and plain HTTP only from this device in a build for tests.
fn is_allowed(address: &Url, loopback: bool) -> bool {
    let has_login = !address.username().is_empty() || address.password().is_some();
    let is_here = match address.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        // A name can lead to any device.
        Some(Host::Domain(_)) | None => false,
    };
    match address.scheme() {
        "https" => !has_login && address.host().is_some(),
        "http" => !has_login && loopback && is_here,
        _ => false,
    }
}

/// Tells whether an address belongs to one of the hosts, or to a host below one of them.
fn is_known(address: &Url, hosts: &[String]) -> bool {
    address.host_str().is_some_and(|host| {
        hosts.iter().any(|known| {
            host.strip_suffix(known.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        })
    })
}

/// Turns an error of the client into one of ours. The cause says more than the first sentence.
pub(crate) fn failure(address: &Url, error: &reqwest::Error) -> WebError {
    if let Some(found) = WebError::inside(error) {
        return found.clone();
    }
    let mut reason = error.to_string();
    let mut next = error.source();
    while let Some(cause) = next {
        reason = cause.to_string();
        next = cause.source();
    }
    WebError::Connection {
        address: address.to_string(),
        reason,
    }
}

/// The address of a redirect can have a temporary key after the question mark.
fn without_query(address: &Url) -> String {
    let mut address = address.clone();
    address.set_query(None);
    address.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_only_uses_secure_addresses() {
        let cases = [
            ("https://example.org/a", true, true),
            ("http://127.0.0.1:8080/a", false, true),
            ("http://[::1]:8080/a", false, true),
            ("http://localhost:8080/a", false, false),
            ("http://example.org/a", false, false),
            ("http://127.0.0.1.example.org/", false, false),
            ("http://a@127.0.0.1/", false, false),
            ("https://a:b@example.org/", false, false),
            ("file:///etc/passwd", false, false),
            ("ftp://127.0.0.1/", false, false),
        ];
        for (address, release, test) in cases {
            let url = Url::parse(address).expect("an address");
            assert_eq!(is_allowed(&url, false), release, "{address}");
            assert_eq!(is_allowed(&url, true), test, "{address}");
        }
    }

    #[test]
    fn a_redirect_stays_at_the_known_hosts() {
        let hosts = ["example.org".to_owned(), "127.0.0.1".to_owned()];
        let cases = [
            ("https://example.org/a", true),
            ("https://files.example.org/a", true),
            ("http://127.0.0.1:8080/a", true),
            ("https://badexample.org/a", false),
            ("https://example.org.example.com/a", false),
            ("https://org/a", false),
        ];
        for (address, known) in cases {
            let url = Url::parse(address).expect("an address");
            assert_eq!(is_known(&url, &hosts), known, "{address}");
        }
    }

    #[test]
    fn a_temporary_key_is_not_shown() {
        let url = Url::parse("http://example.org/file?key=secret").expect("an address");
        assert_eq!(without_query(&url), "http://example.org/file");
    }
}

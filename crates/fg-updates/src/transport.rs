//! How `tough` gets the files of the list: from the network, or from what is already here.

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use futures_core::Stream;
use tough::{Bytes, Transport, TransportError, TransportErrorKind, TransportStream, async_trait};
use url::Url;

use crate::list::{ListError, lock};
use crate::web::{Web, WebError};

/// Files of the list by name. No two of them share a name, because each has a version or a hash in it.
pub(crate) type Files = BTreeMap<String, String>;

/// Largest file of a list. The catalog of the first 20 companies has 0.3 MB.
const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;
/// The only file that has always the same name.
const TIMESTAMP: &str = "timestamp.json";

/// A stream with one content.
struct Once(Option<Bytes>);

impl Stream for Once {
    type Item = Result<Bytes, TransportError>;

    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.take().map(Ok))
    }
}

fn once(content: Vec<u8>) -> TransportStream {
    Box::pin(Once(Some(Bytes::from(content))))
}

/// Returns the last part of an address.
fn name(address: &Url) -> &str {
    address
        .path_segments()
        .and_then(|mut parts| parts.next_back())
        .unwrap_or_default()
}

/// Reads files that are already here, and nothing else.
#[derive(Clone, Debug)]
pub(crate) struct Memory(pub(crate) Arc<Files>);

#[async_trait]
impl Transport for Memory {
    async fn fetch(&self, address: Url) -> Result<TransportStream, TransportError> {
        match self.0.get(name(&address)) {
            Some(text) => Ok(once(text.clone().into_bytes())),
            None => Err(TransportError::new(
                TransportErrorKind::FileNotFound,
                address,
            )),
        }
    }
}

/// Downloads files and remembers them. A file that is already here is not downloaded again.
#[derive(Clone, Debug)]
pub(crate) struct Recorder {
    web: Web,
    folders: [Url; 2],
    here: Arc<Files>,
    seen: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
}

impl Recorder {
    pub(crate) fn new(web: Web, metadata: &Url, targets: &Url, here: Files) -> Self {
        Self {
            web,
            folders: [metadata.clone(), targets.clone()],
            here: Arc::new(here),
            seen: Arc::default(),
        }
    }

    /// Returns all files that were used, except the roots.
    pub(crate) fn files(&self) -> Result<Files, ListError> {
        lock(&self.seen)
            .iter()
            .filter(|(name, _)| !name.ends_with(".root.json"))
            .map(|(name, content)| {
                let text = String::from_utf8(content.clone())
                    .map_err(|_| ListError::Content(format!("{name} is not a text")))?;
                Ok((name.clone(), text))
            })
            .collect()
    }
}

#[async_trait]
impl Transport for Recorder {
    async fn fetch(&self, address: Url) -> Result<TransportStream, TransportError> {
        let name = name(&address).to_owned();
        // Names come from signed files, and this keeps them inside the two folders in any case.
        if !self
            .folders
            .iter()
            .any(|folder| folder.join(&name).is_ok_and(|inside| inside == address))
        {
            return Err(failure(&address, WebError::Address(address.to_string())));
        }
        let content = match self.here.get(&name).filter(|_| name != TIMESTAMP) {
            Some(text) => text.clone().into_bytes(),
            None => self
                .web
                .read(&address, MAX_FILE_BYTES)
                .await
                .map_err(|error| failure(&address, error))?,
        };
        lock(&self.seen).insert(name, content.clone());
        Ok(once(content))
    }
}

fn failure(address: &Url, error: WebError) -> TransportError {
    let kind = if error.is_missing() {
        TransportErrorKind::FileNotFound
    } else {
        TransportErrorKind::Other
    };
    TransportError::new_with_cause(kind, address, error)
}

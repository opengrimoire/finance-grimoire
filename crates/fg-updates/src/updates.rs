//! The list of data that the app uses now, and how it gets a new one.

use std::io;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use fg_data::rules::{Rules, RulesError};
use jiff::Timestamp;
use serde::Serialize;
use tokio::sync::{Mutex, OnceCell};

use crate::device::DeviceLock;
use crate::list::{List, ListError, ListStore};
use crate::source::Source;
use crate::web::{Web, WebError, WebSettings};

/// Folder of the list inside the data of the app.
const LIST: &str = "list";
/// File that shows which copy of the app may change the data.
const LOCK: &str = "lock";

/// Why the app could not get new data. The interface has a text for each kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// The build has no trusted root, so it cannot check any data.
    NoSource,
    /// Another copy of the app is open and may change the data.
    OtherApp,
    /// The server cannot be reached.
    Connection,
    /// The server answers, but not with the data.
    Server,
    /// The newest list of the server has expired.
    Expired,
    /// The server has an older list than this device.
    Older,
    /// A signature is not valid, or a file is not the one that was signed.
    Signature,
    /// The data needs a newer version of the app.
    NewerApp,
    /// The list is signed, and it is still not usable.
    Content,
    /// The device cannot store or read a file.
    Disk,
    /// The device has no room for the files.
    Space,
    /// The key that signed the list was replaced, and there is no newer list yet.
    Revoked,
    /// A file on the device changed, so the app removed it. It can be downloaded again.
    Damaged,
}

impl From<&io::Error> for Problem {
    fn from(error: &io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::Space,
            _ => Self::Disk,
        }
    }
}

impl From<&WebError> for Problem {
    fn from(error: &WebError) -> Self {
        match error {
            WebError::Connection { .. } => Self::Connection,
            WebError::Address(_)
            | WebError::Status { .. }
            | WebError::TooLong(_)
            | WebError::Redirects(_) => Self::Server,
        }
    }
}

impl From<&ListError> for Problem {
    fn from(error: &ListError) -> Self {
        match error {
            ListError::Web(error) => error.into(),
            ListError::Source(_) => Self::NoSource,
            ListError::Expired => Self::Expired,
            ListError::Older => Self::Older,
            ListError::Signature(_) => Self::Signature,
            ListError::NewerApp => Self::NewerApp,
            ListError::Content(_) => Self::Content,
            ListError::Disk(_) => Self::Disk,
        }
    }
}

/// What the interface shows about the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ListState {
    /// The list on this device, if there is one.
    pub list: Option<ListSummary>,
    /// What happened at the last try to get a new list.
    pub problem: Option<Problem>,
}

/// The list on this device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ListSummary {
    /// It grows with every signature.
    pub version: u64,
    /// The moment until which the list is good.
    pub expires: Timestamp,
    /// That moment is over.
    pub expired: bool,
    /// The key of the list was replaced, so nothing may be downloaded with it.
    pub revoked: bool,
}

#[derive(Debug, Default)]
struct Current {
    list: Option<Arc<List>>,
    problem: Option<Problem>,
}

/// The only owner of the list. The app has one.
#[derive(Debug)]
pub struct Updates {
    source: Option<(ListStore, Web)>,
    device: DeviceLock,
    built_in: Arc<Rules>,
    current: RwLock<Current>,
    turn: Mutex<()>,
    /// Longest time to get a list.
    patience: Duration,
    /// Set when this app read the list while no other copy could change it.
    caught_up: OnceCell<()>,
}

impl Updates {
    /// Opens the last good list. A problem with it is a part of the state, because the app also works
    /// without a list. A build without a trusted root has no source.
    ///
    /// # Errors
    ///
    /// Fails only if the build itself is wrong.
    pub async fn open(
        folder: impl Into<PathBuf>,
        source: Option<Source>,
        settings: WebSettings,
    ) -> Result<Self, RulesError> {
        let folder = folder.into();
        let device = DeviceLock::new(folder.join(LOCK));
        let mut current = Current::default();
        let source = match source {
            Some(source) => {
                let settings = WebSettings {
                    loopback: source.is_test(),
                    ..settings
                };
                match Web::new(settings, &source.hosts()) {
                    Ok(web) => Some((ListStore::new(folder.join(LIST), source), web)),
                    Err(error) => {
                        eprintln!("the network cannot be used: {error}");
                        None
                    }
                }
            }
            None => None,
        };
        match &source {
            Some((store, _)) => match store.open().await {
                Ok(list) => current.list = list.map(Arc::new),
                Err(error) => {
                    eprintln!("{error}");
                    current.problem = Some((&error).into());
                }
            },
            None => current.problem = Some(Problem::NoSource),
        }
        Ok(Self {
            source,
            device,
            built_in: Arc::new(Rules::built_in()?),
            current: RwLock::new(current),
            turn: Mutex::new(()),
            patience: settings.list,
            caught_up: OnceCell::new(),
        })
    }

    /// Returns the last good list.
    #[must_use]
    pub fn list(&self) -> Option<Arc<List>> {
        self.read(|current| current.list.clone())
    }

    /// Returns the rules of the last good list, or the ones of this build.
    #[must_use]
    pub fn rules(&self) -> Arc<Rules> {
        self.list().map_or_else(
            || Arc::clone(&self.built_in),
            |list| Arc::clone(&list.rules),
        )
    }

    /// Describes the list and the last try to get a new one.
    #[must_use]
    pub fn state(&self) -> ListState {
        let now = Timestamp::now();
        self.read(|current| ListState {
            list: current.list.as_ref().map(|list| ListSummary {
                version: list.version,
                expires: list.expires,
                expired: list.expires <= now,
                revoked: list.revoked,
            }),
            problem: current.problem,
        })
    }

    /// Asks the source for a new list. The last good one stays when this fails.
    pub async fn refresh(&self) -> ListState {
        // Two requests at the same time would use the same folder.
        let turn = self.turn.lock().await;
        let result = self.fetch().await;
        {
            let mut current = self.current.write().unwrap_or_else(PoisonError::into_inner);
            match result {
                Ok(list) => {
                    *current = Current {
                        list: Some(Arc::new(list)),
                        problem: None,
                    }
                }
                Err(problem) => current.problem = Some(problem),
            }
        }
        drop(turn);
        self.state()
    }

    async fn fetch(&self) -> Result<List, Problem> {
        let (store, web) = self.source.as_ref().ok_or(Problem::NoSource)?;
        self.may_change()?;
        self.catch_up().await;
        let Ok(result) = tokio::time::timeout(self.patience, store.refresh(web)).await else {
            eprintln!("the server needs too long for the list of data");
            return Err(Problem::Connection);
        };
        match result {
            Ok(list) => Ok(list),
            Err(error) => {
                eprintln!("{error}");
                // The answer can have a new root that refuses the list in use.
                self.reopen(store).await;
                Err((&error).into())
            }
        }
    }

    /// Reads the list again after another copy of the app closed, because that copy could have a newer
    /// one. This happens once. Returns whether it happened now.
    pub(crate) async fn catch_up(&self) -> bool {
        let Some((store, _)) = &self.source else {
            return false;
        };
        if self.caught_up.initialized() || self.may_change().is_err() {
            return false;
        }
        let mut is_now = false;
        self.caught_up
            .get_or_init(|| async {
                self.reopen(store).await;
                is_now = true;
            })
            .await;
        is_now
    }

    /// Uses the list as it is on the device now. One that cannot be read changes nothing.
    async fn reopen(&self, store: &ListStore) {
        match store.open().await {
            Ok(Some(list)) => {
                let mut current = self.current.write().unwrap_or_else(PoisonError::into_inner);
                current.list = Some(Arc::new(list));
            }
            Ok(None) => {}
            Err(error) => eprintln!("{error}"),
        }
    }

    /// Returns the source and the way to it.
    pub(crate) fn source(&self) -> Result<(&Source, &Web), Problem> {
        let (store, web) = self.source.as_ref().ok_or(Problem::NoSource)?;
        Ok((store.source(), web))
    }

    /// Fails if this app may not change the data on the device.
    pub(crate) fn may_change(&self) -> Result<(), Problem> {
        match self.device.is_ours() {
            Ok(true) => Ok(()),
            Ok(false) => Err(Problem::OtherApp),
            Err(error) => {
                eprintln!("the data of the app cannot be locked: {error}");
                Err(Problem::Disk)
            }
        }
    }

    fn read<T>(&self, look: impl FnOnce(&Current) -> T) -> T {
        look(&self.current.read().unwrap_or_else(PoisonError::into_inner))
    }
}

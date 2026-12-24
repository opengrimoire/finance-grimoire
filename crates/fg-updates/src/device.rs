//! Two copies of the app can be open. Only one of them may change the data on the device.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::list::lock;

/// The right to change the data. The app that gets it first keeps it until it closes.
#[derive(Debug)]
pub struct DeviceLock {
    path: PathBuf,
    held: Mutex<Option<File>>,
}

impl DeviceLock {
    /// Names the file. It does not need to exist.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            held: Mutex::new(None),
        }
    }

    /// Tells whether this app may change the data. It tries again each time that it may not.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be made.
    pub fn is_ours(&self) -> io::Result<bool> {
        let mut held = lock(&self.held);
        if held.is_some() {
            return Ok(true);
        }
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&self.path)?;
        match file.try_lock() {
            Ok(()) => {
                *held = Some(file);
                Ok(true)
            }
            Err(TryLockError::WouldBlock) => Ok(false),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}

//! Keys and signatures of the published list. The keys never leave the machine of the maintainer.

pub mod keys;
pub mod password;
pub mod root;
pub mod site;

use std::num::NonZeroU64;
use std::path::PathBuf;

use fg_data::rules::RulesError;
use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;
use thiserror::Error;

use crate::pack::PackError;
use crate::prepare::PrepareError;

/// Version of The Update Framework that the metadata follows.
const SPECIFICATION: &str = "1.0.0";
const HOURS_OF_A_DAY: i64 = 24;

/// How long signatures are valid.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    /// Days for the list.
    pub list_days: u32,
    /// Days for the root.
    pub root_days: u32,
}

/// Returns the time some days after another one, as text with whole seconds.
///
/// # Errors
///
/// Fails if the time is outside the calendar.
pub fn expiry(now: Timestamp, days: u32) -> Result<String, SigningError> {
    let later = now
        .checked_add(SignedDuration::from_hours(i64::from(days) * HOURS_OF_A_DAY))
        .map_err(|_| SigningError::Date)?;
    Ok(later.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
}

/// Why something was not signed.
#[derive(Debug, Error)]
pub enum SigningError {
    /// A file cannot be read or written.
    #[error(transparent)]
    File(#[from] PrepareError),
    /// The published files are not right.
    #[error(transparent)]
    Pack(#[from] PackError),
    /// A file with rules is not right.
    #[error(transparent)]
    Rules(#[from] RulesError),
    /// The framework refuses to sign or to read.
    #[error("{0}")]
    Framework(#[from] Box<tough::error::Error>),
    /// The metadata is not valid.
    #[error("{0} is not valid: {1}")]
    Metadata(PathBuf, serde_json::Error),
    /// Text that cannot become JSON.
    #[error("the metadata cannot be written: {0}")]
    Json(#[from] serde_json::Error),
    /// A key already has this name. A key is never replaced.
    #[error("{0} already exists. Choose another name.")]
    KeyExists(PathBuf),
    /// The file is not an encrypted key.
    #[error("{0} is not an encrypted key")]
    NotAKey(PathBuf),
    /// The password does not open the key.
    #[error("the password is wrong, or the key is damaged")]
    Password,
    /// A new password is too short.
    #[error("the password needs at least {0} characters")]
    ShortPassword(usize),
    /// Both typed passwords differ.
    #[error("the two passwords are not equal")]
    OtherPassword,
    /// The password cannot be typed or read.
    #[error("the password cannot be read: {0}")]
    Input(std::io::Error),
    /// The random numbers of the system failed, or a key has an unknown form.
    #[error("the key cannot be made")]
    Make,
    /// The main key did not sign the root that exists.
    #[error("this is not the main key of the newest root")]
    OtherMainKey,
    /// The publishing key is not in the root.
    #[error("this is not the publishing key of the newest root")]
    OtherPublishingKey,
    /// One key cannot have both jobs.
    #[error("the main key and the publishing key must be different")]
    SameKey,
    /// Test keys and real keys never sign for each other.
    #[error("a root for tests and a real root cannot follow each other")]
    TestAndReal,
    /// There is no root to sign for.
    #[error("{0} has no root. Make one with the main key first.")]
    NoRoot(PathBuf),
    /// The time is outside the calendar.
    #[error("the date of expiry is not valid")]
    Date,
    /// The version cannot rise.
    #[error("there is no higher version")]
    Version,
    /// A file of the list is not the one of the rules.
    #[error("{0} changed after the last pack. Run pack again.")]
    OldRules(String),
    /// A file of the list changed after the review.
    #[error("{0} changed after the summary. Nothing was signed. Run the command again.")]
    NotReviewed(String),
    /// A data file is not the one of the catalog.
    #[error("{0} is not the file that the catalog names")]
    OtherFile(PathBuf),
    /// A signed batch must stay as it is.
    #[error("{0} was signed before with other files")]
    ChangedBatch(String),
    /// The numbers of batches went back.
    #[error("the catalog knows {now} batches, but {signed} were signed. Use the newest catalog.")]
    OldCatalog {
        /// Last batch of the catalog.
        now: u32,
        /// Last batch that was signed.
        signed: u32,
    },
    /// Filings would disappear for everybody.
    #[error("{0} signed filings are missing. Sign with --withdraw if this is on purpose.")]
    Withdrawn(usize),
    /// The signed files do not open again.
    #[error("{0} is not in the signed list")]
    Missing(String),
}

impl From<tough::error::Error> for SigningError {
    fn from(error: tough::error::Error) -> Self {
        Self::Framework(Box::new(error))
    }
}

/// Returns the version after another one.
fn next(version: u64) -> Result<NonZeroU64, SigningError> {
    version
        .checked_add(1)
        .and_then(NonZeroU64::new)
        .ok_or(SigningError::Version)
}

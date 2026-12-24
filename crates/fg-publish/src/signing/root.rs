//! The root names the publishing key. Only the main key signs it, and the app trusts it from the start.

use std::collections::HashMap;
use std::fs;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

use aws_lc_rs::rand::SystemRandom;
use fg_updates::TEST_MARK;
use fg_updates::layout::root_name;
use tough::editor::signed::SignedRole;
use tough::key_source::KeySource;
use tough::schema::key::Key;
use tough::schema::{KeyHolder, RoleKeys, RoleType, Root, Signed};

use super::keys::SecretKey;
use super::{SPECIFICATION, SigningError, next};
use crate::prepare::{PrepareError, read, write};

/// Roles that the publishing key signs.
const LIST_ROLES: [RoleType; 3] = [RoleType::Targets, RoleType::Snapshot, RoleType::Timestamp];

/// Returns the path of the newest root of a folder, or nothing if it has none.
///
/// # Errors
///
/// Fails if the folder exists and cannot be read.
pub fn newest_root(folder: &Path) -> Result<Option<(u64, PathBuf)>, SigningError> {
    let version = newest(folder, |name| name.strip_suffix(".root.json"))?;
    Ok(version.map(|version| (version, folder.join(root_name(version)))))
}

/// Returns the highest number that the names of a folder have.
pub(super) fn newest(
    folder: &Path,
    number: impl Fn(&str) -> Option<&str>,
) -> Result<Option<u64>, SigningError> {
    if !folder.exists() {
        return Ok(None);
    }
    let failed = |source| PrepareError::File {
        path: folder.to_owned(),
        source,
    };
    let mut highest = None;
    for entry in fs::read_dir(folder).map_err(failed)? {
        let name = entry.map_err(failed)?.file_name();
        let version = name.to_str().and_then(&number);
        highest = highest.max(version.and_then(|version| version.parse().ok()));
    }
    Ok(highest)
}

/// Reads a root.
///
/// # Errors
///
/// Fails if the file cannot be read or is something else.
pub fn read_root(path: &Path) -> Result<Root, SigningError> {
    let signed: Signed<Root> = serde_json::from_slice(&read(path)?)
        .map_err(|error| SigningError::Metadata(path.to_owned(), error))?;
    Ok(signed.signed)
}

/// Tells whether a root was made for tests.
#[must_use]
pub fn is_test(root: &Root) -> bool {
    root._extra.contains_key(TEST_MARK)
}

/// Tells whether a key can sign for a role of the root.
#[must_use]
pub(super) fn has_role(root: &Root, role: RoleType, key: &Key) -> bool {
    root.keys(role).any(|known| known == key)
}

/// Signs the next root, which names one publishing key. The older roots of the folder stay.
///
/// A new publishing key makes the last one useless for everybody who gets this root.
///
/// # Errors
///
/// Fails if the main key is not the one of the older root, if both keys are the same, or if a root for
/// tests and a real one would follow each other.
pub async fn sign_root(
    folder: &Path,
    main: &SecretKey,
    publishing: &Key,
    expires: &str,
    test: bool,
) -> Result<PathBuf, SigningError> {
    let main_key = main.public()?;
    if main_key == *publishing {
        return Err(SigningError::SameKey);
    }
    let version = match newest_root(folder)? {
        Some((version, path)) => {
            let last = read_root(&path)?;
            if is_test(&last) != test {
                return Err(SigningError::TestAndReal);
            }
            if !has_role(&last, RoleType::Root, &main_key) {
                return Err(SigningError::OtherMainKey);
            }
            next(version)?
        }
        None => NonZeroU64::MIN,
    };
    let role = |key: &Key| {
        Ok::<_, SigningError>(RoleKeys {
            keyids: vec![key.key_id().map_err(|_| SigningError::Make)?],
            threshold: NonZeroU64::MIN,
            _extra: HashMap::new(),
        })
    };
    let mut roles = HashMap::from([(RoleType::Root, role(&main_key)?)]);
    for list_role in LIST_ROLES {
        roles.insert(list_role, role(publishing)?);
    }
    let mut keys = HashMap::new();
    for key in [&main_key, publishing] {
        keys.insert(
            key.key_id().map_err(|_| SigningError::Make)?,
            key.to_owned(),
        );
    }
    let mut extra = HashMap::new();
    if test {
        extra.insert(TEST_MARK.to_owned(), true.into());
    }
    let root = Root {
        spec_version: SPECIFICATION.to_owned(),
        consistent_snapshot: true,
        version,
        expires: expires.parse().map_err(|_| SigningError::Date)?,
        keys,
        roles,
        _extra: extra,
    };
    let holder = KeyHolder::Root(root.clone());
    let sources: [Box<dyn KeySource>; 1] = [Box::new(main.clone())];
    let signed = SignedRole::new(root, &holder, &sources, &SystemRandom::new()).await?;
    let path = folder.join(root_name(version.get()));
    write(&path, signed.buffer())?;
    Ok(path)
}

//! Private keys as encrypted files.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::Ed25519KeyPair;
use pkcs8::der::Decode;
use pkcs8::{EncryptedPrivateKeyInfoRef, LineEnding, PrivateKeyInfoRef, SecretDocument};
use tough::async_trait;
use tough::key_source::KeySource;
use tough::schema::key::Key;
use tough::sign::{Sign, parse_keypair};

use super::SigningError;
use crate::prepare::{PrepareError, read};

/// First line of an encrypted key.
const LABEL: &str = "ENCRYPTED PRIVATE KEY";
/// Ending of the file with the public half.
const PUBLIC: &str = "public.json";

/// A private key in memory. It is erased when it goes away.
#[derive(Clone)]
pub struct SecretKey(SecretDocument);

impl fmt::Debug for SecretKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretKey")
    }
}

impl SecretKey {
    /// Makes a new Ed25519 key.
    ///
    /// # Errors
    ///
    /// Fails if the system has no random numbers.
    pub fn make() -> Result<Self, SigningError> {
        let document =
            Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| SigningError::Make)?;
        SecretDocument::try_from(document.as_ref())
            .map(Self)
            .map_err(|_| SigningError::Make)
    }

    /// Opens an encrypted key.
    ///
    /// # Errors
    ///
    /// Fails if the file is not an encrypted key or the password is wrong.
    pub fn open(path: &Path, password: &str) -> Result<Self, SigningError> {
        let not_a_key = || SigningError::NotAKey(path.to_owned());
        let text = String::from_utf8(read(path)?).map_err(|_| not_a_key())?;
        let (label, document) = SecretDocument::from_pem(&text).map_err(|_| not_a_key())?;
        if label != LABEL {
            return Err(not_a_key());
        }
        EncryptedPrivateKeyInfoRef::from_der(document.as_bytes())
            .map_err(|_| not_a_key())?
            .decrypt(password)
            .map(Self)
            .map_err(|_| SigningError::Password)
    }

    /// Writes the key with a password, and its public half beside it. It never replaces a file.
    ///
    /// Returns the path of the public half.
    ///
    /// # Errors
    ///
    /// Fails if a file exists or cannot be written.
    pub fn save(&self, path: &Path, password: &str) -> Result<PathBuf, SigningError> {
        let public = path.with_extension(PUBLIC);
        if public.exists() {
            return Err(SigningError::KeyExists(public));
        }
        let text = PrivateKeyInfoRef::from_der(self.0.as_bytes())
            .map_err(|_| SigningError::Make)?
            .encrypt(password)
            .map_err(|_| SigningError::Make)?
            .to_pem(LABEL, LineEnding::LF)
            .map_err(|_| SigningError::Make)?;
        create(path, text.as_bytes(), true)?;
        create(&public, &serde_json::to_vec_pretty(&self.public()?)?, false)?;
        Ok(public)
    }

    /// Returns the public half.
    ///
    /// # Errors
    ///
    /// Fails if the key has an unknown form.
    pub fn public(&self) -> Result<Key, SigningError> {
        Ok(parse_keypair(self.0.as_bytes())
            .map_err(|_| SigningError::Make)?
            .tuf_key())
    }
}

/// Reads the public half of a key.
///
/// # Errors
///
/// Fails if the file cannot be read or is something else.
pub fn read_public(path: &Path) -> Result<Key, SigningError> {
    serde_json::from_slice(&read(path)?)
        .map_err(|error| SigningError::Metadata(path.to_owned(), error))
}

/// Writes a new file. Only its owner can read a private one.
fn create(path: &Path, content: &[u8], private: bool) -> Result<(), SigningError> {
    let failed = |error: io::Error| match error.kind() {
        io::ErrorKind::AlreadyExists => SigningError::KeyExists(path.to_owned()),
        _ => SigningError::File(PrepareError::File {
            path: path.to_owned(),
            source: error,
        }),
    };
    if let Some(folder) = path.parent().filter(|one| !one.as_os_str().is_empty()) {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut file = options.open(path).map_err(failed)?;
    file.write_all(content).map_err(failed)?;
    file.sync_all().map_err(failed)
}

type SourceError = Box<dyn std::error::Error + Send + Sync + 'static>;

#[async_trait]
impl KeySource for SecretKey {
    async fn as_sign(&self) -> Result<Box<dyn Sign>, SourceError> {
        Ok(Box::new(parse_keypair(self.0.as_bytes())?))
    }

    async fn write(&self, _value: &str, _key_id_hex: &str) -> Result<(), SourceError> {
        Err("a key is only written with its password".into())
    }
}

//! Hashes of published files.

use std::fmt::Write;
use std::io::{self, Read};

use sha2::{Digest, Sha256};

const BUFFER: usize = 64 * 1024;

/// Returns the SHA-256 of a content as lowercase hexadecimal digits.
#[must_use]
pub fn sha256(content: &[u8]) -> String {
    digits(&Sha256::digest(content))
}

/// Returns the SHA-256 of a file without holding all of it in memory.
///
/// # Errors
///
/// Fails if the file cannot be read.
pub fn sha256_of(mut content: impl Read) -> io::Result<String> {
    let mut hash = Sha256::new();
    let mut buffer = vec![0; BUFFER];
    loop {
        match content.read(&mut buffer)? {
            0 => return Ok(digits(&hash.finalize())),
            read => hash.update(&buffer[..read]),
        }
    }
}

fn digits(hash: &[u8]) -> String {
    let mut text = String::new();
    for byte in hash {
        // Writing to a text cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_the_one_of_the_standard() {
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(b"abc"), expected);
        assert_eq!(sha256_of(&b"abc"[..]).expect("a hash"), expected);
    }
}

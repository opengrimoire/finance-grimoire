//! Writing files and checking their names in the same way on every system.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

/// Names that Windows keeps for devices, with any extension.
const DEVICES: [&str; 4] = ["aux", "con", "nul", "prn"];
/// Devices with a number, such as `com1`.
const NUMBERED_DEVICES: [&str; 2] = ["com", "lpt"];

/// Writes a file so that a crash or a power cut leaves the old content or the new one. A failed write leaves no other
/// file behind.
///
/// # Errors
///
/// Fails if the folder or the file cannot be written.
pub fn write_atomically(path: &Path, content: &[u8]) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new(""));
    if !folder.as_os_str().is_empty() {
        fs::create_dir_all(folder)?;
    }
    let mut partial = path.as_os_str().to_owned();
    partial.push(format!(".{}.part", std::process::id()));
    let written = write_and_rename(Path::new(&partial), path, content);
    if written.is_err() {
        // The error of the write says more than one of this step.
        drop(fs::remove_file(&partial));
    }
    written
}

fn write_and_rename(partial: &Path, path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = File::create(partial)?;
    file.write_all(content)?;
    file.sync_all()?;
    drop(file);
    fs::rename(partial, path)
}

/// Tells whether Windows reads a name as a device instead of a file.
pub(crate) fn is_device(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    DEVICES.contains(&stem.as_str())
        || NUMBERED_DEVICES.iter().any(|device| {
            stem.strip_prefix(device).is_some_and(|rest| {
                rest.len() == 1 && rest.bytes().all(|byte| byte.is_ascii_digit())
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_are_not_files() {
        for name in ["aux.htm", "CON", "nul.tar.gz", "com1", "LPT9.htm"] {
            assert!(is_device(name), "{name}");
        }
        for name in ["auxiliary.htm", "cost", "com", "com10", "a.con"] {
            assert!(!is_device(name), "{name}");
        }
    }

    #[test]
    fn a_new_content_replaces_the_old_one() {
        let folder = std::env::temp_dir().join(format!("fg-files-{}", std::process::id()));
        let path = folder.join("a/b.json");
        for content in ["old and longer", "new"] {
            write_atomically(&path, content.as_bytes()).expect("a written file");
            assert_eq!(fs::read_to_string(&path).expect("a file"), content);
        }
        let files = fs::read_dir(folder.join("a")).expect("a folder").count();
        assert_eq!(files, 1, "nothing half done remains");
        // A folder with the name of the file stops the last step.
        fs::create_dir(folder.join("a/c.json")).expect("a folder");
        assert!(write_atomically(&folder.join("a/c.json"), b"new").is_err());
        let files = fs::read_dir(folder.join("a")).expect("a folder").count();
        assert_eq!(files, 2, "a failed write leaves nothing");
        fs::remove_dir_all(folder).expect("the folder can go");
    }
}

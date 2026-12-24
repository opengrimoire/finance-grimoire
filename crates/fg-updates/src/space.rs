//! Free space on the disk of the app.

use std::io;
use std::path::Path;

/// Tells whether a folder has room for some more bytes. The folder must exist.
///
/// # Errors
///
/// Fails if the system does not answer.
#[cfg(unix)]
pub fn has_room(folder: &Path, bytes: u64) -> io::Result<bool> {
    let disk = rustix::fs::statvfs(folder)?;
    Ok(disk.f_bavail.saturating_mul(disk.f_frsize) >= bytes)
}

/// Tells whether a folder has room for some more bytes. The folder must exist.
///
/// The standard library cannot ask Windows for the free space, so this reserves it for a moment.
///
/// # Errors
///
/// Fails if the system does not answer.
#[cfg(not(unix))]
pub fn has_room(folder: &Path, bytes: u64) -> io::Result<bool> {
    let path = folder.join(format!("space.{}.part", std::process::id()));
    let file = std::fs::File::create(&path)?;
    let reserved = file.set_len(bytes);
    drop(file);
    std::fs::remove_file(&path)?;
    match reserved {
        Ok(()) => Ok(true),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::StorageFull
                    | io::ErrorKind::QuotaExceeded
                    | io::ErrorKind::FileTooLarge
                    | io::ErrorKind::InvalidInput
            ) =>
        {
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_has_room_for_one_byte_and_not_for_everything() {
        let folder = std::env::temp_dir();
        assert!(has_room(&folder, 1).expect("an answer"));
        assert!(!has_room(&folder, i64::MAX.unsigned_abs()).expect("an answer"));
    }
}

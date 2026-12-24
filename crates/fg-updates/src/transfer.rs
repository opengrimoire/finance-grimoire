//! Gets one file. What arrives stays on the device, so a later try goes on from there.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use fg_data::batch::{Batch, DataFile, FileKind};
use fg_data::pages::{PageError, check_pages};
use reqwest::header::CONTENT_RANGE;
use reqwest::{Response, StatusCode};
use url::Url;

use crate::shelf::{is_right, partial, remove};
use crate::updates::Problem;
use crate::web::{Web, WebError, failure};

/// Why a try ended before the file was complete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Break {
    /// Another try can help.
    Lost(Problem),
    /// Another try gives the same.
    Final(Problem),
}

impl From<io::Error> for Break {
    fn from(error: io::Error) -> Self {
        eprintln!("a download cannot be stored: {error}");
        Self::Final((&error).into())
    }
}

impl From<WebError> for Break {
    fn from(error: WebError) -> Self {
        eprintln!("{error}");
        let problem = (&error).into();
        match error {
            WebError::Connection { .. } => Self::Lost(problem),
            _ => Self::Final(problem),
        }
    }
}

/// What a complete file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The file is the signed one, and it has its name now.
    Right,
    /// The content is wrong, and the file is gone.
    Wrong,
}

/// Receives the rest of a file. The caller can stop waiting at any moment.
///
/// It always asks the original address. The one behind a redirect is only good for some minutes.
///
/// Returns whether the file has bytes from an earlier try.
pub async fn receive(
    web: &Web,
    address: &Url,
    folder: &Path,
    file: &DataFile,
    progress: impl Fn(u64),
) -> Result<bool, Break> {
    let path = partial(folder, file);
    let mut have = match fs::metadata(&path) {
        Ok(found) if found.len() <= file.size => found.len(),
        Ok(_) => {
            remove(&path)?;
            0
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
        Err(error) => return Err(error.into()),
    };
    if have == file.size {
        return Ok(true);
    }
    let mut response = web.get(address, have).await?;
    if !continues(&response, address, have)? {
        remove(&path)?;
        have = 0;
    }
    let is_resumed = have > 0;
    let mut target = File::options().create(true).append(true).open(&path)?;
    progress(have);
    while let Some(part) = response
        .chunk()
        .await
        .map_err(|error| failure(address, &error))?
    {
        have = have.saturating_add(part.len() as u64);
        if have > file.size {
            eprintln!("{address} is longer than the signed file");
            drop(target);
            remove(&path)?;
            return Err(Break::Final(Problem::Signature));
        }
        target.write_all(&part)?;
        progress(have);
    }
    if have < file.size {
        eprintln!("{address} ended too early");
        return Err(Break::Lost(Problem::Connection));
    }
    Ok(is_resumed)
}

/// Tells whether an answer goes on after the bytes on the device. Otherwise it starts again.
fn continues(response: &Response, address: &Url, have: u64) -> Result<bool, Break> {
    let status = response.status();
    let failed = WebError::Status {
        address: address.to_string(),
        status: status.as_u16(),
    };
    match status {
        StatusCode::OK => Ok(false),
        StatusCode::PARTIAL_CONTENT => {
            let start = response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|range| range.to_str().ok())
                .and_then(|range| {
                    range
                        .strip_prefix("bytes ")?
                        .split('-')
                        .next()?
                        .parse()
                        .ok()
                });
            if have > 0 && start == Some(have) {
                Ok(true)
            } else {
                eprintln!("{address} answered with another part than the one that was asked for");
                Err(Break::Final(Problem::Server))
            }
        }
        StatusCode::REQUEST_TIMEOUT | StatusCode::TOO_MANY_REQUESTS => {
            eprintln!("{failed}");
            Err(Break::Lost(Problem::Server))
        }
        _ if status.is_server_error() => {
            eprintln!("{failed}");
            Err(Break::Lost(Problem::Server))
        }
        _ => Err(failed.into()),
    }
}

/// Checks a file that has all its bytes, and gives it its name. It reads the whole file, so it does not
/// belong on a thread that answers others.
pub fn finish(folder: &Path, batch: &Batch, file: &DataFile) -> Result<Verdict, Break> {
    let path = partial(folder, file);
    if !is_right(&path, file)? {
        eprintln!("{} is not the signed file", file.name);
        remove(&path)?;
        return Ok(Verdict::Wrong);
    }
    let content = File::options().read(true).write(true).open(&path)?;
    if file.kind == FileKind::Pages
        && let Err(error) = check_pages(&content, &batch.page_names())
    {
        eprintln!("{}: {error}", file.name);
        drop(content);
        remove(&path)?;
        return Err(match error {
            PageError::Read(error) => error.into(),
            _ => Break::Final(Problem::Content),
        });
    }
    // The name says that the content was checked, so the content must be on the disk before it.
    content.sync_all()?;
    drop(content);
    fs::rename(&path, folder.join(&file.name))?;
    Ok(Verdict::Right)
}

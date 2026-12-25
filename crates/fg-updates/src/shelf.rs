//! The files of one company on the device, next to the ones that the list has.
//!
//! Every change happens while nobody reads the company. The caller holds its lock.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use fg_data::batch::{Batch, DataFile, SCHEMA_VERSION, is_file_of};
use fg_data::company::{Company, CompanyError};
use fg_data::hash::sha256;

use crate::updates::Problem;

/// End of the name of a file that is not complete.
const PARTIAL: &str = ".part";
/// Empty file that is there while the user wants the company and does not have it. It lets a download go on
/// after the app was closed.
const WANTED: &str = "wanted";

/// A file that the device does not have yet, or not completely.
#[derive(Clone, Debug)]
pub struct Pending {
    /// The batch that has it.
    pub batch: u32,
    /// The file as the list describes it.
    pub file: DataFile,
    /// How many of its bytes are on the device.
    pub done: u64,
}

/// What the device has of a company.
#[derive(Clone, Debug, Default)]
pub struct Stock {
    /// The company is complete and can be opened.
    pub ready: bool,
    /// The device has exactly the batches of the list.
    pub current: bool,
    /// The user asked for the company, and it is not complete.
    pub wanted: bool,
    /// Bytes of the installed files.
    pub used: u64,
    /// Changes with the installed files.
    pub revision: String,
    /// Files of the list that do not belong to the open company.
    pub pending: Vec<Pending>,
}

impl Stock {
    /// Bytes of all pending files.
    pub fn size(&self) -> u64 {
        self.pending.iter().map(|one| one.file.size).sum()
    }

    /// Bytes of them that are on the device.
    pub fn done(&self) -> u64 {
        self.pending.iter().map(|one| one.done).sum()
    }

    /// The first file that needs a download.
    pub fn next(&self) -> Option<&Pending> {
        self.pending.iter().find(|one| one.done < one.file.size)
    }
}

/// The folder of one company.
#[derive(Clone, Debug)]
pub struct Shelf<'a> {
    company: &'a str,
    folder: &'a Path,
}

impl<'a> Shelf<'a> {
    pub fn new(company: &'a str, folder: &'a Path) -> Self {
        Self { company, folder }
    }

    /// Compares the device with the batches of the list. Only sizes count here, so it is quick.
    pub fn look(&self, batches: Option<&[Batch]>) -> Stock {
        let installed = match Company::open(self.folder) {
            Ok(installed) => installed,
            // A newer app made it. This one says so when it opens the company, and changes nothing.
            Err(CompanyError::Newer) => {
                return Stock {
                    ready: true,
                    current: true,
                    ..Stock::default()
                };
            }
            Err(error) => {
                eprintln!("{} is damaged: {error}", self.company);
                None
            }
        };
        let own = installed.as_ref().map_or(&[][..], Company::batches);
        let ready = installed.is_some()
            && own
                .iter()
                .flat_map(|batch| &batch.files)
                .all(|file| self.length(&file.name) == Some(file.size));
        let batches = batches.unwrap_or(own);
        let has = |file: &DataFile| ready && own.iter().any(|batch| batch.files.contains(file));
        let pending = batches
            .iter()
            .flat_map(|batch| batch.files.iter().map(|file| (batch.number, file)))
            .filter(|(_, file)| !has(file))
            .map(|(batch, file)| Pending {
                batch,
                file: file.clone(),
                done: self.done(file),
            })
            .collect();
        Stock {
            ready,
            used: own
                .iter()
                .flat_map(|batch| &batch.files)
                .filter_map(|file| self.length(&file.name))
                .sum(),
            revision: sha256(
                own.iter()
                    .flat_map(|batch| &batch.files)
                    .map(|file| file.sha256.as_str())
                    .collect::<String>()
                    .as_bytes(),
            ),
            current: ready && own == batches,
            wanted: self.folder.join(WANTED).exists(),
            pending,
        }
    }

    fn length(&self, name: &str) -> Option<u64> {
        let file = fs::metadata(self.folder.join(name)).ok()?;
        file.is_file().then_some(file.len())
    }

    fn done(&self, file: &DataFile) -> u64 {
        if self.length(&file.name) == Some(file.size) {
            return file.size;
        }
        // A partial file with all bytes still needs its check, so it is never the whole.
        self.length(&partial_name(&file.name))
            .map_or(0, |size| size.min(file.size.saturating_sub(1)))
    }

    /// Remembers that the user wants the company.
    pub fn want(&self) -> io::Result<()> {
        fs::create_dir_all(self.folder)?;
        File::create(self.folder.join(WANTED)).map(drop)
    }

    /// Checks all files and shows them as one company. Then it removes the ones that it replaces.
    ///
    /// A file that is not right is removed, so the next try downloads it again.
    pub fn install(&self, batches: &[Batch]) -> Result<(), Problem> {
        for file in batches.iter().flat_map(|batch| &batch.files) {
            let path = self.folder.join(&file.name);
            if !file.is_at(&path).map_err(|error| self.failed(&error))? {
                eprintln!("{} changed on this device", path.display());
                remove(&path).map_err(|error| self.failed(&error))?;
                return Err(Problem::Disk);
            }
        }
        Company::install(self.folder, batches.to_vec()).map_err(|error| match error {
            CompanyError::File(error) => self.failed(&error),
            other => {
                eprintln!("{}: {other}", self.company);
                Problem::Content
            }
        })?;
        // The company is there now. What cannot be removed goes at the next start.
        if let Err(error) = remove(&self.folder.join(WANTED)).and_then(|()| self.clean(None)) {
            self.failed(&error);
        }
        Ok(())
    }

    /// Stops the use of withdrawn batches. The other ones stay, and a company without any goes.
    ///
    /// With `is_offered`, the list still has the company, so a company that goes comes again by itself.
    pub fn withdraw(
        &self,
        is_withdrawn: impl Fn(&Batch) -> bool,
        is_offered: bool,
    ) -> Result<(), Problem> {
        // A damaged company cannot be opened, and a newer app takes care of its own ones.
        let Ok(Some(installed)) = Company::open(self.folder) else {
            return Ok(());
        };
        let own = installed.batches();
        let kept: Vec<Batch> = own
            .iter()
            .filter(|one| !is_withdrawn(one))
            .cloned()
            .collect();
        if kept.len() == own.len() {
            return Ok(());
        }
        eprintln!("{} loses a batch that was withdrawn", self.company);
        // Prices alone are not a company.
        if !kept.iter().all(Batch::is_only_prices) {
            return self.install(&kept);
        }
        // The wish comes first, so a stop in the middle does not lose it.
        let removed = if is_offered { self.want() } else { Ok(()) };
        removed
            .and_then(|()| Company::uninstall(self.folder))
            .map_err(|error| self.failed(&error))
    }

    /// Forgets a download that is not complete. A company that is there stays.
    pub fn discard(&self) -> io::Result<()> {
        remove(&self.folder.join(WANTED))?;
        self.clean(None)
    }

    /// Removes the company. It disappears first, and then its files go.
    pub fn remove(&self) -> io::Result<()> {
        remove(&self.folder.join(WANTED))?;
        Company::uninstall(self.folder)?;
        self.clean(None)
    }

    /// Checks the files of the company and removes the ones that are not right, so they come again.
    /// Tells whether there were any.
    pub fn repair(&self) -> io::Result<bool> {
        let mut is_damaged = false;
        let installed = Company::open(self.folder).map_err(io::Error::other)?;
        for file in installed
            .iter()
            .flat_map(Company::batches)
            .flat_map(|batch| &batch.files)
        {
            let path = self.folder.join(&file.name);
            if !file.is_at(&path)? {
                eprintln!("{} changed on this device", path.display());
                remove(&path)?;
                is_damaged = true;
            }
        }
        Ok(is_damaged)
    }

    /// Removes files that nothing uses, and an empty folder. It leaves every name that the app does not
    /// know.
    ///
    /// `coming` has the batches of a download that goes on later.
    pub fn clean(&self, coming: Option<&[Batch]>) -> io::Result<()> {
        let installed = match Company::open(self.folder) {
            Err(CompanyError::Newer) => return Ok(()),
            Err(CompanyError::File(error)) => return Err(error),
            // A damaged list protects nothing, and its files come again.
            Err(_) => None,
            Ok(installed) => installed,
        };
        let entries = match fs::read_dir(self.folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            entries => entries?,
        };
        let used: BTreeSet<&str> = installed
            .iter()
            .flat_map(Company::batches)
            .chain(coming.unwrap_or_default())
            .flat_map(|batch| &batch.files)
            .map(|file| file.name.as_str())
            .collect();
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let whole = name.strip_suffix(PARTIAL);
            let is_used =
                used.contains(whole.unwrap_or(name)) && (whole.is_none() || coming.is_some());
            let is_ours = is_file_of(self.company, whole.unwrap_or(name))
                || whole.is_some_and(Company::is_list_of_files);
            if is_ours && !is_used {
                remove(&entry.path())?;
            }
        }
        if fs::read_dir(self.folder)?.next().is_none() {
            fs::remove_dir(self.folder)?;
        }
        Ok(())
    }

    fn failed(&self, error: &io::Error) -> Problem {
        eprintln!("the files of {} cannot be changed: {error}", self.company);
        error.into()
    }
}

/// Returns the place of a file while it is not complete.
pub fn partial(folder: &Path, file: &DataFile) -> PathBuf {
    folder.join(partial_name(&file.name))
}

fn partial_name(name: &str) -> String {
    format!("{name}{PARTIAL}")
}

/// Tells whether this app can read all batches.
pub fn is_readable(batches: &[Batch]) -> bool {
    batches.iter().all(|batch| batch.schema <= SCHEMA_VERSION)
}

/// Removes a file. Nothing happens if it is not there.
pub fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

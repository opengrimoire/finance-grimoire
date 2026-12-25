//! Writes a table to a file that the user chooses in the dialog of the system.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use fg_data::files::write_atomically;
use fg_export::{ExportError, Workbook};
use serde::Deserialize;
use tauri::{State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::commands::CommandError;

/// Characters that a file name cannot have on Windows. The slash is a folder on every system.
const NOT_IN_A_NAME: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// Name of the variable that lets a development build save in a folder without a dialog, for automatic tests.
#[cfg(debug_assertions)]
const FOLDER_VARIABLE: &str = "FG_EXPORT_FOLDER";

/// A kind of file that the app can write.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// One table as text.
    Csv,
    /// Sheets with typed cells.
    Excel,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Excel => "xlsx",
        }
    }

    /// Name of the kind in the dialog. It is the same in every language.
    fn name(self) -> &'static str {
        match self {
            Self::Csv => "CSV",
            Self::Excel => "Excel",
        }
    }

    fn write(self, workbook: &Workbook) -> Result<Vec<u8>, ExportError> {
        match self {
            Self::Csv => fg_export::csv(workbook),
            Self::Excel => fg_export::excel(workbook),
        }
    }
}

/// The file that the user saved last. The interface never names a path, so it can only open this folder.
#[derive(Debug, Default)]
pub struct LastExport(Mutex<Option<PathBuf>>);

impl LastExport {
    fn get(&self) -> Option<PathBuf> {
        let path = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        path.clone()
    }

    fn set(&self, path: PathBuf) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
    }
}

/// Asks where to save a file and writes it. Returns its name, or nothing if the user closed the dialog.
#[tauri::command]
pub async fn save_export(
    window: WebviewWindow,
    last: State<'_, LastExport>,
    workbook: Workbook,
    format: Format,
    name: String,
    title: String,
) -> Result<Option<String>, CommandError> {
    // First the content: nobody should choose a place for a file that cannot be made.
    let content = tauri::async_runtime::spawn_blocking(move || format.write(&workbook)).await;
    let content = content
        .map_err(not_saved)?
        .map_err(|error| CommandError::NotSaved(error.to_string()))?;
    let Some(path) = ask_for_path(&window, format, &name, title).await? else {
        return Ok(None);
    };
    let path = with_extension(path, format.extension());
    let target = path.clone();
    tauri::async_runtime::spawn_blocking(move || write_atomically(&target, &content))
        .await
        .map_err(not_saved)?
        .map_err(|error| CommandError::NotSaved(error.to_string()))?;
    let name = path.file_name().map(|name| name.display().to_string());
    last.set(path);
    Ok(name)
}

/// Shows the last saved file in the file manager of the system.
#[tauri::command(async)]
pub fn open_export_folder(last: State<'_, LastExport>) -> Result<(), CommandError> {
    let path = last.get();
    let path = path.ok_or_else(|| CommandError::NoFolder("nothing was saved".to_owned()))?;
    if tauri_plugin_opener::reveal_item_in_dir(&path).is_ok() {
        return Ok(());
    }
    // The file can be gone, and some file managers cannot select a file.
    let folder = path.parent().unwrap_or(Path::new(""));
    tauri_plugin_opener::open_path(folder, None::<&str>)
        .map_err(|error| CommandError::NoFolder(error.to_string()))
}

async fn ask_for_path(
    window: &WebviewWindow,
    format: Format,
    name: &str,
    title: String,
) -> Result<Option<PathBuf>, CommandError> {
    let extension = format.extension();
    let name = format!("{}.{extension}", file_name(name));
    #[cfg(debug_assertions)]
    if let Some(folder) = std::env::var_os(FOLDER_VARIABLE).filter(|folder| !folder.is_empty()) {
        return Ok(Some(PathBuf::from(folder).join(name)));
    }
    let (sender, mut answer) = tauri::async_runtime::channel(1);
    let dialog = window.dialog().file();
    dialog
        .set_parent(window)
        .set_title(title)
        .set_file_name(name)
        .add_filter(format.name(), &[extension])
        .save_file(move |path| {
            // The command is gone when nobody takes the answer, and then there is nothing to do.
            drop(sender.try_send(path));
        });
    let Some(path) = answer.recv().await.flatten() else {
        return Ok(None);
    };
    path.into_path().map(Some).map_err(not_saved)
}

fn not_saved(error: impl std::error::Error) -> CommandError {
    CommandError::NotSaved(error.to_string())
}

/// Makes a name that every system accepts.
fn file_name(name: &str) -> String {
    let is_safe = |letter: char| !letter.is_control() && !NOT_IN_A_NAME.contains(&letter);
    let safe: String = name.chars().filter(|&letter| is_safe(letter)).collect();
    // Windows drops points and spaces at the end.
    safe.trim_matches(['.', ' ']).to_owned()
}

/// Adds the extension if the user deleted it. The dialog did not ask about a file with the longer name, so an
/// existing one stays, and the file keeps the name that the user wrote.
fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    let has_one = path.extension().and_then(OsStr::to_str);
    if has_one.is_some_and(|other| other.eq_ignore_ascii_case(extension)) {
        return path;
    }
    let mut longer = path.clone().into_os_string();
    longer.push(".");
    longer.push(extension);
    let longer = PathBuf::from(longer);
    if longer.exists() { path } else { longer }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_only_characters_that_every_system_accepts() {
        let name = file_name("../Coca-Cola: \"income\"\n | 2016/2026?.");
        assert_eq!(name, "Coca-Cola income  20162026");
        assert_eq!(file_name("Balance, años"), "Balance, años");
    }

    #[test]
    fn a_missing_extension_is_added_without_replacing_a_file() {
        let folder = std::env::temp_dir().join(format!("fg-export-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = |name: &str| folder.join(name);
        assert_eq!(with_extension(path("a.XLSX"), "xlsx"), path("a.XLSX"));
        assert_eq!(with_extension(path("v 2.5"), "xlsx"), path("v 2.5.xlsx"));
        std::fs::write(path("b.csv"), "old").unwrap();
        assert_eq!(with_extension(path("b"), "csv"), path("b"));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

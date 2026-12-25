use std::borrow::Cow;

use csv::WriterBuilder;

use crate::{Cell, ExportError, Workbook};

/// Excel on Windows reads a file without this mark in the old encoding of the system, and breaks each accent.
const MARK: &[u8] = "\u{feff}".as_bytes();

/// Characters that make a table program read a text as a formula, at least after it removes spaces.
const STARTS_OF_FORMULAS: [char; 4] = ['=', '+', '-', '@'];

/// Characters inside a text that can end a cell or a line when the comma is not the separator.
const OTHER_SEPARATORS: [char; 4] = [';', '\t', '\n', '\r'];

/// Writes the only sheet of a file as CSV: UTF-8, a comma between cells, a point for decimals, days such as
/// `2026-09-26`, and numbers with all their digits.
///
/// # Errors
///
/// Fails if there is not exactly one sheet, or if its rows do not have the same number of cells.
pub fn csv(workbook: &Workbook) -> Result<Vec<u8>, ExportError> {
    let [sheet] = workbook.sheets.as_slice() else {
        return Err(ExportError::Sheets(workbook.sheets.len()));
    };
    let mut writer = WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_writer(MARK.to_vec());
    for row in &sheet.rows {
        writer.write_record(row.cells.iter().map(|cell| write(cell).into_owned()))?;
    }
    writer
        .into_inner()
        .map_err(|error| ExportError::Csv(error.into_error().into()))
}

fn write(cell: &Cell) -> Cow<'_, str> {
    match cell {
        Cell::Empty {} => Cow::Borrowed(""),
        Cell::Text { text } => plain(text),
        Cell::Number { value, .. } => Cow::Owned(value.normalize().to_string()),
        Cell::Date { day } => Cow::Owned(day.to_string()),
        Cell::Link { address } => plain(address),
    }
}

/// Puts an apostrophe before each part of a text that a table program would read as a formula.
///
/// In many countries the program divides a line at `;` and not at the comma. A formula in the middle of a text can
/// then start a cell of its own, and quotes do not help, because they do not stand at the start of a cell.
fn plain(text: &str) -> Cow<'_, str> {
    if !text.split(OTHER_SEPARATORS).any(is_formula) {
        return Cow::Borrowed(text);
    }
    let parts = text.split_inclusive(OTHER_SEPARATORS);
    Cow::Owned(parts.fold(String::new(), |mut safe, part| {
        if is_formula(part) {
            safe.push('\'');
        }
        safe + part
    }))
}

fn is_formula(text: &str) -> bool {
    text.trim_start_matches(|one: char| one.is_whitespace() || one.is_control())
        .starts_with(STARTS_OF_FORMULAS)
}

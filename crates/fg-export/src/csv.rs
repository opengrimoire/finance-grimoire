use std::borrow::Cow;

use csv::WriterBuilder;

use crate::{Cell, ExportError, Workbook};

/// Excel on Windows reads a file without this mark in the old encoding of the system, and breaks each accent.
const MARK: &[u8] = "\u{feff}".as_bytes();

/// Characters that make a table program read a text as a formula, at least after it removes spaces.
const STARTS_OF_FORMULAS: [char; 4] = ['=', '+', '-', '@'];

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

/// Puts an apostrophe before a text that a table program would read as a formula.
fn plain(text: &str) -> Cow<'_, str> {
    let start = text.trim_start_matches(|one: char| one.is_whitespace() || one.is_control());
    if start.starts_with(STARTS_OF_FORMULAS) {
        Cow::Owned(format!("'{text}"))
    } else {
        Cow::Borrowed(text)
    }
}

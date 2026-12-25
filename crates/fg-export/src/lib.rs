//! Writes the numbers of a table to a file for another program: CSV or Excel. The interface decides what stands
//! in each cell, and this crate writes it without a change. It does not touch the disk.

mod csv;
mod excel;

use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::Deserialize;
use thiserror::Error;

pub use self::csv::csv;
pub use self::excel::excel;

/// The sheets of a file, in their order.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workbook {
    /// What the file is about.
    pub title: String,
    /// The sheets.
    pub sheets: Vec<Sheet>,
}

/// One sheet.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    /// Name on its tab.
    pub name: String,
    /// Width of each column, in digits.
    pub widths: Vec<u8>,
    /// Rows and columns that stay in view.
    pub frozen: Frozen,
    /// The rows, from the top.
    pub rows: Vec<Row>,
}

/// The part of a sheet that stays in view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frozen {
    /// Number of rows at the top.
    pub rows: u32,
    /// Number of columns at the left.
    pub columns: u16,
}

/// One row.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// What the row is.
    pub kind: RowKind,
    /// How far its first cell stands to the right.
    #[serde(default)]
    pub depth: u8,
    /// The cells, from the left.
    pub cells: Vec<Cell>,
}

/// What a row is. It decides how the row looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowKind {
    /// The title of the sheet.
    Title,
    /// The names of the columns.
    Header,
    /// The name of a group of rows.
    Group,
    /// A sum of rows above it.
    Total,
    /// Any other row.
    Line,
}

/// What stands in a cell.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Cell {
    /// Nothing. There is no number, or the row has nothing to say here.
    Empty {},
    /// Words. They never become a formula.
    Text {
        /// The words.
        text: String,
    },
    /// A number with all its digits.
    Number {
        /// The number.
        value: Decimal,
        /// How a table program shows it.
        style: Style,
    },
    /// A day.
    Date {
        /// The day.
        day: Date,
    },
    /// The address of a page.
    Link {
        /// The address.
        address: String,
    },
}

/// How a table program shows a number. The cell always has all digits that the program can keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// Without decimals.
    Whole,
    /// With one decimal.
    OneDecimal,
    /// With two decimals.
    TwoDecimals,
    /// As a percent with one decimal.
    Percent,
}

/// Why a file cannot be made.
#[derive(Debug, Error)]
pub enum ExportError {
    /// A CSV file has one table.
    #[error("a CSV file has one sheet, not {0}")]
    Sheets(usize),
    /// The rows cannot be written as CSV.
    #[error("the rows cannot be written: {0}")]
    Csv(#[from] ::csv::Error),
    /// The rows are too many or too long for Excel.
    #[error("the sheet cannot be written: {0}")]
    Excel(#[from] rust_xlsxwriter::XlsxError),
    /// A number cannot be written.
    #[error("the number {0} cannot be written")]
    Number(Decimal),
}

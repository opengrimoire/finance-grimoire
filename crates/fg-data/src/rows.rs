//! Reads the Parquet files that the pipeline writes.

use std::fs::File;
use std::path::Path;

use fg_core::fact::{Fact, FilingKey, Line, Place, PlaceKind, Statement};
use fg_core::market::{Price, PriceOrigin};
use jiff::Span;
use jiff::civil::Date;
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::record::{Field, Row};
use rust_decimal::Decimal;
use thiserror::Error;

/// Why a file of rows could not be read.
#[derive(Debug, Error)]
pub enum RowError {
    /// The file cannot be opened.
    #[error("the file cannot be opened")]
    Open(#[from] std::io::Error),
    /// The file is not a valid Parquet file.
    #[error("the file is not valid Parquet")]
    Parquet(#[from] parquet::errors::ParquetError),
    /// The file has no such column.
    #[error("the column {0} is missing")]
    MissingColumn(&'static str),
    /// A value has another type than expected, or cannot be represented exactly.
    #[error("the column {column} has the unexpected value {value}")]
    Value {
        /// Name of the column.
        column: &'static str,
        /// The value as text.
        value: String,
    },
}

const FILING: [&str; 4] = ["cik", "accession", "form", "filed"];
const FACT: [&str; 20] = [
    FILING[0],
    FILING[1],
    FILING[2],
    FILING[3],
    "standard",
    "namespace",
    "tag",
    "dimensions",
    "unit",
    "period_start",
    "period_end",
    "value",
    "text",
    "decimals",
    "scale",
    "statement",
    "place_kind",
    "place_accession",
    "place_document",
    "place_anchor",
];
const LINE: [&str; 15] = [
    FILING[0],
    FILING[1],
    FILING[2],
    FILING[3],
    "role",
    "title",
    "statement",
    "position",
    "depth",
    "namespace",
    "tag",
    "label",
    "heading",
    "negated",
    "total",
];
const PRICE: [&str; 7] = [
    "ticker", "day", "value", "source", "address", "reported", "reports",
];

/// Reads the facts of a company, in the order of the file.
///
/// # Errors
///
/// Fails if the file is not a complete file of facts. It never skips a row.
pub fn read_facts(path: &Path) -> Result<Vec<Fact>, RowError> {
    read(path, &FACT, |row| {
        Ok(Fact {
            filing: row.filing()?,
            standard: row.text("standard")?,
            namespace: row.text("namespace")?,
            tag: row.text("tag")?,
            dimensions: row.text("dimensions")?,
            unit: row.optional_text("unit")?,
            period_start: row.optional_date("period_start")?,
            period_end: row.date("period_end")?,
            value: row.optional_decimal("value")?,
            text: row.optional_text("text")?,
            decimals: row.optional_int("decimals")?,
            scale: row.int("scale")?,
            statement: row.statement()?,
            place: Place {
                kind: row.named("place_kind", PlaceKind::from_name)?,
                accession: row.text("place_accession")?,
                document: row.text("place_document")?,
                anchor: row.optional_text("place_anchor")?,
            },
        })
    })
}

/// Reads the statement lines of a company, in the order of the file.
///
/// # Errors
///
/// Fails if the file is not a complete file of lines. It never skips a row.
pub fn read_lines(path: &Path) -> Result<Vec<Line>, RowError> {
    read(path, &LINE, |row| {
        Ok(Line {
            filing: row.filing()?,
            role: row.text("role")?,
            title: row.text("title")?,
            statement: row.statement()?,
            position: row.int("position")?,
            depth: row.int("depth")?,
            namespace: row.text("namespace")?,
            tag: row.text("tag")?,
            label: row.text("label")?,
            heading: row.flag("heading")?,
            negated: row.flag("negated")?,
            total: row.flag("total")?,
        })
    })
}

/// Reads the closing prices of a company, in the order of the file.
///
/// # Errors
///
/// Fails if the file is not a complete file of prices. It never skips a row.
pub fn read_prices(path: &Path) -> Result<Vec<Price>, RowError> {
    read(path, &PRICE, |row| {
        let address = row.text("address")?;
        let origin = match row.text("source")?.as_str() {
            "fails" => PriceOrigin::Fails {
                address,
                reported: row.date("reported")?,
            },
            "holdings" => PriceOrigin::Holdings {
                address,
                reported: row.date("reported")?,
                reports: row.required("reports", |field| {
                    as_int(field).and_then(|count| count.try_into().ok())
                })?,
            },
            other => {
                return Err(RowError::Value {
                    column: "source",
                    value: other.to_owned(),
                });
            }
        };
        Ok(Price {
            ticker: row.text("ticker")?,
            day: row.date("day")?,
            value: row.required("value", as_decimal)?,
            origin,
        })
    })
}

fn read<T>(
    path: &Path,
    names: &[&'static str],
    convert: impl Fn(&NamedRow<'_>) -> Result<T, RowError>,
) -> Result<Vec<T>, RowError> {
    let reader = SerializedFileReader::new(File::open(path)?)?;
    let schema = reader.metadata().file_metadata().schema_descr();
    let mut columns = Vec::new();
    for name in names {
        let position = schema
            .columns()
            .iter()
            .position(|column| column.name() == *name);
        columns.push((*name, position.ok_or(RowError::MissingColumn(name))?));
    }
    reader
        .get_row_iter(None)?
        .map(|row| {
            convert(&NamedRow {
                columns: &columns,
                row: &row?,
            })
        })
        .collect()
}

/// A row whose fields are read by name.
struct NamedRow<'a> {
    columns: &'a [(&'static str, usize)],
    row: &'a Row,
}

impl NamedRow<'_> {
    fn field(&self, name: &'static str) -> Result<&Field, RowError> {
        let (_, position) = self
            .columns
            .iter()
            .find(|(column, _)| *column == name)
            .ok_or(RowError::MissingColumn(name))?;
        let (_, field) = self
            .row
            .get_column_iter()
            .nth(*position)
            .ok_or(RowError::MissingColumn(name))?;
        Ok(field)
    }

    /// Reads a field that can be empty, and refuses a value that `convert` does not accept.
    fn optional<T>(
        &self,
        column: &'static str,
        convert: impl Fn(&Field) -> Option<T>,
    ) -> Result<Option<T>, RowError> {
        match self.field(column)? {
            Field::Null => Ok(None),
            field => convert(field).map(Some).ok_or_else(|| RowError::Value {
                column,
                value: field.to_string(),
            }),
        }
    }

    fn required<T>(
        &self,
        column: &'static str,
        convert: impl Fn(&Field) -> Option<T>,
    ) -> Result<T, RowError> {
        self.optional(column, convert)?
            .ok_or_else(|| RowError::Value {
                column,
                value: "null".to_owned(),
            })
    }

    fn text(&self, column: &'static str) -> Result<String, RowError> {
        self.required(column, as_text)
    }

    fn optional_text(&self, column: &'static str) -> Result<Option<String>, RowError> {
        self.optional(column, as_text)
    }

    fn int(&self, column: &'static str) -> Result<i32, RowError> {
        self.required(column, as_int)
    }

    fn optional_int(&self, column: &'static str) -> Result<Option<i32>, RowError> {
        self.optional(column, as_int)
    }

    fn date(&self, column: &'static str) -> Result<Date, RowError> {
        self.required(column, as_date)
    }

    fn optional_date(&self, column: &'static str) -> Result<Option<Date>, RowError> {
        self.optional(column, as_date)
    }

    fn optional_decimal(&self, column: &'static str) -> Result<Option<Decimal>, RowError> {
        self.optional(column, as_decimal)
    }

    fn flag(&self, column: &'static str) -> Result<bool, RowError> {
        self.required(column, |field| match field {
            Field::Bool(value) => Some(*value),
            _ => None,
        })
    }

    fn named<T>(
        &self,
        column: &'static str,
        from_name: impl Fn(&str) -> Option<T>,
    ) -> Result<T, RowError> {
        self.required(column, |field| {
            as_text(field).and_then(|name| from_name(&name))
        })
    }

    fn statement(&self) -> Result<Option<Statement>, RowError> {
        self.optional("statement", |field| {
            as_text(field).and_then(|name| Statement::from_name(&name))
        })
    }

    fn filing(&self) -> Result<FilingKey, RowError> {
        Ok(FilingKey {
            cik: self.required("cik", |field| match field {
                Field::Long(value) => Some(*value),
                _ => None,
            })?,
            accession: self.text("accession")?,
            form: self.text("form")?,
            filed: self.date("filed")?,
        })
    }
}

fn as_text(field: &Field) -> Option<String> {
    match field {
        Field::Str(text) => Some(text.clone()),
        _ => None,
    }
}

fn as_int(field: &Field) -> Option<i32> {
    match field {
        Field::Int(value) => Some(*value),
        _ => None,
    }
}

fn as_date(field: &Field) -> Option<Date> {
    match field {
        Field::Date(days) => Date::constant(1970, 1, 1)
            .checked_add(Span::new().try_days(*days).ok()?)
            .ok(),
        _ => None,
    }
}

/// Reads a decimal without rounding. A number with too many digits for the app is refused.
fn as_decimal(field: &Field) -> Option<Decimal> {
    let Field::Decimal(decimal) = field else {
        return None;
    };
    let bytes = decimal.data();
    let negative = bytes.first().is_some_and(|byte| byte & 0x80 != 0);
    let mut wide = if negative { [0xff; 16] } else { [0; 16] };
    let start = wide.len().checked_sub(bytes.len())?;
    wide[start..].copy_from_slice(bytes);
    let mut digits = i128::from_be_bytes(wide);
    let mut scale = u32::try_from(decimal.scale()).ok()?;
    // Fewer decimals leave room for larger numbers, and the value stays the same.
    while scale > 0 && digits % 10 == 0 {
        digits /= 10;
        scale -= 1;
    }
    Decimal::try_from_i128_with_scale(digits, scale).ok()
}

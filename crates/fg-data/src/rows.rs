//! Reads the Parquet files that the pipeline, the maintainer tool and Scriptorium write.

use std::fs::File;
use std::path::Path;

use fg_core::fact::{Fact, FilingKey, Line, Place, PlaceKind, Source, Statement};
use fg_core::market::{DOLLARS, Price, PriceOrigin, is_currency_code};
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

const FILING: [&str; 3] = ["accession", "form", "filed"];
/// Columns that only some files have. A file without `source` has only filings of the SEC.
const FILING_IF_THERE: [&str; 2] = ["source", "cik"];
const FACT: [&str; 19] = [
    FILING[0],
    FILING[1],
    FILING[2],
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
const LINE: [&str; 14] = [
    FILING[0],
    FILING[1],
    FILING[2],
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
const SECOND_READING: [&str; 10] = [
    "source",
    FILING[0],
    FILING[1],
    FILING[2],
    "taxonomy",
    "tag",
    "unit",
    "period_start",
    "period_end",
    "value",
];
/// What stands for the accounting standard in a number of a second reading. The reader does not say the standard.
pub const SECOND_READING_STANDARD: &str = "second-reading";
const PRICE: [&str; 7] = [
    "ticker", "day", "value", "source", "address", "reported", "reports",
];
/// Columns that the prices of funds can have. The other prices are in dollars and have no number of funds.
const PRICE_IF_THERE: [&str; 3] = ["currency", "funds", "compared"];
const FUND_HOLDING: [&str; 11] = [
    "accession",
    "filed",
    "reported",
    "holding",
    "balance",
    "unit",
    "currency",
    "value",
    "exchange_rate",
    "series",
    "registrant_cik",
];

/// Reads the facts of a company, in the order of the file.
///
/// # Errors
///
/// Fails if the file is not a complete file of facts. It never skips a row.
pub fn read_facts(path: &Path) -> Result<Vec<Fact>, RowError> {
    read(path, &FACT, &FILING_IF_THERE, |row| {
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

/// Reads the numbers that another reader published for the reports of a company, as Scriptorium writes them.
///
/// Each number becomes a fact of the whole company. Such a reader gives no place in a document and no precision,
/// and it names a taxonomy without its version.
///
/// # Errors
///
/// Fails if the file is not a complete file of such numbers. It never skips a row.
pub fn read_second_reading(path: &Path) -> Result<Vec<Fact>, RowError> {
    read(path, &SECOND_READING, &[], |row| {
        let accession = row.text("accession")?;
        Ok(Fact {
            filing: FilingKey {
                source: row.named("source", Source::from_name)?,
                cik: None,
                accession: accession.clone(),
                form: row.text("form")?,
                filed: row.date("filed")?,
            },
            standard: SECOND_READING_STANDARD.to_owned(),
            namespace: row.text("taxonomy")?,
            tag: row.text("tag")?,
            dimensions: String::new(),
            unit: Some(row.text("unit")?),
            period_start: row.optional_date("period_start")?,
            period_end: row.date("period_end")?,
            value: Some(row.required("value", as_decimal)?),
            text: None,
            decimals: None,
            scale: 0,
            statement: None,
            place: Place {
                kind: PlaceKind::Statement,
                accession,
                document: String::new(),
                anchor: None,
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
    read(path, &LINE, &FILING_IF_THERE, |row| {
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

/// Reads the prices of a company, in the order of the file. A price without a currency is in dollars.
///
/// # Errors
///
/// Fails if the file is not a complete file of prices. It never skips a row.
pub fn read_prices(path: &Path) -> Result<Vec<Price>, RowError> {
    read(path, &PRICE, &PRICE_IF_THERE, |row| {
        let count = |field: &Field| as_int(field).and_then(|count| u32::try_from(count).ok());
        let currency = row.if_there("currency", |field| {
            as_text(field).filter(|code| is_currency_code(code))
        })?;
        let address = row.text("address")?;
        let origin = match row.text("source")?.as_str() {
            "fails" => PriceOrigin::Fails {
                address,
                reported: row.date("reported")?,
            },
            "holdings" => PriceOrigin::Holdings {
                address,
                reported: row.date("reported")?,
                reports: row.required("reports", count)?,
            },
            "funds" => PriceOrigin::Funds {
                address,
                reported: row.date("reported")?,
                agreeing: row.required("reports", count)?,
                funds: row
                    .if_there("funds", count)?
                    .ok_or(RowError::MissingColumn("funds"))?,
                // A file from before this column has funds that were compared in the currency of the price.
                compared_in: row
                    .if_there("compared", |field| {
                        as_text(field).filter(|code| is_currency_code(code))
                    })?
                    .filter(|compared| Some(compared) != currency.as_ref()),
            },
            other => {
                return Err(RowError::Value {
                    column: "source",
                    value: other.to_owned(),
                });
            }
        };
        let currency = match (currency, &origin) {
            (Some(currency), _) => currency,
            // Funds report values that the maintainer tool changes to another currency, so it always says which.
            (None, PriceOrigin::Funds { .. }) => return Err(RowError::MissingColumn("currency")),
            (None, _) => DOLLARS.to_owned(),
        };
        Ok(Price {
            ticker: row.text("ticker")?,
            day: row.date("day")?,
            value: row.required("value", as_decimal)?,
            currency,
            origin,
        })
    })
}

/// One holding of a share that a fund reported to the SEC (Form N-PORT), as Scriptorium keeps it.
///
/// The numbers stay as texts, because funds write them with any number of digits. Nothing is chosen: the same
/// holding can be there twice, and a corrected report stays beside its correction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FundHolding {
    /// The report.
    pub accession: String,
    /// Day on which the SEC got the report.
    pub filed: Date,
    /// Day of the holdings.
    pub reported: Date,
    /// Number of the holding in the data set of the SEC.
    pub holding: String,
    /// How much the fund holds.
    pub balance: Option<String>,
    /// Unit of the balance, for example `NS` for a number of shares.
    pub unit: Option<String>,
    /// Currency of the holding.
    pub currency: Option<String>,
    /// Value of the holding in US dollars.
    pub value: Option<String>,
    /// Exchange rate between the currency of the holding and the US dollar. Funds write it in both directions.
    pub exchange_rate: Option<String>,
    /// Number of the fund at the SEC, if the data set has it.
    pub series: Option<String>,
    /// Number at the SEC of the company that sent the report, if the data set has it.
    pub registrant_cik: Option<String>,
}

/// Reads what funds reported about the shares of a company, as Scriptorium writes it, in the order of the file.
///
/// # Errors
///
/// Fails if the file is not a complete file of such holdings. It never skips a row.
pub fn read_fund_holdings(path: &Path) -> Result<Vec<FundHolding>, RowError> {
    read(path, &FUND_HOLDING, &[], |row| {
        Ok(FundHolding {
            accession: row.text("accession")?,
            filed: row.date("filed")?,
            reported: row.date("reported")?,
            holding: row.text("holding")?,
            balance: row.optional_text("balance")?,
            unit: row.optional_text("unit")?,
            currency: row.optional_text("currency")?,
            value: row.optional_text("value")?,
            exchange_rate: row.optional_text("exchange_rate")?,
            series: row.optional_text("series")?,
            registrant_cik: row.optional_text("registrant_cik")?,
        })
    })
}

fn read<T>(
    path: &Path,
    names: &[&'static str],
    if_there: &[&'static str],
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
    for name in if_there {
        let position = schema
            .columns()
            .iter()
            .position(|column| column.name() == *name);
        columns.extend(position.map(|position| (*name, position)));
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
        let source = self
            .if_there("source", |field| {
                as_text(field).and_then(|name| Source::from_name(&name))
            })?
            .unwrap_or_default();
        let cik = self.if_there("cik", |field| match field {
            Field::Long(value) => Some(*value),
            _ => None,
        })?;
        if source == Source::Sec && cik.is_none() {
            return Err(RowError::Value {
                column: "cik",
                value: "null".to_owned(),
            });
        }
        Ok(FilingKey {
            source,
            cik,
            accession: self.text("accession")?,
            form: self.text("form")?,
            filed: self.date("filed")?,
        })
    }

    /// Reads a column that only some files have. A file without it gives nothing, like an empty field.
    fn if_there<T>(
        &self,
        column: &'static str,
        convert: impl Fn(&Field) -> Option<T>,
    ) -> Result<Option<T>, RowError> {
        if self.columns.iter().any(|(name, _)| *name == column) {
            self.optional(column, convert)
        } else {
            Ok(None)
        }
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

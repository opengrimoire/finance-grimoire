//! Writes a file of prices as the app reads it. The same prices give the same bytes.
//!
//! The pipeline writes the prices of the files of the SEC about closing prices. This module writes the prices that
//! the maintainer tool calculates itself.

use std::sync::Arc;

use fg_core::market::{Price, PriceOrigin};
use jiff::civil::Date;
use parquet::data_type::{
    ByteArray, ByteArrayType, FixedLenByteArray, FixedLenByteArrayType, Int32Type,
};
use parquet::errors::{ParquetError, Result};
use parquet::file::writer::{SerializedFileWriter, SerializedRowGroupWriter};
use parquet::schema::parser::parse_message_type;
use rust_decimal::Decimal;

use crate::columns::properties;

/// Decimals of a price in the file.
const DECIMALS: u32 = 8;
/// The columns, as the pipeline writes them. Only a price that funds reported can have the last two. `compared`
/// is the currency in which the funds agree, if it is not the currency of the price.
const SCHEMA: &str = "message schema {
    REQUIRED BYTE_ARRAY ticker (UTF8);
    REQUIRED INT32 day (DATE);
    REQUIRED FIXED_LEN_BYTE_ARRAY (16) value (DECIMAL(38,8));
    REQUIRED BYTE_ARRAY source (UTF8);
    REQUIRED BYTE_ARRAY address (UTF8);
    REQUIRED INT32 reported (DATE);
    OPTIONAL INT32 reports;
    REQUIRED BYTE_ARRAY currency (UTF8);
    OPTIONAL INT32 funds;
    OPTIONAL BYTE_ARRAY compared (UTF8);
}";

/// One price as the columns have it.
struct Row<'a> {
    price: &'a Price,
    source: &'static str,
    address: &'a str,
    reported: Date,
    reports: Option<u32>,
    funds: Option<u32>,
    compared: Option<&'a str>,
}

impl<'a> Row<'a> {
    fn of(price: &'a Price) -> Result<Self> {
        let (source, address, reported, reports, funds, compared) = match &price.origin {
            PriceOrigin::Fails { address, reported } => {
                ("fails", address, *reported, None, None, None)
            }
            PriceOrigin::Holdings {
                address,
                reported,
                reports,
            } => ("holdings", address, *reported, Some(*reports), None, None),
            PriceOrigin::Funds {
                address,
                reported,
                agreeing,
                funds,
                compared_in,
            } => (
                "funds",
                address,
                *reported,
                Some(*agreeing),
                Some(*funds),
                compared_in.as_deref(),
            ),
            PriceOrigin::Typed => {
                return Err(ParquetError::General(
                    "a price that a user typed is not in a file".to_owned(),
                ));
            }
        };
        Ok(Self {
            price,
            source,
            address,
            reported,
            reports,
            funds,
            compared,
        })
    }
}

/// Returns a Parquet file with the prices, in their order.
///
/// # Errors
///
/// Fails for a price that a user typed, for a price with more decimals than the file keeps, and for a number
/// that is too large for its column.
pub fn write_prices(prices: &[Price]) -> Result<Vec<u8>> {
    let rows = prices.iter().map(Row::of).collect::<Result<Vec<_>>>()?;
    let schema = Arc::new(parse_message_type(SCHEMA)?);
    let mut writer = SerializedFileWriter::new(Vec::new(), schema, Arc::new(properties()?))?;
    let mut group = writer.next_row_group()?;
    let text = |text: &str| ByteArray::from(text.as_bytes().to_vec());
    let texts = |group: &mut _, of: &dyn Fn(&Row<'_>) -> ByteArray| {
        let values: Vec<ByteArray> = rows.iter().map(of).collect();
        write::<ByteArrayType>(group, &values, None)
    };
    let days = |group: &mut _, of: &dyn Fn(&Row<'_>) -> Date| {
        let values = rows
            .iter()
            .map(|row| days(of(row)))
            .collect::<Result<Vec<_>>>()?;
        write::<Int32Type>(group, &values, None)
    };
    let counts = |group: &mut _, of: &dyn Fn(&Row<'_>) -> Option<u32>| {
        let mut values = Vec::new();
        let mut levels = Vec::new();
        for row in &rows {
            let count = of(row).map(i32::try_from).transpose().map_err(external)?;
            levels.push(i16::from(count.is_some()));
            values.extend(count);
        }
        write::<Int32Type>(group, &values, Some(&levels))
    };

    texts(&mut group, &|row| text(&row.price.ticker))?;
    days(&mut group, &|row| row.price.day)?;
    let values = rows
        .iter()
        .map(|row| decimal(row.price.value))
        .collect::<Result<Vec<_>>>()?;
    write::<FixedLenByteArrayType>(&mut group, &values, None)?;
    texts(&mut group, &|row| text(row.source))?;
    texts(&mut group, &|row| text(row.address))?;
    days(&mut group, &|row| row.reported)?;
    counts(&mut group, &|row| row.reports)?;
    texts(&mut group, &|row| text(&row.price.currency))?;
    counts(&mut group, &|row| row.funds)?;
    let mut compared = Vec::new();
    let mut levels = Vec::new();
    for row in &rows {
        levels.push(i16::from(row.compared.is_some()));
        compared.extend(row.compared.map(text));
    }
    write::<ByteArrayType>(&mut group, &compared, Some(&levels))?;
    group.close()?;
    writer.into_inner()
}

/// Writes the next column of the file.
fn write<T: parquet::data_type::DataType>(
    group: &mut SerializedRowGroupWriter<'_, Vec<u8>>,
    values: &[T::T],
    levels: Option<&[i16]>,
) -> Result<()> {
    let mut column = group
        .next_column()?
        .ok_or_else(|| ParquetError::General("the file has no more columns".to_owned()))?;
    column.typed::<T>().write_batch(values, levels, None)?;
    column.close()
}

/// Counts the days of a date as the file does, from the first day of 1970.
fn days(day: Date) -> Result<i32> {
    day.since(Date::constant(1970, 1, 1))
        .map(|span| span.get_days())
        .map_err(external)
}

/// Writes a price with the decimals of the file, without rounding.
fn decimal(value: Decimal) -> Result<FixedLenByteArray> {
    let mut exact = value;
    exact.rescale(DECIMALS);
    if exact.scale() != DECIMALS || exact != value {
        return Err(ParquetError::General(format!(
            "the price {value} does not fit in {DECIMALS} decimals"
        )));
    }
    Ok(FixedLenByteArray::from(
        exact.mantissa().to_be_bytes().to_vec(),
    ))
}

fn external(error: impl std::error::Error + Send + Sync + 'static) -> ParquetError {
    ParquetError::External(Box::new(error))
}

#[cfg(test)]
mod tests {
    use fg_core::market::{DOLLARS, Price, PriceOrigin};
    use jiff::civil::date;
    use rust_decimal::Decimal;

    use super::write_prices;

    fn price(value: &str, currency: &str, origin: PriceOrigin) -> Price {
        Price {
            ticker: "ALFA".to_owned(),
            day: date(2024, 3, 31),
            value: Decimal::from_str_exact(value).expect("a number"),
            currency: currency.to_owned(),
            origin,
        }
    }

    fn funds(compared_in: Option<&str>) -> PriceOrigin {
        PriceOrigin::Funds {
            address: "https://example.invalid/report".to_owned(),
            reported: date(2024, 5, 30),
            agreeing: 5,
            funds: 6,
            compared_in: compared_in.map(str::to_owned),
        }
    }

    #[test]
    fn the_app_reads_the_prices_as_they_were_written() {
        let prices = vec![
            price("20.04", "MXN", funds(None)),
            // The funds agree in pesos, and the price is in dollars.
            price("1.002", DOLLARS, funds(Some("MXN"))),
            price("0.00000001", "MXN", funds(None)),
            price(
                "1969.5",
                DOLLARS,
                PriceOrigin::Fails {
                    address: "https://example.invalid/fails".to_owned(),
                    reported: date(1969, 12, 31),
                },
            ),
            price(
                "99999999",
                DOLLARS,
                PriceOrigin::Holdings {
                    address: "https://example.invalid/holdings".to_owned(),
                    reported: date(2024, 3, 31),
                    reports: 12,
                },
            ),
        ];
        let content = write_prices(&prices).expect("prices that fit");
        assert_eq!(
            write_prices(&prices).expect("prices that fit"),
            content,
            "the same prices give the same bytes"
        );
        let folder = std::env::temp_dir().join(format!("fg-price-file-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join("prices.parquet");
        std::fs::write(&path, content).expect("a file");
        let read = fg_data::rows::read_prices(&path);
        std::fs::remove_dir_all(&folder).expect("the folder of this test");
        assert_eq!(read.expect("a file of prices"), prices);
    }

    #[test]
    fn a_file_without_prices_can_be_read() {
        let content = write_prices(&[]).expect("no prices");
        let folder = std::env::temp_dir().join(format!("fg-no-prices-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join("prices.parquet");
        std::fs::write(&path, content).expect("a file");
        let read = fg_data::rows::read_prices(&path);
        std::fs::remove_dir_all(&folder).expect("the folder of this test");
        assert_eq!(read.expect("a file of prices"), []);
    }

    #[test]
    fn a_price_that_does_not_fit_is_refused() {
        assert!(write_prices(&[price("1.000000001", "MXN", funds(None))]).is_err());
        assert!(write_prices(&[price("1", DOLLARS, PriceOrigin::Typed)]).is_err());
    }
}

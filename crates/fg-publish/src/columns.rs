//! Copies some rows of a Parquet file into a new one, without changing any value.

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use parquet::basic::{Compression, ZstdLevel};
use parquet::column::reader::{ColumnReader, ColumnReaderImpl};
use parquet::data_type::{
    BoolType, ByteArrayType, DataType, DoubleType, FixedLenByteArrayType, FloatType, Int32Type,
    Int64Type, Int96Type,
};
use parquet::errors::{ParquetError, Result};
use parquet::file::properties::WriterProperties;
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::file::writer::{SerializedColumnWriter, SerializedFileWriter};

const COMPRESSION: i32 = 12;
/// The version of the library must not change the bytes of a file.
const CREATED_BY: &str = "finance-grimoire";

/// Returns a Parquet file with the rows that `keep` marks. The same rows give the same bytes.
///
/// # Errors
///
/// Fails if the file cannot be read, has nested columns, or has another number of rows than `keep`.
pub fn copy_rows(path: &Path, keep: &[bool]) -> Result<Vec<u8>> {
    let reader = SerializedFileReader::new(File::open(path)?)?;
    let schema = reader.metadata().file_metadata().schema_descr_ptr();
    if schema
        .columns()
        .iter()
        .any(|column| column.max_rep_level() > 0 || column.max_def_level() > 1)
    {
        return Err(ParquetError::General("nested columns".to_owned()));
    }
    let properties = properties()?;
    let mut writer =
        SerializedFileWriter::new(Vec::new(), schema.root_schema_ptr(), Arc::new(properties))?;
    let mut rest = keep;
    for group in 0..reader.num_row_groups() {
        let source = reader.get_row_group(group)?;
        let rows = usize::try_from(source.metadata().num_rows())
            .map_err(|error| ParquetError::External(Box::new(error)))?;
        let (keep, after) = rest
            .split_at_checked(rows)
            .ok_or_else(|| ParquetError::General("the file has more rows".to_owned()))?;
        rest = after;
        let mut target = writer.next_row_group()?;
        for column in 0..source.num_columns() {
            let optional = schema.column(column).max_def_level() > 0;
            let mut to = target
                .next_column()?
                .ok_or_else(|| ParquetError::General("a column is missing".to_owned()))?;
            match source.get_column_reader(column)? {
                ColumnReader::BoolColumnReader(from) => {
                    copy::<BoolType>(from, &mut to, keep, optional)
                }
                ColumnReader::Int32ColumnReader(from) => {
                    copy::<Int32Type>(from, &mut to, keep, optional)
                }
                ColumnReader::Int64ColumnReader(from) => {
                    copy::<Int64Type>(from, &mut to, keep, optional)
                }
                ColumnReader::Int96ColumnReader(from) => {
                    copy::<Int96Type>(from, &mut to, keep, optional)
                }
                ColumnReader::FloatColumnReader(from) => {
                    copy::<FloatType>(from, &mut to, keep, optional)
                }
                ColumnReader::DoubleColumnReader(from) => {
                    copy::<DoubleType>(from, &mut to, keep, optional)
                }
                ColumnReader::ByteArrayColumnReader(from) => {
                    copy::<ByteArrayType>(from, &mut to, keep, optional)
                }
                ColumnReader::FixedLenByteArrayColumnReader(from) => {
                    copy::<FixedLenByteArrayType>(from, &mut to, keep, optional)
                }
            }?;
            to.close()?;
        }
        target.close()?;
    }
    if !rest.is_empty() {
        return Err(ParquetError::General("the file has fewer rows".to_owned()));
    }
    writer.into_inner()
}

fn copy<T: DataType>(
    mut from: ColumnReaderImpl<T>,
    to: &mut SerializedColumnWriter<'_>,
    keep: &[bool],
    optional: bool,
) -> Result<()> {
    let (mut values, mut levels) = (Vec::new(), Vec::new());
    let mut read = 0;
    while read < keep.len() {
        let (records, _, _) =
            from.read_records(keep.len() - read, Some(&mut levels), None, &mut values)?;
        if records == 0 {
            return Err(ParquetError::General("a column ends too early".to_owned()));
        }
        read += records;
    }
    if !optional {
        // A column without empty cells has no levels. Each row has a value.
        levels = vec![1; keep.len()];
    }
    let mut values = values.into_iter();
    let (mut kept, mut kept_levels) = (Vec::new(), Vec::new());
    for (level, keep) in levels.into_iter().zip(keep) {
        let value = if level > 0 { values.next() } else { None };
        if *keep {
            kept.extend(value);
            kept_levels.push(level);
        }
    }
    to.typed::<T>()
        .write_batch(&kept, optional.then_some(&*kept_levels), None)?;
    Ok(())
}

/// Returns how every file of rows is written, so that the same rows give the same bytes.
///
/// # Errors
///
/// Fails if the library refuses the level of compression.
pub(crate) fn properties() -> Result<WriterProperties> {
    Ok(WriterProperties::builder()
        .set_created_by(CREATED_BY.to_owned())
        .set_compression(Compression::ZSTD(ZstdLevel::try_new(COMPRESSION)?))
        .build())
}

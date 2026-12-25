//! Writes the workbooks that the interface makes, and reads every cell back.
//!
//! A test of the interface (`src/lib/export/export.test.ts`) proves that these workbooks have the numbers of the
//! core. Together, both tests follow a number from the core to the file.

use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::str::FromStr;

use calamine::{Data, Reader, Xlsx};
use fg_export::{Cell, Sheet, Workbook, csv, excel};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

const RECORDED: &str = "../../apps/client/fixtures/exports";
/// Ends of the names of the recorded files.
const EXCEL: &str = ".json.zst";
const CSV: &str = "-csv.json.zst";
const MARK: &str = "\u{feff}";
/// Texts that start with one of these get an apostrophe in a CSV file.
const FORMULA_STARTS: [char; 4] = ['=', '+', '-', '@'];

/// Reads the recorded workbooks for a kind of file.
fn recorded(is_csv: bool) -> Vec<(String, Workbook)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(RECORDED);
    let files = fs::read_dir(folder).expect("the recorded files");
    let workbooks: Vec<_> = files
        .map(|file| file.expect("a file").path())
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.to_owned();
            (name.ends_with(EXCEL) && name.ends_with(CSV) == is_csv).then_some((name, path))
        })
        .map(|(name, path)| {
            let file = fs::File::open(path).expect("a file");
            let content = zstd::decode_all(file).expect("a compressed file");
            let workbook = serde_json::from_slice(&content).expect("a workbook");
            (name, workbook)
        })
        .collect();
    assert!(!workbooks.is_empty());
    workbooks
}

/// Compares a cell of Excel with the one that the interface asked for. Returns whether it is a number.
fn check(read: &Data, written: &Cell, place: &str) -> bool {
    match written {
        Cell::Empty {} => assert_eq!(read, &Data::Empty, "{place}"),
        Cell::Text { text } => assert_eq!(read, &Data::String(text.clone()), "{place}"),
        Cell::Link { address } => {
            assert_eq!(read, &Data::String(address.clone()), "{place}");
        }
        Cell::Number { value, .. } => {
            assert_eq!(
                read,
                &Data::Float(value.to_f64().expect("a number")),
                "{place}"
            );
            return true;
        }
        Cell::Date { day } => {
            let Data::DateTime(read) = read else {
                panic!("{place} is not a day");
            };
            let (year, month, date, ..) = read.to_ymd_hms_milli();
            assert_eq!(
                format!("{year:04}-{month:02}-{date:02}"),
                day.to_string(),
                "{place}"
            );
        }
    }
    false
}

/// Compares every cell of a sheet, and returns how many numbers it has.
fn numbers_of(file: &mut Xlsx<Cursor<Vec<u8>>>, sheet: &Sheet, name: &str) -> usize {
    let range = file.worksheet_range(&sheet.name).expect("the sheet");
    let mut numbers = 0;
    for (row, line) in (0..).zip(&sheet.rows) {
        for (column, written) in (0..).zip(&line.cells) {
            let place = format!("{name}, {}, row {row}, column {column}", sheet.name);
            let read = range.get_value((row, column)).unwrap_or(&Data::Empty);
            numbers += usize::from(check(read, written, &place));
        }
    }
    numbers
}

#[test]
fn excel_has_every_cell() {
    for (name, workbook) in recorded(false) {
        let content = excel(&workbook).expect("a file");
        let mut file: Xlsx<_> = Xlsx::new(Cursor::new(content)).expect("an Excel file");
        let sheets: Vec<_> = workbook.sheets.iter().map(|one| one.name.clone()).collect();
        assert_eq!(file.sheet_names(), sheets, "{name}");
        for sheet in &workbook.sheets {
            assert!(numbers_of(&mut file, sheet, &name) > 0, "{name}");
            let formulas = file.worksheet_formula(&sheet.name).expect("the sheet");
            assert!(formulas.is_empty(), "{name}");
        }
    }
}

#[test]
fn csv_has_every_cell_with_all_its_digits() {
    for (name, workbook) in recorded(true) {
        let content = csv(&workbook).expect("a file");
        let content = std::str::from_utf8(&content).expect("UTF-8");
        let content = content.strip_prefix(MARK).expect("the mark of UTF-8");
        let mut reader = ::csv::ReaderBuilder::new()
            .has_headers(false)
            .from_reader(content.as_bytes());
        let records: Vec<_> = reader.records().map(|one| one.expect("a record")).collect();
        let rows = &workbook.sheets[0].rows;
        assert_eq!(records.len(), rows.len(), "{name}");
        for (record, row) in records.iter().zip(rows) {
            assert_eq!(record.len(), row.cells.len(), "{name}");
            for (read, written) in record.iter().zip(&row.cells) {
                match written {
                    Cell::Empty {} => assert_eq!(read, "", "{name}"),
                    Cell::Text { text } if text.starts_with(FORMULA_STARTS) => {
                        assert_eq!(read, format!("'{text}"), "{name}");
                    }
                    Cell::Text { text } => assert_eq!(read, text, "{name}"),
                    Cell::Link { address } => assert_eq!(read, address, "{name}"),
                    Cell::Number { value, .. } => {
                        assert_eq!(Decimal::from_str(read).expect("a number"), *value, "{name}");
                    }
                    Cell::Date { day } => assert_eq!(read, day.to_string(), "{name}"),
                }
            }
        }
    }
}

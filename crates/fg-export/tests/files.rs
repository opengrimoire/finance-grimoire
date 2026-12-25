//! Reads the files back with other programs than the ones that wrote them.

use std::io::{Cursor, Read};
use std::str::FromStr;

use calamine::{Data, Reader, Xlsx};
use fg_export::{Cell, ExportError, Frozen, Row, RowKind, Sheet, Style, Workbook, csv, excel};
use rust_decimal::Decimal;

/// Texts that a table program would read as a formula.
const FORMULAS: [&str; 6] = ["=1+1", "+1", "-Other", "@SUM(A1)", "\t=1+1", " =1+1"];
const MARK: &str = "\u{feff}";

fn number(value: &str, style: Style) -> Cell {
    let value = Decimal::from_str(value).expect("a number");
    Cell::Number { value, style }
}

fn text(text: &str) -> Cell {
    Cell::Text { text: text.into() }
}

fn line(kind: RowKind, cells: Vec<Cell>) -> Row {
    let depth = 0;
    Row { kind, depth, cells }
}

fn sheet(name: &str, rows: Vec<Row>) -> Sheet {
    Sheet {
        name: name.into(),
        widths: vec![40, 16],
        frozen: Frozen {
            rows: 1,
            columns: 1,
        },
        rows,
    }
}

fn workbook(sheets: Vec<Sheet>) -> Workbook {
    let title = "Boeing".into();
    Workbook { title, sheets }
}

fn example() -> Workbook {
    let day = "2026-09-30".parse().expect("a day");
    let address = "https://www.sec.gov/Archives/edgar/data/12927/a.htm".into();
    workbook(vec![sheet(
        "Estado de situación financiera",
        vec![
            line(RowKind::Header, vec![text("Línea"), text("2026, \"Q3\"")]),
            line(
                RowKind::Line,
                vec![text("Pérdida"), number("-641000000", Style::Whole)],
            ),
            line(
                RowKind::Total,
                vec![text("Margin"), number("0.4691295116773923", Style::Percent)],
            ),
            line(RowKind::Line, vec![text("Missing"), Cell::Empty {}]),
            line(RowKind::Line, vec![text("Day"), Cell::Date { day }]),
            line(RowKind::Line, vec![text("Page"), Cell::Link { address }]),
        ],
    )])
}

/// Reads the cells of a sheet.
fn cells(content: Vec<u8>, sheet: &str) -> Vec<Vec<Data>> {
    let mut file: Xlsx<_> = Xlsx::new(Cursor::new(content)).expect("an Excel file");
    let range = file.worksheet_range(sheet).expect("the sheet");
    range.rows().map(<[Data]>::to_vec).collect()
}

fn records(content: &[u8]) -> Vec<Vec<String>> {
    let content = std::str::from_utf8(content).expect("UTF-8");
    let content = content.strip_prefix(MARK).expect("the mark of UTF-8");
    let mut reader = ::csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(content.as_bytes());
    let records = reader.records().map(|record| record.expect("a record"));
    records
        .map(|record| record.iter().map(str::to_owned).collect())
        .collect()
}

#[test]
fn excel_has_real_numbers_and_days() {
    let read = cells(
        excel(&example()).expect("a file"),
        "Estado de situación financiera",
    );
    assert_eq!(read[0][1], Data::String("2026, \"Q3\"".into()));
    assert_eq!(read[1][0], Data::String("Pérdida".into()));
    assert_eq!(read[1][1], Data::Float(-641_000_000.0));
    assert_eq!(read[2][1], Data::Float(0.469_129_511_677_392_3));
    assert_eq!(read[3][1], Data::Empty);
    let Data::DateTime(day) = &read[4][1] else {
        panic!("{:?} is not a day", read[4][1]);
    };
    assert_eq!(day.to_ymd_hms_milli(), (2026, 9, 30, 0, 0, 0, 0));
    assert_eq!(
        read[5][1],
        Data::String("https://www.sec.gov/Archives/edgar/data/12927/a.htm".into())
    );
}

#[test]
fn csv_has_all_digits_and_a_point_for_decimals() {
    let content = csv(&example()).expect("a file");
    let read = records(&content);
    assert_eq!(read[0], ["Línea", "2026, \"Q3\""]);
    assert_eq!(read[1], ["Pérdida", "-641000000"]);
    assert_eq!(read[2], ["Margin", "0.4691295116773923"]);
    assert_eq!(read[3], ["Missing", ""]);
    assert_eq!(read[4], ["Day", "2026-09-30"]);
}

#[test]
fn a_text_is_never_a_formula() {
    let rows = FORMULAS.map(|one| line(RowKind::Line, vec![text(one), number("-1", Style::Whole)]));
    let workbook = workbook(vec![sheet("Sheet", rows.to_vec())]);

    for record in records(&csv(&workbook).expect("a file")) {
        assert!(record[0].trim_start().starts_with('\''), "{record:?}");
        // A negative number is not a text.
        assert_eq!(record[1], "-1");
    }

    let content = excel(&workbook).expect("a file");
    for (read, written) in cells(content.clone(), "Sheet").iter().zip(FORMULAS) {
        assert_eq!(read[0], Data::String(written.into()));
    }
    let mut file: Xlsx<_> = Xlsx::new(Cursor::new(content)).expect("an Excel file");
    let formulas = file.worksheet_formula("Sheet").expect("the sheet");
    assert!(formulas.is_empty());
}

/// In many countries `;` divides the cells, so a text can start a new cell in its middle.
#[test]
fn a_part_of_a_text_is_never_a_formula() {
    for (written, safe) in [
        ("Revenue;=1+1;", "Revenue;'=1+1;"),
        ("Revenue; =1+1", "Revenue;' =1+1"),
        ("Revenue\t@A1", "Revenue\t'@A1"),
        ("Revenue\n+1", "Revenue\n'+1"),
        ("Costs; net-of-tax = all", "Costs; net-of-tax = all"),
    ] {
        let sheet = sheet("Sheet", vec![line(RowKind::Line, vec![text(written)])]);
        let file = csv(&workbook(vec![sheet])).expect("a file");
        assert_eq!(records(&file)[0][0], safe);
    }
}

#[test]
fn a_file_that_the_format_does_not_allow_is_an_error() {
    let two = workbook(vec![sheet("One", vec![]), sheet("Two", vec![])]);
    assert!(matches!(csv(&two), Err(ExportError::Sheets(2))));
    excel(&two).expect("two sheets");

    let long = "A name that is longer than Excel allows";
    let long = workbook(vec![sheet(long, vec![])]);
    assert!(matches!(excel(&long), Err(ExportError::Excel(_))));

    let uneven = [vec![text("a"), text("b")], vec![text("c")]];
    let uneven = uneven.map(|cells| line(RowKind::Line, cells)).to_vec();
    assert!(matches!(
        csv(&workbook(vec![sheet("Sheet", uneven)])),
        Err(ExportError::Csv(_))
    ));
}

#[test]
fn a_workbook_with_an_unknown_field_is_refused() {
    let read = |cell: &str| serde_json::from_str::<Cell>(cell);
    assert_eq!(
        read(r#"{"kind":"number","value":"0.10","style":"percent"}"#).expect("a cell"),
        number("0.10", Style::Percent)
    );
    assert_eq!(read(r#"{"kind":"empty"}"#).expect("a cell"), Cell::Empty {});
    assert!(read(r#"{"kind":"empty","text":"a"}"#).is_err());
    assert!(read(r#"{"kind":"formula","text":"=1"}"#).is_err());
}

#[test]
fn a_sheet_with_too_many_links_keeps_the_addresses() {
    let link = |number: usize| Cell::Link {
        address: format!("https://www.sec.gov/{number}"),
    };
    let rows = (0..65_535).map(|number| line(RowKind::Line, vec![link(number)]));
    let content = excel(&workbook(vec![sheet("Sources", rows.collect())])).expect("a file");
    let read = cells(content.clone(), "Sources");
    assert_eq!(
        read[65_534][0],
        Data::String("https://www.sec.gov/65534".into())
    );

    let mut archive = zip::ZipArchive::new(Cursor::new(content)).expect("an archive");
    let mut page = String::new();
    let mut file = archive
        .by_name("xl/worksheets/sheet1.xml")
        .expect("the sheet");
    file.read_to_string(&mut page).expect("a text");
    assert_eq!(page.matches("<hyperlink ").count(), 65_530);
}

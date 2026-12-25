use std::collections::{HashMap, HashSet};

use rust_decimal::Decimal;
use rust_xlsxwriter::{
    Color, DocProperties, Format, FormatAlign, FormatBorder, Url, Workbook as File, Worksheet,
};

use crate::{Cell, ExportError, RowKind, Sheet, Style, Workbook};

const DAY: &str = "yyyy-mm-dd";
/// Excel repairs a sheet with more links than this. The other addresses are texts.
const MOST_LINKS: usize = 65_530;
/// Color of the line above a sum.
const RULE: Color = Color::Gray;

/// What decides how a cell looks.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Look {
    kind: RowKind,
    content: Content,
    depth: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Content {
    Words,
    /// The name of a column stands above its numbers, at the right.
    NameOfNumbers,
    Number(Style),
    Day,
    Link,
}

/// Writes all sheets to an Excel file. A cell with a number has the number, not a text.
///
/// Excel keeps about 15 digits of a number, so a sheet that needs every digit has the number as a text too.
///
/// # Errors
///
/// Fails if a name of a sheet, a text or the number of rows is not one that Excel accepts.
pub fn excel(workbook: &Workbook) -> Result<Vec<u8>, ExportError> {
    let mut file = File::new();
    file.set_properties(&DocProperties::new().set_title(&workbook.title));
    let mut looks = HashMap::new();
    for sheet in &workbook.sheets {
        write_sheet(file.add_worksheet(), sheet, &mut looks)?;
    }
    Ok(file.save_to_buffer()?)
}

fn write_sheet(
    page: &mut Worksheet,
    sheet: &Sheet,
    looks: &mut HashMap<Look, Format>,
) -> Result<(), ExportError> {
    page.set_name(&sheet.name)?;
    page.set_freeze_panes(sheet.frozen.rows, sheet.frozen.columns)?;
    page.set_landscape().set_print_fit_to_pages(1, 0);
    for (column, width) in (0..).zip(&sheet.widths) {
        page.set_column_width(column, *width)?;
    }
    let numbers = columns_with_numbers(sheet);
    let mut links = 0;
    for (number, row) in (0..).zip(&sheet.rows) {
        for (place, (column, cell)) in (0..).zip(&row.cells).enumerate() {
            let content = match cell {
                Cell::Text { .. } if row.kind == RowKind::Header && numbers.contains(&place) => {
                    Content::NameOfNumbers
                }
                Cell::Link { .. } if links < MOST_LINKS => {
                    links += 1;
                    Content::Link
                }
                Cell::Empty {} | Cell::Text { .. } | Cell::Link { .. } => Content::Words,
                Cell::Number { style, .. } => Content::Number(*style),
                Cell::Date { .. } => Content::Day,
            };
            let look = Look {
                kind: row.kind,
                content,
                depth: if place == 0 { row.depth } else { 0 },
            };
            let format = looks.entry(look).or_insert_with(|| format_of(look));
            write_cell(page, (number, column), cell, look, format)?;
        }
    }
    Ok(())
}

fn columns_with_numbers(sheet: &Sheet) -> HashSet<usize> {
    let cells = sheet
        .rows
        .iter()
        .flat_map(|row| row.cells.iter().enumerate());
    cells
        .filter(|(_, cell)| matches!(cell, Cell::Number { .. }))
        .map(|(place, _)| place)
        .collect()
}

fn write_cell(
    page: &mut Worksheet,
    (row, column): (u32, u16),
    cell: &Cell,
    look: Look,
    format: &Format,
) -> Result<(), ExportError> {
    match cell {
        Cell::Empty {} => page.write_blank(row, column, format)?,
        Cell::Text { text } => page.write_string_with_format(row, column, text, format)?,
        Cell::Number { value, .. } => {
            page.write_number_with_format(row, column, nearest(*value)?, format)?
        }
        Cell::Date { day } => page.write_datetime_with_format(row, column, day, format)?,
        Cell::Link { address } if look.content == Content::Link => {
            page.write_url_with_format(row, column, Url::new(address), format)?
        }
        Cell::Link { address } => page.write_string_with_format(row, column, address, format)?,
    };
    Ok(())
}

/// Returns the number of Excel that is nearest. Reading the digits is exact, and other ways are not.
fn nearest(value: Decimal) -> Result<f64, ExportError> {
    let digits = value.normalize().to_string();
    digits.parse().map_err(|_| ExportError::Number(value))
}

fn format_of(look: Look) -> Format {
    let mut format = match look.content {
        Content::Words => Format::new().set_indent(look.depth),
        Content::NameOfNumbers => Format::new().set_align(FormatAlign::Right),
        Content::Number(style) => Format::new().set_num_format(pattern(style)),
        Content::Day => Format::new()
            .set_num_format(DAY)
            .set_align(FormatAlign::Right),
        Content::Link => Format::new().set_hyperlink(),
    };
    if look.kind != RowKind::Line {
        format = format.set_bold();
    }
    match look.kind {
        RowKind::Header => format.set_border_bottom(FormatBorder::Thin),
        RowKind::Total => format
            .set_border_top(FormatBorder::Thin)
            .set_border_top_color(RULE),
        RowKind::Title | RowKind::Group | RowKind::Line => format,
    }
}

const fn pattern(style: Style) -> &'static str {
    match style {
        Style::Whole => "#,##0",
        Style::OneDecimal => "#,##0.0",
        Style::TwoDecimals => "#,##0.00",
        Style::Percent => "0.0%",
    }
}

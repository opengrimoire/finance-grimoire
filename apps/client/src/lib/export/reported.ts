import type { ReportedStatement } from "$lib/backend";
import { lengthOf } from "$lib/format/format";
import { reportedTable } from "$lib/statements/reported";
import { type ExportTable, type Language, type TableCell, type TableRow, unitCell, WIDTHS } from "./table";
import { dateCell, EMPTY, textCell } from "./workbook";

/** Prepares a statement for a file with the lines and the words of the company. */
export function reportedExport(
  statement: ReportedStatement,
  owner: string,
  title: string,
  language: Language,
): ExportTable {
  const { t, format } = language;
  const { form, filed, accession } = statement.filing;
  const { rows } = reportedTable(statement, t, format);
  // The table has the oldest period first.
  const periods = statement.periods.toReversed();
  return {
    sheet: t.export.sheets.reported,
    title,
    remarks: [`${statement.title}. ${t.source.filed(form, format.date(filed))} (${accession}).`],
    fixed: 2,
    columns: [
      { heads: [t.export.line, t.compare.end].map(textCell), name: t.export.line, width: WIDTHS.line },
      { heads: [textCell(t.export.unit)], name: t.export.unit, width: WIDTHS.unit },
      ...periods.map((period) => {
        const over = t.columnPeriods[lengthOf(period)];
        // Two periods with the same words and the same end can still start on other days.
        const isAlone =
          periods.filter((one) => one.end === period.end && lengthOf(one) === lengthOf(period)).length === 1;
        const name = `${over} ${period.end}`;
        return {
          heads: [textCell(over), dateCell(period.end)],
          name: isAlone ? name : `${name} (${period.start ?? ""})`,
          width: WIDTHS.number,
        };
      }),
    ],
    rows: rows.map(({ label, depth, total, figures }): TableRow => {
      if (figures.length === 0) return { kind: "group", depth, cells: [textCell(label)] };
      const cells = figures.map((figure): TableCell =>
        figure ? { kind: "figure", figure, company: owner, line: label } : EMPTY,
      );
      return {
        kind: total === true ? "total" : "line",
        depth,
        cells: [textCell(label), unitCell(figures), ...cells],
      };
    }),
  };
}

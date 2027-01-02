import { type Backend, type Figure, METHODS, type ReadyOutlook } from "$lib/backend";
import { FORECAST_MEASURE, pastOf } from "$lib/company/forecast";
import { measureLabel } from "$lib/statements/standard";
import { standardRemark } from "./standard";
import {
  type ExportTable,
  type Language,
  namedColumn,
  numberCell,
  type TableCell,
  unitCell,
  WIDTHS,
} from "./table";
import { countCell, dateCell, EMPTY, textCell } from "./workbook";

const PERCENT = "percent";

/** The next quarters and the forecasts of the past. */
export interface ForecastTables {
  readonly next: ExportTable;
  readonly past: ExportTable;
}

/** Writes both ends of a range, or two empty cells. */
const rangeCells = (range: { low: string; high: string } | null, unit: string): TableCell[] =>
  range ? [numberCell(range.low, unit), numberCell(range.high, unit)] : [EMPTY, EMPTY];

/** Prepares the forecast of a company for a file, with every test in the past. */
export async function forecastExport(
  backend: Backend,
  company: string,
  owner: string,
  outlook: ReadyOutlook,
  language: Language,
): Promise<ForecastTables> {
  const { t, format } = language;
  const { forecast: names } = t;
  const { ahead, tests, unit } = outlook;
  const figures = await backend.outlookFigures(company);
  if (figures.length !== ahead.length + 2 * tests.length)
    throw new Error("The forecast changed while the file was made");
  const standard = await standardRemark(backend, company, language);

  const cellOf = (figure: Figure | undefined, line: string): TableCell =>
    figure ? { kind: "figure", figure, company: owner, line } : EMPTY;
  const money = unitCell(figures);
  const range = [namedColumn(t.export.low, WIDTHS.number), namedColumn(t.export.high, WIDTHS.number)];
  const quarter = namedColumn(names.quarter, WIDTHS.day);
  const unitColumn = namedColumn(t.export.unit, WIDTHS.unit);
  const method = namedColumn(names.method, WIDTHS.company);
  // In CSV, the unit of an error has no other place than its name.
  const errorColumn = (name: string) => ({
    ...namedColumn(name, WIDTHS.unit),
    name: `${name} (${t.export.partOfOne})`,
  });

  const next: ExportTable = {
    sheet: t.export.sheets.next,
    title: [owner, names.name, names.next].join(", "),
    remarks: [...standard, names.known(format.date(outlook.day))],
    fixed: 1,
    columns: [quarter, unitColumn, method, namedColumn(names.value, WIDTHS.number), ...range],
    rows: ahead.map((one, index) => ({
      kind: "line",
      depth: 0,
      cells: [
        textCell(format.quarter(one.quarter)),
        money,
        textCell(names.names[outlook.method]),
        cellOf(figures[index], names.name),
        ...rangeCells(one.range, unit),
      ],
    })),
  };
  const past: ExportTable = {
    sheet: t.export.sheets.past,
    title: [owner, names.name, names.past].join(", "),
    remarks: standard,
    fixed: 1,
    columns: [
      quarter,
      namedColumn(names.ahead, WIDTHS.unit),
      namedColumn(names.made, WIDTHS.day),
      unitColumn,
      method,
      namedColumn(names.value, WIDTHS.number),
      ...range,
      namedColumn(names.actual, WIDTHS.number),
      namedColumn(t.export.published, WIDTHS.day),
      errorColumn(names.error),
      ...METHODS.map((one) => errorColumn(`${names.error}, ${names.names[one]}`)),
    ],
    rows: pastOf(tests, undefined).map((test) => {
      const position = ahead.length + 2 * tests.indexOf(test);
      return {
        kind: "line",
        depth: 0,
        cells: [
          textCell(format.quarter(test.quarter)),
          countCell(test.step),
          dateCell(test.day),
          money,
          textCell(names.names[test.method]),
          cellOf(figures[position], names.name),
          ...rangeCells(test.range, unit),
          cellOf(figures[position + 1], measureLabel(FORECAST_MEASURE, t)),
          dateCell(test.published),
          ...[test.error, ...test.errors].map((error) => numberCell(error, PERCENT)),
        ],
      };
    }),
  };
  return { next, past };
}

import { type Figure, type SourceName, SOURCES } from "$lib/backend";
import { type Placed, sourcesSheet } from "./sources";
import {
  type ExportTable,
  exactUnit,
  figuresIn,
  type Language,
  numberCell,
  type TableCell,
  WIDTHS,
} from "./table";
import {
  cellName,
  EMPTY,
  type Sheet,
  type SheetCell,
  type SheetRow,
  textCell,
  type Workbook,
} from "./workbook";

/** Writes the content of a table, with the words for units that a kind of file has. */
function plainCell(cell: TableCell, unitOf: (unit: string) => string): SheetCell {
  if (cell.kind === "unit") return textCell([...new Set(cell.units.map(unitOf))].join(", "));
  if (cell.kind !== "figure") return cell;
  // A number that is missing is an empty cell, and never a zero. Its reason is in the list of sources.
  const { figure } = cell;
  return "value" in figure ? numberCell(figure.value, figure.unit) : EMPTY;
}

const rowOf = (kind: SheetRow["kind"], ...cells: readonly SheetCell[]): SheetRow => ({
  kind,
  depth: 0,
  cells,
});

const everyFigure = (tables: readonly ExportTable[]): Figure[] =>
  tables.flatMap(({ rows }) => rows.flatMap(figuresIn));

/** The archive of the files with prices. Every price that the user did not type comes from it. */
const PRICE_ARCHIVE: SourceName = "sec";

/** Finds the archives that give some numbers and the numbers behind them, in the order of `SOURCES`. */
function archivesOf(figures: readonly Figure[]): SourceName[] {
  const found = new Set<SourceName>();
  const visit = (figure: Figure): void => {
    if (figure.state === "reported") found.add(figure.source.filing.source);
    if (figure.state === "price" && figure.origin.name !== "typed") found.add(PRICE_ARCHIVE);
    if ("inputs" in figure) figure.inputs.forEach(visit);
  };
  figures.forEach(visit);
  return SOURCES.filter((name) => found.has(name));
}

/** Says who gives the numbers of a table. */
function aboutOf(table: ExportTable, day: string, { t, format }: Language): string[] {
  const figures = everyFigure([table]);
  return [
    `${t.export.from(
      archivesOf(figures).map((name) => t.export.archives[name].about),
      format.date(day),
    )} ${t.export.list}`,
    ...(figures.some(({ state }) => state === "forecast") ? [t.export.forecasts] : []),
    ...(figures.some(hasTypedPrice) ? [t.export.typed] : []),
  ];
}

/** Makes the sheet of a table, and lists where its numbers stand. */
function sheetOf(table: ExportTable, day: string, language: Language): { sheet: Sheet; placed: Placed[] } {
  const { format } = language;
  const { columns, sheet: name } = table;
  const names = Array.from({ length: Math.max(...columns.map(({ heads }) => heads.length)) }, (_, row) =>
    rowOf("header", ...columns.map(({ heads }) => heads[row] ?? EMPTY)),
  );
  const top = [
    rowOf("title", textCell(table.title)),
    ...[...aboutOf(table, day, language), ...table.remarks].map((remark) => rowOf("line", textCell(remark))),
    rowOf("line"),
    ...names,
  ];
  // Excel shows a percent as one, so its cells need another word than the exact values.
  const unitOf = (unit: string): string => format.unit(unit);
  const placed = table.rows.flatMap(({ cells }, row) =>
    cells.flatMap((cell, column): Placed[] => {
      if (cell.kind !== "figure") return [];
      const { figure, company, line } = cell;
      return [{ figure, company, line, sheet: name, cell: cellName(top.length + row, column) }];
    }),
  );
  return {
    sheet: {
      name,
      widths: columns.map(({ width }) => width),
      frozen: { rows: top.length, columns: table.fixed },
      rows: [
        ...top,
        ...table.rows.map(({ kind, depth, cells }) => ({
          kind,
          depth,
          cells: cells.map((cell) => plainCell(cell, unitOf)),
        })),
      ],
    },
    placed,
  };
}

/**
 * Makes a file for Excel: a sheet for each table, and one with the source of every number.
 *
 * @param day - Today, as an ISO date.
 */
export function excelOf(
  title: string,
  tables: readonly ExportTable[],
  day: string,
  language: Language,
): Workbook {
  const sheets = tables.map((table) => sheetOf(table, day, language));
  const placed = sheets.flatMap((one) => one.placed);
  return { title, sheets: [...sheets.map(({ sheet }) => sheet), sourcesSheet(placed, language)] };
}

/** Returns whether a price that the user typed is inside a figure. */
function hasTypedPrice(figure: Figure): boolean {
  if (figure.state === "price") return figure.origin.name === "typed";
  return "inputs" in figure && figure.inputs.some(hasTypedPrice);
}

/** Says who gives the numbers of a row. */
function originOf(figures: readonly Figure[], { t }: Language): string {
  const { origins, archives } = t.export;
  if (figures.length === 0) return "";
  const names = archivesOf(figures).map((name) => archives[name].name);
  if (figures.some(({ state }) => state === "forecast")) return origins.forecast(names);
  return figures.some(hasTypedPrice) ? origins.typed(names) : origins.regulator(names);
}

/** Makes a file with only one table: one row of names, and then the numbers with all their digits. */
export function csvOf(table: ExportTable, language: Language): Workbook {
  const { columns, title, sheet: name } = table;
  const rows = table.rows.map((row): SheetRow => {
    const cells = columns.map((_, column) =>
      plainCell(row.cells[column] ?? EMPTY, (unit) => exactUnit(unit, language)),
    );
    return { kind: row.kind, depth: 0, cells: [...cells, textCell(originOf(figuresIn(row), language))] };
  });
  const names = [...columns.map((column) => column.name), language.t.export.origin];
  return {
    title,
    sheets: [
      {
        name,
        widths: [...columns.map(({ width }) => width), WIDTHS.text],
        frozen: { rows: 1, columns: 0 },
        rows: [rowOf("header", ...names.map(textCell)), ...rows],
      },
    ],
  };
}

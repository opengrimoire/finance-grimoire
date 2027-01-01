import type { Figure } from "$lib/backend";
import { isPerUnit, type Measure, measureOf } from "$lib/format/format";
import type { Words } from "$lib/texts/index.svelte";
import { type NumberStyle, type RowKind, type SheetCell, textCell } from "./workbook";

export type Language = Pick<Words, "format" | "t">;

/** A number of a table, with everything that explains it. */
export interface FigureCell {
  readonly kind: "figure";
  readonly figure: Figure;
  /** Name of the company. */
  readonly company: string;
  /** Name of the line that the number belongs to. */
  readonly line: string;
}

/** The unit of the numbers of a row. The words depend on the kind of file. */
export interface UnitCell {
  readonly kind: "unit";
  readonly units: readonly string[];
}

/** What stands in a cell before the table has a file. */
export type TableCell = SheetCell | FigureCell | UnitCell;

export interface TableColumn {
  /** The names above the column, from the top. */
  readonly heads: readonly SheetCell[];
  /** The one name that a CSV file has. No other column has the same. */
  readonly name: string;
  /** In digits. */
  readonly width: number;
}

export interface TableRow {
  readonly kind: RowKind;
  readonly depth: number;
  readonly cells: readonly TableCell[];
}

/** A table for a file. */
export interface ExportTable {
  /** Name of its sheet. */
  readonly sheet: string;
  readonly title: string;
  /** Sentences below the title. */
  readonly remarks: readonly string[];
  /** Columns at the left that stay in view. */
  readonly fixed: number;
  readonly columns: readonly TableColumn[];
  readonly rows: readonly TableRow[];
}

/** Widths of columns, in digits. */
export const WIDTHS = { line: 46, company: 28, unit: 16, number: 20, day: 13, text: 24 } as const;

const STYLES: Readonly<Record<Measure, NumberStyle>> = {
  money: "whole",
  per_share: "two_decimals",
  shares: "whole",
  percent: "percent",
  ratio: "two_decimals",
  days: "whole",
  index: "one_decimal",
};

/** Makes the cell of a value. */
export const numberCell = (value: string, unit: string): SheetCell => ({
  kind: "number",
  value,
  style: STYLES[measureOf(unit)],
});

/** Makes a column with only one name, in the first row of the names. */
export const namedColumn = (name: string, width: number): TableColumn => ({
  heads: [textCell(name)],
  name,
  width,
});

/** Names a unit as the exact values have it. A percent is there a part of 1. */
export function exactUnit(unit: string, { format, t }: Language): string {
  const measure = measureOf(unit);
  if (measure === "percent") return t.export.partOfOne;
  if (measure === "money") return unit;
  if (measure !== "per_share") return format.unit(unit);
  const code = unit.split("/", 1)[0] ?? unit;
  return isPerUnit(unit) ? t.units.perUnit(code) : t.units.perShare(code);
}

/** Makes the cell with the unit of some figures. Figures without a number have none. */
export const unitCell = (figures: readonly (Figure | undefined)[]): UnitCell => ({
  kind: "unit",
  units: [...new Set(figures.flatMap((figure) => (figure && "value" in figure ? [figure.unit] : [])))],
});

/** Returns the figures in a row of a table. */
export const figuresIn = ({ cells }: TableRow): Figure[] =>
  cells.flatMap((cell) => (cell.kind === "figure" ? [cell.figure] : []));

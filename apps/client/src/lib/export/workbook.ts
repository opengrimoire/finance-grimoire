/** How a table program shows a number. The cell keeps all digits that the program can keep. */
export type NumberStyle = "whole" | "one_decimal" | "two_decimals" | "percent";

/** What stands in a cell of a file. The core writes it without a change. */
export type SheetCell =
  | { readonly kind: "empty" }
  | { readonly kind: "text"; readonly text: string }
  /** The value has the digits of the core, because a number of JavaScript cannot hold all of them. */
  | { readonly kind: "number"; readonly value: string; readonly style: NumberStyle }
  | { readonly kind: "date"; readonly day: string }
  | { readonly kind: "link"; readonly address: string };

/** What a row is. It decides how the row looks. */
export type RowKind = "title" | "header" | "group" | "total" | "line";

export interface SheetRow {
  readonly kind: RowKind;
  /** Steps of indent of the first cell. */
  readonly depth: number;
  readonly cells: readonly SheetCell[];
}

export interface Sheet {
  /** Name on its tab. */
  readonly name: string;
  /** Width of each column, in digits. */
  readonly widths: readonly number[];
  /** Rows and columns that stay in view. */
  readonly frozen: { readonly rows: number; readonly columns: number };
  readonly rows: readonly SheetRow[];
}

/** The sheets of a file. It has the shape of `Workbook` in `crates/fg-export`. */
export interface Workbook {
  readonly title: string;
  readonly sheets: readonly Sheet[];
}

/** Kinds of files that the app writes. */
export type FileFormat = "csv" | "excel";

export const EMPTY: SheetCell = { kind: "empty" };

/** Makes a cell with words, or an empty one without words. */
export const textCell = (text: string | null | undefined): SheetCell =>
  text === undefined || text === null || text === "" ? EMPTY : { kind: "text", text };

/** Makes a cell with a day, or an empty one without a day. */
export const dateCell = (day: string | null | undefined): SheetCell =>
  day === undefined || day === null ? EMPTY : { kind: "date", day };

/** Makes a cell with a whole number. */
export const countCell = (count: number): SheetCell => ({
  kind: "number",
  value: String(count),
  style: "whole",
});

const LETTERS = 26;
const FIRST_LETTER = "A".charCodeAt(0);

/** Names a cell as a table program does it, such as `C8`. Both positions count from 0. */
export function cellName(row: number, column: number): string {
  let letters = "";
  for (let rest = column; rest >= 0; rest = Math.floor(rest / LETTERS) - 1)
    letters = String.fromCharCode(FIRST_LETTER + (rest % LETTERS)) + letters;
  return `${letters}${String(row + 1)}`;
}

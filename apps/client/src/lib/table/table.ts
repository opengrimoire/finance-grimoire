import type { Showable } from "$lib/backend";
import { currencyOf } from "$lib/format/format";

/** A period of a table. */
export interface Column {
  readonly key: string;
  /** Small line above the name, for example "Year to". */
  readonly over?: string | undefined;
  readonly name: string;
}

/** A line of a table. */
export interface Row<F extends Showable> {
  readonly key: string;
  readonly label: string;
  /** The usual name of what a heading asks. It stands beside the label. */
  readonly note?: string | undefined;
  /** Steps of indent. */
  readonly depth: number;
  /** A total is heavier and has a thin rule above. */
  readonly total?: boolean | undefined;
  /** One figure per column, or no list when the row is only a heading. There is none where the row has no such period. */
  readonly figures: readonly (F | undefined)[];
  /** The day of each figure, for a table whose rows end on different days. */
  readonly days?: readonly (string | undefined)[] | undefined;
}

/** Returns the figures of a row. A row can have a column without its period. */
export const figuresOf = <F extends Showable>(row: Row<F>): F[] =>
  row.figures.filter((figure) => figure !== undefined);

/** Names a number by its row and column, so it stays the same number when the table changes. */
export interface Cell {
  readonly row: string;
  readonly column: string;
}

/**
 * Finds the currencies of each column, for a table whose numbers are in more than one. A company can change the
 * currency of its filings, and the numbers before and after the change are not comparable.
 *
 * @param count - How many columns the table has.
 * @returns The currency codes of each column, or nothing when the table has at most one currency.
 */
export function currenciesOf(
  rows: readonly Row<Showable>[],
  count: number,
): readonly (readonly string[])[] | undefined {
  const columns = Array.from({ length: count }, () => new Set<string>());
  for (const row of rows) {
    row.figures.forEach((figure, column) => {
      const currency = figure && "value" in figure ? currencyOf(figure.unit) : undefined;
      if (currency !== undefined) columns[column]?.add(currency);
    });
  }
  const all = new Set(columns.flatMap((column) => [...column]));
  return all.size > 1 ? columns.map((column) => [...column].sort()) : undefined;
}

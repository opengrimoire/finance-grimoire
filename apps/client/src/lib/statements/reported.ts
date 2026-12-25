import type { Figure, Period, ReportedStatement, Showable } from "$lib/backend";
import { type Format, lengthOf, scaleOf } from "$lib/format/format";
import type { Column, Row } from "$lib/table/table";
import type { Texts } from "$lib/texts/en";

/** The content of a table. */
export interface TableContent<F extends Showable> {
  readonly columns: readonly Column[];
  readonly rows: readonly Row<F>[];
  readonly scale: number;
}

const keyOf = ({ start, end }: Period): string => `${start ?? ""}/${end}`;

/** Prepares a statement as the company wrote it. The newest period moves to the right side. */
export function reportedTable(
  statement: ReportedStatement,
  texts: Texts,
  format: Format,
): TableContent<Figure> {
  return {
    columns: statement.periods.toReversed().map((period) => ({
      key: keyOf(period),
      over: texts.columnPeriods[lengthOf(period)],
      name: format.date(period.end),
    })),
    // A statement can have the same words in two lines, so the position names the line.
    rows: statement.rows.map(({ label, depth, total, figures }, index) => ({
      key: String(index),
      label,
      depth,
      total,
      figures: figures.toReversed(),
    })),
    scale: scaleOf(statement.rows.flatMap((row) => row.figures)),
  };
}

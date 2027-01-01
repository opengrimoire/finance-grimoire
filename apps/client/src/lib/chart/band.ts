import type { Showable } from "$lib/backend";
import { measureOf } from "$lib/format/format";
import { type ChartSeries, type Slot } from "./chart";
import { figuresOf, type Row } from "$lib/table/table";

/** The rows of a table in its chart. The place in the list gives a row its color, which it keeps. */
export type Picked = readonly (string | undefined)[];

const SLOTS = [0, 1, 2, 3, 4] as const satisfies readonly Slot[];
/** Most rows in the chart of a table. */
export const MOST_PICKED = SLOTS.length;

/** Finds the color of a row, or nothing when the row is not in the chart. */
export const slotOf = (picked: Picked, row: string): Slot | undefined =>
  SLOTS.find((slot) => picked[slot] === row);

/** Adds a row to the chart or removes it. Returns nothing when there is no free color. */
export function toggled(picked: Picked, row: string): Picked | undefined {
  const slot = slotOf(picked, row) ?? SLOTS.find((one) => picked[one] === undefined);
  if (slot === undefined) return undefined;
  return SLOTS.map((one) => {
    if (one !== slot) return picked[one];
    return picked[one] === row ? undefined : row;
  });
}

/** Rows with the same unit. */
export interface BandChart {
  readonly unit: string;
  readonly kind: "line" | "bar";
  readonly series: readonly ChartSeries[];
}

/** The charts of the chosen rows, and the names of the rows without any number. */
export interface Band {
  readonly charts: readonly BandChart[];
  readonly empty: readonly string[];
}

/**
 * Splits the chosen rows into one chart for each unit, because a chart has only one axis. A row whose company
 * changed its currency is in one chart for each currency, with the numbers of that currency only.
 *
 * @param hasBars - Whether the periods suit bars. Money of one row then has bars, and several rows have lines.
 */
export function bandOf(rows: readonly Row<Showable>[], picked: Picked, hasBars: boolean): Band {
  const units = new Map<string, ChartSeries[]>();
  const empty: string[] = [];
  for (const slot of SLOTS) {
    const row = rows.find(({ key }) => key === picked[slot]);
    if (!row) continue;
    const found = new Set(figuresOf(row).flatMap((figure) => ("value" in figure ? [figure.unit] : [])));
    if (found.size === 0) empty.push(row.label);
    for (const unit of found) {
      const points = row.figures.map((figure, index) => {
        if (!figure || ("value" in figure && figure.unit !== unit)) return undefined;
        return { figure, day: row.days?.[index] };
      });
      const series = { key: row.key, name: row.label, slot, points };
      units.set(unit, [...(units.get(unit) ?? []), series]);
    }
  }
  const charts = [...units].map(([unit, series]): BandChart => {
    const isBar = hasBars && series.length === 1 && measureOf(unit) === "money";
    return { unit, kind: isBar ? "bar" : "line", series };
  });
  return { charts, empty };
}

import { scaleLinear } from "d3-scale";
import { symbol, symbolCircle, symbolCross, symbolDiamond2, symbolSquare, symbolTriangle } from "d3-shape";
import type { Range, Showable } from "$lib/backend";
import { shift } from "$lib/format/decimal";

/** Place of a color in the fixed order of the series. There are never more than five. */
export type Slot = 0 | 1 | 2 | 3 | 4;

/** Classes of the colors, by slot. */
export const STROKES = [
  "stroke-series-1",
  "stroke-series-2",
  "stroke-series-3",
  "stroke-series-4",
  "stroke-series-5",
] as const;
export const FILLS = [
  "fill-series-1",
  "fill-series-2",
  "fill-series-3",
  "fill-series-4",
  "fill-series-5",
] as const;

/** Shapes of the series, by slot. They tell the series apart without their colors. */
const SHAPES = [symbolCircle, symbolSquare, symbolDiamond2, symbolTriangle, symbolCross] as const;
/** Area of a shape in square pixels. A circle has a radius of 4. */
const SHAPE_AREA = 50;

/** Draws the shape of a series around the point (0, 0). */
export const shapeOf = (slot: Slot): string => symbol(SHAPES[slot], SHAPE_AREA)() ?? "";

/** A period of the horizontal axis. */
export interface ChartColumn {
  readonly key: string;
  /** Place on the axis. Only the distances count. They are days when the points have their own day. */
  readonly at: number;
  /** Text below the axis. A column without one has only its name. */
  readonly tick?: string | undefined;
  /** Complete name, for the note of the pointer and for a screen reader. */
  readonly name: string;
}

/** A number of a series, or a state without a number, which leaves a gap. */
export interface ChartPoint {
  readonly figure: Showable;
  readonly range?: Range | undefined;
  /** Its own day, when the series of a column end on different days. It is also its place on the axis. */
  readonly day?: string | undefined;
}

export interface ChartSeries {
  readonly key: string;
  readonly name: string;
  readonly slot: Slot;
  /** One entry per column. */
  readonly points: readonly (ChartPoint | undefined)[];
  /** The first column whose number is not known yet. The line is dashed from there. */
  readonly expectedFrom?: number | undefined;
}

/** A place in the chart. */
export interface ChartCell {
  readonly column: number;
  readonly series: number;
}

/** Counts the days to a date, for a place on the axis. */
export const daysTo = (day: string): number => Date.parse(day) / DAY;

/** The part of a series that the chart can draw. */
export interface Drawn {
  readonly column: number;
  readonly value: number;
  readonly low: number;
  readonly high: number;
}

/** The vertical axis. */
export interface Axis {
  readonly least: number;
  readonly most: number;
  readonly ticks: readonly number[];
  /** Decimals that the ticks need. */
  readonly decimals: number;
}

const DAY = 24 * 60 * 60 * 1000;

/** A chart has from three to five lines. */
const LINES = [4, 3, 5] as const;
const LEAST_LINES = 3;
const MOST_LINES = 5;

/** Returns the numbers of a series as the axis writes them. A line only needs floating point. */
export function drawn(series: ChartSeries, power: number): (Drawn | undefined)[] {
  const read = (value: string): number => Number(shift(value, power));
  return series.points.map((point, column) => {
    if (!point || !("value" in point.figure)) return undefined;
    const value = read(point.figure.value);
    const { low, high } = point.range ?? { low: point.figure.value, high: point.figure.value };
    return { column, value, low: read(low), high: read(high) };
  });
}

/**
 * Finds an axis on round numbers around all values. It starts at zero when the values are far from each other,
 * because the zero then costs little space.
 *
 * @param withZero - Puts zero on the axis in any case. A bar has no meaning without it.
 */
export function axisOf(values: readonly number[], withZero = false): Axis {
  const known = values.length > 0 ? values : [0, 1];
  let least = Math.min(...known);
  let most = Math.max(...known);
  if (least > 0 && (withZero || least < most / 2)) least = 0;
  if (most < 0 && (withZero || most > least / 2)) most = 0;
  if (least === most) [least, most] = [Math.min(0, least), Math.max(0, most) || 1];
  const tries = LINES.map((count) => {
    const axis = scaleLinear().domain([least, most]).nice(count);
    return { axis, ticks: axis.ticks(count) };
  });
  const usual = tries.find(({ ticks }) => ticks.length >= LEAST_LINES && ticks.length <= MOST_LINES);
  const { axis, ticks } = usual ?? tries[0] ?? { axis: scaleLinear(), ticks: [] };
  const [start = least, end = most] = axis.domain();
  const step = (ticks[1] ?? end) - (ticks[0] ?? start);
  const decimals = Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
  return { least: start, most: end, ticks, decimals };
}

/** Returns the places of the texts below the axis that fit, counted from the newest one. */
export function ticksThatFit(places: readonly number[], width: number): number[] {
  const kept: number[] = [];
  const first = places.at(-1);
  if (first === undefined) return kept;
  const spaces = places.slice(1).map((place, index) => place - (places[index] ?? place));
  const space = Math.min(...spaces);
  const every = spaces.length === 0 || space <= 0 ? 1 : Math.ceil(width / space);
  for (let index = places.length - 1; index >= 0; index -= every) kept.unshift(index);
  return kept;
}

/** Finds the closest place to a number. */
export function closest(places: readonly (number | undefined)[], to: number): number | undefined {
  let best: number | undefined;
  let least = Infinity;
  for (const [index, place] of places.entries()) {
    if (place === undefined) continue;
    const distance = Math.abs(place - to);
    if (distance < least) [best, least] = [index, distance];
  }
  return best;
}

/** Returns where a key moves inside a chart. It skips the gaps. */
export function moveInChart(
  key: string,
  from: ChartCell,
  has: (cell: ChartCell) => boolean,
  size: { readonly columns: number; readonly series: number },
): ChartCell | undefined {
  const walk = (start: ChartCell, columns: number, series: number): ChartCell | undefined => {
    let cell = start;
    while (cell.column >= 0 && cell.column < size.columns && cell.series >= 0 && cell.series < size.series) {
      if (has(cell)) return cell;
      cell = { column: cell.column + columns, series: cell.series + series };
    }
    return undefined;
  };
  const { column, series } = from;
  switch (key) {
    case "ArrowLeft":
      return walk({ column: column - 1, series }, -1, 0) ?? from;
    case "ArrowRight":
      return walk({ column: column + 1, series }, 1, 0) ?? from;
    case "Home":
      return walk({ column: 0, series }, 1, 0) ?? from;
    case "End":
      return walk({ column: size.columns - 1, series }, -1, 0) ?? from;
    case "ArrowUp":
      return walk({ column, series: series - 1 }, 0, -1) ?? from;
    case "ArrowDown":
      return walk({ column, series: series + 1 }, 0, 1) ?? from;
    default:
      return undefined;
  }
}

/** The widest bar, in pixels. */
const WIDEST_BAR = 24;
const BETWEEN_BARS = 2;
/** Radius of the corners at the end of a bar. */
const CORNER = 2;

/** Returns the width of the bars at these places. */
export function barWidthOf(places: readonly number[]): number {
  const spaces = places.slice(1).map((place, index) => place - (places[index] ?? place));
  return Math.max(1, Math.min(WIDEST_BAR, ...spaces.map((space) => space - BETWEEN_BARS)));
}

/** Draws a bar from the line of zero to a value. Only the corners at the value are round. */
export function barPath(center: number, width: number, zero: number, end: number): string {
  const height = Math.abs(zero - end);
  const corner = Math.min(CORNER, width / 2, height);
  const [left, right] = [center - width / 2, center + width / 2];
  // Toward the line of zero, which is below a positive bar.
  const back = end <= zero ? corner : -corner;
  const at = (x: number, y: number): string => `${String(x)} ${String(y)}`;
  return [
    `M${at(left, zero)}`,
    `L${at(left, end + back)}`,
    `Q${at(left, end)} ${at(left + corner, end)}`,
    `L${at(right - corner, end)}`,
    `Q${at(right, end)} ${at(right, end + back)}`,
    `L${at(right, zero)}Z`,
  ].join("");
}

/** Tells whether texts of one height at these places stay apart. */
export function areApart(places: readonly number[], height: number): boolean {
  const sorted = [...places].sort((a, b) => a - b);
  return sorted.every((place, index) => index === 0 || place - (sorted[index - 1] ?? place) >= height);
}

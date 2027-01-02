import type {
  Figure,
  FigureKey,
  Heading,
  KeyedNumber,
  Period,
  PeriodsName,
  StandardStatement,
} from "$lib/backend";
import { type ChartColumn, daysTo } from "$lib/chart/chart";
import { indexOf, isZero } from "$lib/format/decimal";
import { type Format, sizeOf } from "$lib/format/format";
import { type Column, figuresOf, type Row } from "$lib/table/table";
import type { Texts } from "$lib/texts/en";

const DAY = 24 * 60 * 60 * 1000;
const MONTHS = 12;
const QUARTER_MONTHS = 3;
const YEAR_QUARTERS = 4;
/**
 * Fiscal periods end in different months, so a period belongs to the closest calendar period. That is the one
 * that has the day this many days before its end: about half of a quarter, and a little less than half of a year.
 */
const DAYS_BEFORE_END = { quarter: 45, year: 165 } as const;
/** Decimals of an index. The table shows fewer. */
const INDEX_DECIMALS = 8;
/** Unit of a number whose first period is 100. The core does not know it. */
const INDEX = "index";

/** A number of a company in the comparison, with all that finds its source. */
export type Compared = KeyedNumber & {
  readonly company: string;
  readonly period: Period;
  /** The number that counts as 100, if this one is an index. */
  readonly base?: FigureKey;
};

/** The statement of a company, or the ratios. */
export interface Content {
  readonly company: string;
  readonly name: string;
  readonly statement: StandardStatement;
  /** Day of the price of each column, if the numbers have a price. */
  readonly days?: readonly (string | null)[] | undefined;
}

/** Why a company has an empty line. */
export interface Remark {
  readonly name: string;
  readonly reason: "no_such_item" | "no_number" | "no_period" | "no_index";
}

/** The table of a comparison and its chart. */
export interface Comparable {
  readonly columns: readonly Column[];
  /** The same columns on the axis of the chart. */
  readonly timeline: readonly ChartColumn[];
  readonly rows: readonly Row<Compared>[];
  /** Power of ten that money and shares are divided by. */
  readonly scale: number;
  readonly remarks: readonly Remark[];
  /** The column whose numbers count as 100, or none if the numbers are not an index. */
  readonly base?: Column | undefined;
}

/** What to show of the numbers. */
export interface Wanted {
  readonly measure: string;
  readonly periods: PeriodsName;
  /** How many years to show, counted back from the newest period, or none for all. */
  readonly years: number | undefined;
  /** The first period that all companies have counts as 100. */
  readonly isIndexed: boolean;
}

/** Returns the calendar period that is the closest one to a period: a year, or the number of a quarter since the year 0. */
export function placeOf({ period }: Pick<Heading, "period">, periods: PeriodsName): number {
  const before = periods === "years" ? DAYS_BEFORE_END.year : DAYS_BEFORE_END.quarter;
  const day = new Date(Date.parse(period.end) - before * DAY);
  const year = day.getUTCFullYear();
  if (periods === "years") return year;
  return year * YEAR_QUARTERS + Math.floor(day.getUTCMonth() / QUARTER_MONTHS);
}

/** Returns the last day of a calendar period as an ISO date. */
function endOf(place: number, periods: PeriodsName): string {
  const [year, month] =
    periods === "years"
      ? [place, MONTHS]
      : [Math.floor(place / YEAR_QUARTERS), ((place % YEAR_QUARTERS) + 1) * QUARTER_MONTHS];
  return new Date(Date.UTC(year, month, 0)).toISOString().slice(0, 10);
}

/** A period of a company, with its number if there is one. */
interface Found {
  readonly figure: Compared;
  /** The day below the number: the end of the period, or the day of the price. */
  readonly day: string | undefined;
}

type Line = ReadonlyMap<number, Found>;

/** Finds the numbers of a measure by their calendar period. The newest one stays if a company has two. */
function lineOf({ company, statement, days }: Content, { measure, periods }: Wanted): Line {
  const cells = statement.rows.find((row) => row.measure === measure)?.cells ?? [];
  return new Map(
    statement.columns.flatMap((heading, index): [number, Found][] => {
      const cell = cells[index];
      if (!cell) return [];
      const { year, span, period } = heading;
      const figure = { ...cell, key: { year, span, measure }, company, period };
      const day = days ? (days[index] ?? undefined) : period.end;
      return [[placeOf(heading, periods), { figure, day }]];
    }),
  );
}

const hasValue = (found: Found | undefined): boolean => found !== undefined && "value" in found.figure;

/**
 * Turns a number into an index. Without a number above zero at the start, an index has no meaning. A number in
 * another currency than the start has no index, because the app does not convert money.
 */
function indexed(figure: Compared, base: Compared): Compared {
  if (!("value" in figure) || !("value" in base)) return figure;
  const { company, period, key } = figure;
  if (figure.unit !== base.unit) {
    return { state: "missing", reason: "currency_changed", company, period, key, base: base.key };
  }
  if (!canStart(base)) {
    return { state: "meaningless", reason: "negative_base", company, period, key, base: base.key };
  }
  const value = indexOf(figure.value, base.value, INDEX_DECIMALS);
  const restated = [figure, base].some((one) => "restated" in one && one.restated);
  return { state: "calculated", value, unit: INDEX, restated, company, period, key, base: base.key };
}

/** Returns whether a number can count as 100. */
const canStart = (figure: Compared | Figure): boolean =>
  "value" in figure && !figure.value.startsWith("-") && !isZero(figure.value);

/**
 * Makes the index of a number, with both numbers as its inputs.
 *
 * @param base - The number that counts as 100.
 * @param shown - The index as the table shows it.
 */
export function indexFigure(figure: Figure, base: Figure, { period }: Compared): Figure {
  const common = { period, formula: "quotient", measure: null, inputs: [figure, base] } as const;
  if ("value" in figure && "value" in base && figure.unit !== base.unit) {
    return { ...common, state: "no_result", cause: { state: "missing", reason: "currency_changed" } };
  }
  if (!("value" in figure) || !canStart(base) || !("value" in base)) {
    return { ...common, state: "no_result", cause: { state: "meaningless", reason: "negative_base" } };
  }
  const value = indexOf(figure.value, base.value, INDEX_DECIMALS);
  return { ...common, state: "calculated", value, unit: INDEX, notes: [], versions: [] };
}

/** Says why a line has no number at all. */
function reasonOf(shown: readonly (Found | undefined)[]): Remark["reason"] | undefined {
  const found = shown.flatMap((one) => (one ? [one.figure] : []));
  if (found.length === 0) return "no_period";
  if (found.some((figure) => "value" in figure)) return undefined;
  if (found.some(({ base }) => base !== undefined)) return "no_index";
  return found.every(({ state }) => state === "not_applicable") ? "no_such_item" : "no_number";
}

/**
 * Puts one measure of several companies in one table, with a column for each calendar period.
 *
 * @param contents - The companies in their order.
 */
export function compare(
  contents: readonly Content[],
  wanted: Wanted,
  texts: Texts,
  format: Format,
): Comparable {
  const { periods, years, isIndexed } = wanted;
  const lines = contents.map((content) => lineOf(content, wanted));
  const places = lines.flatMap((line) => [...line.keys()]);
  if (places.length === 0) {
    const remarks = contents.map(({ name }): Remark => ({ name, reason: "no_period" }));
    return { columns: [], timeline: [], rows: [], scale: 0, remarks };
  }
  const newest = Math.max(...places);
  const count = years === undefined ? Infinity : years * (periods === "years" ? 1 : YEAR_QUARTERS);
  let first = Math.max(Math.min(...places), newest - count + 1);
  const range = (from: number): number[] =>
    Array.from({ length: newest - from + 1 }, (_, index) => from + index);

  // A company without any number does not take the index away from the other ones.
  const known = lines.filter((line) => range(first).some((place) => hasValue(line.get(place))));
  const start =
    isIndexed && known.length > 0
      ? range(first).find((place) => known.every((line) => hasValue(line.get(place))))
      : undefined;
  first = start ?? first;

  const { compare: names } = texts;
  const nameOf = (place: number): string =>
    periods === "years" ? String(place) : format.monthOfYear(endOf(place, periods));
  const over = periods === "years" ? names.year : names.around;
  const shown = range(first);
  const columns = shown.map((place) => ({ key: String(place), over, name: nameOf(place) }));

  const cells = lines.map((line) => {
    const base = start === undefined ? undefined : line.get(start)?.figure;
    return shown.map((place) => {
      const found = line.get(place);
      return found && base ? { ...found, figure: indexed(found.figure, base) } : found;
    });
  });
  const rows = contents.map(({ company, name }, index) => ({
    key: company,
    label: name,
    depth: 0,
    figures: (cells[index] ?? []).map((one) => one?.figure),
    days: (cells[index] ?? []).map((one) => one?.day),
  }));
  return {
    columns,
    rows,
    scale: sizeOf(rows.flatMap((row) => figuresOf(row))),
    timeline: shown.map((place) => ({
      key: String(place),
      at: daysTo(endOf(place, periods)),
      // One name for each year is enough below the axis.
      tick: periods === "years" || place % YEAR_QUARTERS === 0 ? nameOf(place) : undefined,
      name: names.period(over, nameOf(place)),
    })),
    remarks: contents.flatMap(({ name }, index) => {
      const reason = reasonOf(cells[index] ?? []);
      return reason ? [{ name, reason }] : [];
    }),
    base: start === undefined ? undefined : columns[0],
  };
}

/** The companies that follow one accounting standard. */
export interface StandardGroup {
  readonly standard: string;
  readonly names: readonly string[];
}

/**
 * Groups companies by their accounting standard, because numbers of different standards are not directly
 * comparable.
 *
 * @param companies - Each company with its standard, or without one while the app does not know it yet.
 * @returns The groups in the order of the companies, or nothing to say when all follow one standard.
 */
export function standardGroups(
  companies: readonly { readonly name: string; readonly standard: string | undefined }[],
): readonly StandardGroup[] {
  const groups = new Map<string, string[]>();
  for (const { name, standard } of companies) {
    if (standard !== undefined) groups.set(standard, [...(groups.get(standard) ?? []), name]);
  }
  return groups.size > 1 ? [...groups].map(([standard, names]) => ({ standard, names })) : [];
}

/**
 * Finds the accounting standard that all companies follow. A file names it, because it leaves the page.
 *
 * @param companies - Each company with its standard, or without one while the app does not know it yet.
 * @returns The standard, or nothing when the companies follow several ones or the app does not know one of them.
 */
export function sharedStandard(
  companies: readonly { readonly standard: string | undefined }[],
): string | undefined {
  const standards = new Set(companies.map(({ standard }) => standard));
  const [only] = standards;
  return standards.size === 1 ? only : undefined;
}

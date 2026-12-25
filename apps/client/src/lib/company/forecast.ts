import type { Cell } from "$lib/table/table";
import type { ChartColumn, ChartPoint, ChartSeries } from "$lib/chart/chart";
import { type KeyedNumber, METHODS, type PastForecast, type Quarter, type ReadyOutlook } from "$lib/backend";

/** The measure that the app forecasts. */
export const FORECAST_MEASURE = "revenue";

const QUARTERS = 4;

/** Names a quarter in the keys of a page. */
export const keyOf = ({ year, quarter }: Quarter): string => `${String(year)}-${String(quarter)}`;

/** Returns a number as a page shows it. The source panel asks the core for the rest. */
export function numberOf(
  quarter: Quarter,
  value: string,
  unit: string,
  state: "reported" | "forecast",
): KeyedNumber {
  const key = {
    year: quarter.year,
    span: { kind: "quarter", quarter: quarter.quarter },
    measure: FORECAST_MEASURE,
  } as const;
  return state === "forecast" ? { state, value, unit, key } : { state, value, unit, restated: false, key };
}

/** The known quarters and the next ones as a chart. */
export interface OutlookChart {
  readonly quarters: readonly Quarter[];
  readonly columns: readonly ChartColumn[];
  readonly series: ChartSeries;
}

/** Puts the known quarters and the forecast in one line. */
export function chartOf(
  { quarters, ahead, unit }: ReadyOutlook,
  name: string,
  nameOf: (quarter: Quarter) => string,
): OutlookChart {
  const known = quarters.map(([quarter, value]) => ({
    quarter,
    point: { figure: numberOf(quarter, value, unit, "reported") } satisfies ChartPoint,
  }));
  const next = ahead.map(({ quarter, value, range }) => ({
    quarter,
    point: {
      figure: numberOf(quarter, value, unit, "forecast"),
      range: range ?? undefined,
    } satisfies ChartPoint,
  }));
  const all = [...known, ...next];
  return {
    quarters: all.map(({ quarter }) => quarter),
    columns: all.map(({ quarter }) => ({
      key: keyOf(quarter),
      at: quarter.year * QUARTERS + quarter.quarter,
      // A year stands below its first quarter.
      tick: quarter.quarter === 1 ? String(quarter.year) : undefined,
      name: nameOf(quarter),
    })),
    series: {
      key: FORECAST_MEASURE,
      name,
      slot: 0,
      points: all.map(({ point }) => point),
      expectedFrom: known.length,
    },
  };
}

/** Which method the forecast uses, and why. */
export type Choice = "best" | "last_year" | "untested";

/** What the tests in the past say. */
export interface Verdict {
  readonly choice: Choice;
  /** The choice of a method made the forecasts worse than "same as last year". */
  readonly isWorse: boolean;
}

/** Judges the forecast by its tests. `lastYear` is the average error of "same as last year". */
export function verdictOf({ method, error, tests, ahead }: ReadyOutlook, lastYear: string | null): Verdict {
  // The core chooses only when every distance has a past error.
  const isTested = ahead.every((_, index) => tests.some(({ step }) => step === index + 1));
  const isWorse = error !== null && lastYear !== null && Number(error) > Number(lastYear);
  if (!isTested) return { choice: "untested", isWorse: false };
  return { choice: method === "last_year" ? "last_year" : "best", isWorse };
}

/** The average errors of some past forecasts. */
export interface Averages {
  readonly process: number;
  /** In the order of `METHODS`. */
  readonly methods: readonly number[];
}

/** Calculates the average errors of the forecasts that a table shows. */
export function averagesOf(tests: readonly PastForecast[]): Averages | undefined {
  if (tests.length === 0) return undefined;
  const average = (read: (test: PastForecast) => string | undefined): number =>
    tests.reduce((sum, test) => sum + Number(read(test) ?? NaN), 0) / tests.length;
  return {
    process: average(({ error }) => error),
    methods: METHODS.map((_, index) => average(({ errors }) => errors[index])),
  };
}

/** Returns the past forecasts of a distance, or of all, with the newest quarter first. */
export function pastOf(tests: readonly PastForecast[], step: number | undefined): PastForecast[] {
  const place = ({ quarter }: PastForecast): number => quarter.year * QUARTERS + quarter.quarter;
  return tests
    .filter((test) => step === undefined || test.step === step)
    .sort((a, b) => place(b) - place(a) || a.step - b.step);
}

/** A number in the table of the past forecasts. */
export interface PastNumber {
  readonly cell: Cell;
  readonly test: PastForecast;
  /** The forecast, or the number that a filing reported first. */
  readonly kind: "forecast" | "actual";
}

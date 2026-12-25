import { describe, expect, it } from "vitest";
import type { PastForecast, ReadyOutlook } from "$lib/backend";
import { averagesOf, chartOf, pastOf, verdictOf } from "./forecast";

const past = (year: number, quarter: number, step: number, errors: PastForecast["errors"]): PastForecast => ({
  day: "2025-10-20",
  quarter: { year, quarter },
  step,
  method: "theta",
  forecast: "110",
  actual: "100",
  published: "2026-01-20",
  error: "0.1",
  errors,
  range: null,
  known_errors: 0,
});

const TESTS = [
  past(2025, 4, 1, ["0.2", "0.3", "0.1", "0.4"]),
  past(2026, 1, 1, ["0.4", "0.1", "0.3", "0.2"]),
  past(2026, 1, 2, ["0.4", "0.1", "0.3", "0.2"]),
];

const OUTLOOK: ReadyOutlook = {
  state: "ready",
  day: "2026-04-20",
  unit: "USD",
  method: "theta",
  parameters: [],
  quarters: [
    [{ year: 2025, quarter: 4 }, "100"],
    [{ year: 2026, quarter: 1 }, "120"],
  ],
  ahead: [
    { quarter: { year: 2026, quarter: 2 }, value: "130", range: { low: "110", high: "150" }, errors: 14 },
    { quarter: { year: 2026, quarter: 3 }, value: "140", range: null, errors: 3 },
  ],
  scores: [],
  error: "0.1",
  tests: TESTS,
};

describe("chartOf", () => {
  it("puts the forecast after the known quarters, at real distances", () => {
    const { columns, quarters, series } = chartOf(OUTLOOK, "Revenue", ({ year }) => String(year));
    expect(columns.map(({ key }) => key)).toEqual(["2025-4", "2026-1", "2026-2", "2026-3"]);
    expect(columns.map(({ tick }) => tick)).toEqual([undefined, "2026", undefined, undefined]);
    expect(columns.map(({ at }) => at - (columns[0]?.at ?? 0))).toEqual([0, 1, 2, 3]);
    expect(quarters).toHaveLength(4);
    expect(series.expectedFrom).toBe(2);
    expect(series.points.map((point) => point?.figure.state)).toEqual([
      "reported",
      "reported",
      "forecast",
      "forecast",
    ]);
    expect(series.points.map((point) => point?.range)).toEqual([
      undefined,
      undefined,
      { low: "110", high: "150" },
      undefined,
    ]);
  });
});

describe("verdictOf", () => {
  it("says when the choice of a method helped", () => {
    expect(verdictOf(OUTLOOK, "0.2")).toEqual({ choice: "best", isWorse: false });
    expect(verdictOf(OUTLOOK, "0.05")).toEqual({ choice: "best", isWorse: true });
  });

  it("says when no method won", () => {
    expect(verdictOf({ ...OUTLOOK, method: "last_year" }, "0.1").choice).toBe("last_year");
  });

  it("does not claim a comparison without a past test for each distance", () => {
    const outlook = { ...OUTLOOK, method: "last_year", tests: TESTS.slice(0, 2) } as const;
    expect(verdictOf(outlook, "0.05")).toEqual({ choice: "untested", isWorse: false });
    expect(verdictOf({ ...outlook, tests: [], error: null }, null).choice).toBe("untested");
  });
});

describe("past forecasts", () => {
  it("shows the newest quarter first", () => {
    const places = (step?: number): string[] =>
      pastOf(TESTS, step).map(
        (test) => `${String(test.quarter.year)}-${String(test.quarter.quarter)}/${String(test.step)}`,
      );
    expect(places()).toEqual(["2026-1/1", "2026-1/2", "2025-4/1"]);
    expect(places(1)).toEqual(["2026-1/1", "2025-4/1"]);
  });

  it("calculates the average of the rows that show", () => {
    const averages = averagesOf(pastOf(TESTS, 1));
    expect(averages?.process).toBeCloseTo(0.1);
    expect(averages?.methods.map((one) => one.toFixed(2))).toEqual(["0.30", "0.20", "0.20", "0.30"]);
    expect(averagesOf([])).toBeUndefined();
  });
});

import { describe, expect, it } from "vitest";
import type { Figure, Period } from "$lib/backend";
import { exampleOf } from "./example";

const YEAR: Period = { start: "2025-01-01", end: "2025-12-31" };
const NINE_MONTHS: Period = { start: "2025-01-01", end: "2025-09-30" };

const missing = (period: Period): Figure => ({ state: "missing", period, reason: "not_reported" });
const calculated = (period: Period, ...inputs: readonly Period[]): Figure => ({
  state: "calculated",
  value: "1",
  unit: "USD",
  period,
  formula: "difference",
  measure: null,
  inputs: inputs.map(missing),
  notes: [],
  versions: [],
});
const answer = (figure: Figure | null) => () => Promise.resolve(figure);

describe("the example of a calculation", () => {
  it("is the newest number with a formula over its own period", async () => {
    const rest = calculated(YEAR, YEAR, NINE_MONTHS);
    const own = calculated(NINE_MONTHS, NINE_MONTHS, NINE_MONTHS);
    expect(await exampleOf([answer(rest), answer(own), answer(rest)], false)).toBe(own);
  });

  it("can have other periods in a ratio", async () => {
    const ratio = calculated(YEAR, YEAR, NINE_MONTHS);
    expect(await exampleOf([answer(ratio)], true)).toBe(ratio);
  });

  it("does not exist for a line that the company reports", async () => {
    const own = calculated(YEAR, YEAR);
    expect(await exampleOf([answer(missing(YEAR)), answer(own)], false)).toBeUndefined();
    expect(await exampleOf([], false)).toBeUndefined();
  });
});

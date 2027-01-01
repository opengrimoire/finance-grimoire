import type { Calculated, Period, Reported, Source } from "./types";

/** A fiscal year of Apple. */
export const YEAR: Period = { start: "2025-09-28", end: "2026-09-26" };

const SOURCE: Source = {
  filing: { source: "sec", cik: 1, accession: "a", form: "10-K", filed: "2026-10-30" },
  namespace: "us-gaap",
  tag: "Revenues",
  place: { kind: "inline", accession: "a", document: "a.htm", anchor: "f-1" },
  label: "Net sales",
  scale: 6,
  negated: false,
};

/** Makes a calculated number for a test. Only its value and its unit matter. */
export function calculatedExample(value: string, unit = "USD", change: Partial<Calculated> = {}): Calculated {
  return {
    state: "calculated",
    value,
    unit,
    period: YEAR,
    formula: "sum",
    measure: null,
    inputs: [],
    notes: [],
    versions: [],
    ...change,
  };
}

/** Makes a reported number for a test. */
export function reportedExample(value: string, unit = "USD", change: Partial<Reported> = {}): Reported {
  return {
    state: "reported",
    value,
    unit,
    period: YEAR,
    decimals: -6,
    source: SOURCE,
    notes: [],
    versions: [],
    ...change,
  };
}

/** Makes a source whose page has the number at this place. */
export const sourceAt = (anchor: string): Source => ({ ...SOURCE, place: { ...SOURCE.place, anchor } });

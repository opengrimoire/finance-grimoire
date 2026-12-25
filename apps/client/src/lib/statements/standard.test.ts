import { describe, expect, it, test } from "vitest";
import ratios from "../../../../../crates/fg-core/src/ratios.rs?raw";
import rules from "../../../../../data/measures.toml?raw";
import type { Heading, StandardStatement } from "$lib/backend";
import { Format } from "$lib/format/format";
import { en } from "$lib/texts/en";
import { es } from "$lib/texts/es";
import { KNOWN_MEASURES, KNOWN_RATIOS, measureLabel, standardTable } from "./standard";

const english = new Format("en-US", en);
const spanish = new Format("es-MX", es);

const quarter = (year: number, number: number, end: string): Heading => ({
  year,
  span: { kind: "quarter", quarter: number },
  period: { start: null, end },
  published: null,
});

/** A statement in which the second quarter of 2026 is missing as a column. */
const STATEMENT: StandardStatement = {
  columns: [quarter(2025, 3, "2025-06-28"), quarter(2025, 4, "2025-09-27"), quarter(2026, 3, "2026-06-27")],
  rows: ["revenue", "net_income", "something_new"].map((measure) => ({
    measure,
    cells: ["1", "2", "3"].map((digit) => ({
      state: "reported" as const,
      value: `${digit}000000000`,
      unit: "USD",
      restated: false,
    })),
  })),
};

describe("the rules and the interface", () => {
  const ids = [...rules.matchAll(/^\[\[measure\]\]\nid = "([a-z_]+)"$/gmu)].map(([, id]) => id ?? "");

  it("know the same measures", () => {
    expect(ids.length).toBeGreaterThan(60);
    expect([...KNOWN_MEASURES].sort()).toEqual([...ids].sort());
  });

  /** Every name inside quotes that the core gives to a ratio, or to a result inside one. */
  const named = (pattern: RegExp): string[] => [...ratios.matchAll(pattern)].map(([, id]) => id ?? "");

  it("know the same ratios", () => {
    const table = named(/\b(?:ratio|valuation)\(\s*"([a-z_]+)"/gu);
    expect(table.length).toBeGreaterThan(25);
    expect([...KNOWN_RATIOS].sort()).toEqual([...table, "market_value"].sort());
  });

  it("have a label for each ratio and each result inside one in both languages", () => {
    const parts = named(/\bNamed\(\s*"([a-z_]+)"/gu);
    expect(parts.length).toBeGreaterThan(9);
    for (const texts of [en, es]) {
      expect(["market_value", ...Object.keys(texts.ratios)].sort()).toEqual([...KNOWN_RATIOS].sort());
      const all = { ...texts.ratios, ...texts.ratioParts };
      for (const part of [...parts, "part_after_tax", "days"]) expect(all).toHaveProperty(part);
      expect(new Set(Object.values(all)).size).toBe(Object.keys(all).length);
    }
  });

  it("have a label for each measure in both languages", () => {
    // The core calculates this one from prices, so it is not a line of a statement.
    const named = [...ids, "market_value"].sort();
    for (const texts of [en, es]) {
      expect(Object.keys(texts.measures).sort()).toEqual(named);
      expect(new Set(Object.values(texts.measures)).size).toBe(named.length);
    }
  });
});

test("the lines have their order, and an unknown one comes last with its own name", () => {
  const table = standardTable(STATEMENT, "income", undefined, en, english);
  expect(table.rows.map(({ label, total }) => [label, total ?? false])).toEqual([
    ["Revenue", false],
    ["Net income", true],
    ["Something new", false],
  ]);
  expect(table.scale).toBe(6);
  expect(measureLabel("something_new", es)).toBe("Something new");
});

test("the number of years counts back from the newest period, also with gaps", () => {
  const table = standardTable(STATEMENT, "income", 1, en, english);
  expect(table.columns.map(({ over, name }) => [over, name])).toEqual([
    ["27 Sep 2025", "Q4 2025"],
    ["27 Jun 2026", "Q3 2026"],
  ]);
  const last = table.rows[0]?.figures[1];
  expect(last).toMatchObject({
    value: "3000000000",
    key: { year: 2026, span: { kind: "quarter", quarter: 3 }, measure: "revenue" },
  });
});

test("the headings say what a period is", () => {
  const twelve: StandardStatement = {
    columns: [{ ...quarter(2026, 3, "2026-06-27"), span: { kind: "last_twelve_months", quarter: 3 } }],
    rows: [],
  };
  const heading = (statement: "income" | "balance"): unknown =>
    standardTable(twelve, statement, undefined, es, spanish).columns[0];
  expect(heading("income")).toMatchObject({ over: "12 meses", name: "27 jun 2026" });
  expect(heading("balance")).toMatchObject({ over: "27 jun 2026", name: "3T 2026" });
  expect(standardTable({ columns: [], rows: [] }, "income", 3, en, english).columns).toEqual([]);
});

describe("the ratios", () => {
  const figures = [
    { state: "calculated", value: "1.07", unit: "ratio", restated: false },
    { state: "missing", reason: "not_reported" },
  ] as const;
  const content: StandardStatement = {
    columns: [quarter(2026, 2, "2026-03-28"), quarter(2026, 3, "2026-06-27")],
    rows: [{ measure: "current_ratio", cells: figures }],
  };

  it("have a question above each group", () => {
    const { rows } = standardTable(content, "ratios", undefined, en, english);
    expect(rows.slice(0, 2)).toMatchObject([
      { label: "Can it pay its bills?", note: "Liquidity", figures: [] },
      { label: "Current ratio", figures },
    ]);
  });

  it("with a price have its day, and a last column for the price of now", () => {
    const heading = {
      ...quarter(2026, 3, "2026-06-27"),
      span: { kind: "last_twelve_months", quarter: 3 },
    } as const;
    const prices = {
      days: ["2026-05-01", null],
      now: { heading, day: "2026-12-23", typed: true, cells: [{ ...figures[0], value: "2" }] },
    };
    const priced = { ...content, rows: [{ measure: "price_to_sales", cells: figures }] };
    const table = standardTable(priced, "valuation", undefined, en, english, prices);
    expect(table.columns.map(({ over, name }) => [over, name])).toEqual([
      ["1 May 2026", "Q2 2026"],
      ["No price", "Q3 2026"],
      ["23 Dec 2026", "Typed price"],
    ]);
    expect(table.rows.find(({ key }) => key === "price_to_sales")?.figures[2]).toMatchObject({
      value: "2",
      key: { year: 2026, span: heading.span, measure: "price_to_sales" },
    });
  });
});

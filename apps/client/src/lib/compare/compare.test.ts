import { describe, expect, it } from "vitest";
import { calculatedExample, reportedExample } from "$lib/backend/examples";
import type { Heading, KeyedNumber, PeriodsName, StandardStatement } from "$lib/backend";
import { Format } from "$lib/format/format";
import { en } from "$lib/texts/en";
import {
  compare,
  type Content,
  indexFigure,
  placeOf,
  sharedStandard,
  standardGroups,
  type Wanted,
} from "./compare";

const format = new Format("en-US", en);

const yearTo = (end: string, year = Number(end.slice(0, 4))): Heading => ({
  year,
  span: { kind: "year" },
  period: { start: "2000-01-01", end },
  published: null,
});

/** A company with one number of revenue for each year. No value means that the filings have none. */
function company(name: string, numbers: Readonly<Record<string, string | undefined>>): Content {
  const columns = Object.keys(numbers).map((end) => yearTo(end));
  const cells = Object.values(numbers).map((value, index): KeyedNumber => ({
    ...(value === undefined
      ? { state: "missing", reason: "not_reported" }
      : { state: "reported", value, unit: "USD", restated: false }),
    key: { year: columns[index]?.year ?? 0, span: { kind: "year" }, measure: "revenue" },
  }));
  const statement: StandardStatement = { columns, rows: [{ measure: "revenue", cells }] };
  return { company: name.toLowerCase(), name, statement };
}

const wanted = (change: Partial<Wanted> = {}): Wanted => ({
  measure: "revenue",
  periods: "years",
  years: undefined,
  isIndexed: false,
  ...change,
});

const valuesOf = (table: ReturnType<typeof compare>): (string | undefined)[][] =>
  table.rows.map(({ figures }) =>
    figures.map((figure) => figure && ("value" in figure ? figure.value : figure.state)),
  );

describe("placeOf", () => {
  const place = (end: string, periods: PeriodsName): number =>
    placeOf({ period: { start: null, end } }, periods);

  it("puts a fiscal year in the calendar year that has most of it", () => {
    // Nvidia and Walmart, Nike, Microsoft, Apple, Coca-Cola, and Johnson & Johnson with 3 January.
    const ends = [
      "2026-01-25",
      "2026-01-31",
      "2026-05-31",
      "2026-06-30",
      "2026-09-26",
      "2025-12-31",
      "2026-01-03",
    ];
    expect(ends.map((end) => place(end, "years"))).toEqual([2025, 2025, 2025, 2026, 2026, 2025, 2025]);
  });

  it("puts a fiscal quarter in the closest calendar quarter", () => {
    const quarter = (year: number, number: number): number => year * 4 + number - 1;
    expect(place("2026-03-31", "quarters")).toBe(quarter(2026, 1));
    expect(place("2026-04-26", "quarters")).toBe(quarter(2026, 1));
    expect(place("2026-05-31", "quarters")).toBe(quarter(2026, 2));
    expect(place("2027-01-03", "last_twelve_months")).toBe(quarter(2026, 4));
    expect(place("2026-02-28", "quarters")).toBe(quarter(2026, 1));
  });
});

describe("compare", () => {
  const early = company("Early", { "2023-01-28": "50", "2024-01-27": "100", "2025-01-25": "120" });
  const late = company("Late", { "2023-12-31": "8", "2024-12-31": "10" });

  it("puts the closest periods in one column and keeps their real ends", () => {
    const table = compare([early, late], wanted(), en, format);
    expect(table.columns.map(({ over, name }) => `${over ?? ""} ${name}`)).toEqual([
      "Year 2022",
      "Year 2023",
      "Year 2024",
    ]);
    expect(valuesOf(table)).toEqual([
      ["50", "100", "120"],
      [undefined, "8", "10"],
    ]);
    expect(table.rows[1]?.days).toEqual([undefined, "2023-12-31", "2024-12-31"]);
    expect(table.rows[0]?.figures[0]).toMatchObject({ company: "early", key: { year: 2023 } });
    expect(table.remarks).toEqual([]);
  });

  it("names a quarter by its month", () => {
    const quarter = {
      ...early,
      statement: {
        ...early.statement,
        columns: early.statement.columns.map((one) => ({
          ...one,
          span: { kind: "quarter", quarter: 4 } as const,
        })),
      },
    };
    const table = compare([quarter], wanted({ periods: "quarters" }), en, format);
    expect(table.columns).toHaveLength(9);
    expect(table.columns.at(-1)).toMatchObject({ over: "Around", name: "Dec 2024" });
  });

  it("counts the years back from the newest period of all companies", () => {
    const old = company("Old", { "2015-12-31": "1" });
    const table = compare([early, old], wanted({ years: 2 }), en, format);
    expect(table.columns.map(({ name }) => name)).toEqual(["2023", "2024"]);
    expect(table.remarks).toEqual([{ name: "Old", reason: "no_period" }]);
  });

  it("starts an index at the first period that all companies have", () => {
    const table = compare([early, late], wanted({ isIndexed: true }), en, format);
    expect(table.base?.name).toBe("2023");
    expect(valuesOf(table)).toEqual([
      ["100", "120"],
      ["100", "125"],
    ]);
    expect(table.rows[1]?.figures[1]).toMatchObject({
      unit: "index",
      key: { year: 2024 },
      base: { year: 2023 },
    });
  });

  it("ignores a company without numbers when it chooses the start", () => {
    const none = company("None", { "2023-12-31": undefined, "2024-12-31": undefined });
    const table = compare([late, none], wanted({ isIndexed: true }), en, format);
    expect(table.base?.name).toBe("2023");
    expect(table.remarks).toEqual([{ name: "None", reason: "no_number" }]);
  });

  it("marks an index of a restated number", () => {
    const [first, ...others] = late.statement.rows[0]?.cells ?? [];
    if (first?.state !== "reported") throw new Error("The example starts with a reported number");
    const rows = [{ measure: "revenue", cells: [{ ...first, restated: true }, ...others] }];
    const restated = { ...late, statement: { ...late.statement, rows } };
    const table = compare([early, restated], wanted({ isIndexed: true }), en, format);
    expect(table.rows[0]?.figures[1]).toMatchObject({ restated: false });
    expect(table.rows[1]?.figures[1]).toMatchObject({ value: "125", restated: true });
  });

  it("gives no index to a number in another currency than the start", () => {
    const [first, ...others] = late.statement.rows[0]?.cells ?? [];
    if (first?.state !== "reported") throw new Error("The example starts with a reported number");
    const rows = [{ measure: "revenue", cells: [{ ...first, unit: "MXN" }, ...others] }];
    const changed = { ...late, statement: { ...late.statement, rows } };
    const table = compare([early, changed], wanted({ isIndexed: true }), en, format);
    expect(valuesOf(table)[1]).toEqual(["100", "missing"]);
    expect(table.rows[1]?.figures[1]).toMatchObject({ reason: "currency_changed", base: { year: 2023 } });
    expect(table.remarks).toEqual([]);
  });

  it("gives no index to a company that starts at zero or below", () => {
    for (const start of ["-5", "0.00"]) {
      const loss = company("Loss", { "2023-12-31": start, "2024-12-31": "10" });
      const table = compare([late, loss], wanted({ isIndexed: true }), en, format);
      expect(valuesOf(table)[1]).toEqual(["meaningless", "meaningless"]);
      expect(table.remarks).toEqual([{ name: "Loss", reason: "no_index" }]);
    }
  });

  it("shows the numbers when the companies have no period in common", () => {
    const old = company("Old", { "2015-12-31": "1" });
    const table = compare([late, old], wanted({ isIndexed: true }), en, format);
    expect(table.base).toBeUndefined();
    expect(table.columns).toHaveLength(10);
    expect(valuesOf(table)[0]?.at(-1)).toBe("10");
  });

  it("knows a company that does not have the item", () => {
    const key: KeyedNumber["key"] = { year: 2024, span: { kind: "year" }, measure: "revenue" };
    const cell: KeyedNumber = { state: "not_applicable", reason: "no_such_item", key };
    const other = {
      ...late,
      statement: { ...late.statement, rows: [{ measure: "revenue", cells: [cell, cell] }] },
    };
    expect(compare([other], wanted(), en, format).remarks).toEqual([
      { name: "Late", reason: "no_such_item" },
    ]);
  });

  it("shows the day of the price when there is one", () => {
    const table = compare([{ ...late, days: ["2023-12-29", null] }], wanted(), en, format);
    expect(table.rows[0]?.days).toEqual(["2023-12-29", undefined]);
  });

  it("is empty without periods", () => {
    const table = compare([company("None", {})], wanted(), en, format);
    expect(table).toMatchObject({ columns: [], rows: [], remarks: [{ reason: "no_period" }] });
  });
});

describe("indexFigure", () => {
  const table = compare([company("One", { "2024-12-31": "10" })], wanted(), en, format);
  const shown = table.rows[0]?.figures[0];
  if (!shown) throw new Error("The example has no number");

  it("keeps both numbers as the inputs of the result", () => {
    const [figure, base] = [reportedExample("125"), calculatedExample("80")];
    expect(indexFigure(figure, base, shown)).toMatchObject({
      state: "calculated",
      value: "156.25",
      unit: "index",
      formula: "quotient",
      inputs: [figure, base],
      period: shown.period,
    });
  });

  it("has no result when the two numbers have different currencies", () => {
    const [figure, base] = [reportedExample("125"), reportedExample("80", "MXN")];
    expect(indexFigure(figure, base, shown)).toMatchObject({
      state: "no_result",
      cause: { state: "missing", reason: "currency_changed" },
      inputs: [figure, base],
    });
  });

  it("has no result when the first number is not above zero", () => {
    expect(indexFigure(reportedExample("125"), reportedExample("-80"), shown)).toMatchObject({
      state: "no_result",
      cause: { reason: "negative_base" },
    });
  });
});

describe("standardGroups", () => {
  it("has nothing to say when all companies follow one standard, or when it is not known yet", () => {
    expect(standardGroups([])).toEqual([]);
    expect(
      standardGroups([
        { name: "A", standard: "ifrs" },
        { name: "B", standard: "ifrs" },
        { name: "C", standard: undefined },
      ]),
    ).toEqual([]);
  });

  it("names the companies of each standard in their order", () => {
    expect(
      standardGroups([
        { name: "A", standard: "us-gaap" },
        { name: "B", standard: "ifrs" },
        { name: "C", standard: "us-gaap" },
      ]),
    ).toEqual([
      { standard: "us-gaap", names: ["A", "C"] },
      { standard: "ifrs", names: ["B"] },
    ]);
  });
});

describe("sharedStandard", () => {
  const follow = (...standards: (string | undefined)[]) => standards.map((standard) => ({ standard }));

  it("names the standard that all companies follow", () => {
    expect(sharedStandard(follow("ifrs", "ifrs"))).toBe("ifrs");
  });

  it("names nothing for several standards, an unknown one or no company", () => {
    expect(sharedStandard(follow("ifrs", "us-gaap"))).toBeUndefined();
    expect(sharedStandard(follow("ifrs", undefined))).toBeUndefined();
    expect(sharedStandard(follow(undefined))).toBeUndefined();
    expect(sharedStandard([])).toBeUndefined();
  });
});

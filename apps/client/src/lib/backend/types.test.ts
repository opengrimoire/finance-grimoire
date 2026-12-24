import { describe, expect, it } from "vitest";
import { pageAddress } from "./backend";
import { fixtureBackend } from "./fixtures";
import { ANSWERS, type CompanyStatus, type Figure, STATEMENTS } from "./types";

const place = {
  kind: "inline",
  accession: "0000320193-26-000026",
  document: "a.htm",
  anchor: "f-1",
} as const;

describe("answers of the core", () => {
  it("have the shape that the interface expects", async () => {
    const filings = await fixtureBackend.filings("aapl");
    expect(filings.map((filing) => filing.period)).toEqual(["2026-09-26", "2019-09-28", "2017-09-30"]);
    const figures: Figure[] = [];
    for (const name of STATEMENTS) {
      const statements = await fixtureBackend.reportedStatements("aapl", name);
      expect(statements).toHaveLength(filings.length);
      for (const { periods, rows } of statements) {
        for (const row of rows) expect([0, periods.length]).toContain(row.figures.length);
        figures.push(...rows.flatMap((row) => row.figures));
      }
    }
    expect(new Set(figures.map((figure) => figure.state))).toContain("reported");
  });

  it("have a company in every step of a download", async () => {
    const companies = await new Promise<readonly CompanyStatus[]>((resolve) => {
      void fixtureBackend.followCompanies(resolve);
    });
    expect(companies.filter(({ ready }) => ready).map(({ id }) => id)).toEqual(["aapl"]);
    expect(new Set(companies.map(({ step }) => step.name))).toEqual(
      new Set(["idle", "waiting", "downloading", "failed"]),
    );
  });

  it("are refused when a field is unknown, missing or of another type", () => {
    const filing = {
      cik: 1,
      accession: "a",
      form: "10-K",
      filed: "2026-01-01",
      period: "2025-12-31",
      documents: [],
    };
    expect(ANSWERS.filings([filing], "filings")).toEqual([filing]);
    expect(() => ANSWERS.filings([{ ...filing, extra: 1 }], "filings")).toThrow("filings[0].extra");
    expect(() => ANSWERS.filings([{ ...filing, cik: undefined }], "filings")).toThrow("filings[0].cik");
    expect(() => ANSWERS.filings([{ ...filing, filed: "today" }], "filings")).toThrow("a date");
    expect(() => ANSWERS.companies([{ id: "../aapl" }], "companies")).toThrow("an identifier");
  });

  /** The core writes exactly this shape. Its own test has the same example. */
  it("can have a calculated number with inputs, and every state", () => {
    const period = { end: "2026-09-26", start: null };
    const calculated = {
      state: "calculated",
      value: "-12.5",
      unit: "USD",
      period,
      formula: "sum",
      measure: "other_assets",
      inputs: [
        {
          state: "given",
          value: "4",
          unit: "ratio",
          period,
          origin: "split",
          address: "https://www.sec.gov/",
        },
        { state: "missing", period, reason: "not_reported" },
        { state: "missing", period, reason: "basis_changed" },
        { state: "missing", period, reason: "not_derivable" },
        { state: "meaningless", period, reason: "negative_base" },
        { state: "not_applicable", period, reason: "no_such_item" },
      ],
    };
    const statement = (figure: unknown): unknown => [
      {
        filing: { cik: 1, accession: "a", form: "10-K", filed: "2026-01-01" },
        title: "Income",
        periods: [period],
        rows: [{ label: "Sales", depth: 0, total: false, figures: [figure] }],
      },
    ];
    expect(ANSWERS.reported_statements(statement(calculated), "answer")).toEqual(statement(calculated));
    const wrong = { ...calculated, inputs: [{ ...calculated, value: "1e5" }] };
    expect(() => ANSWERS.reported_statements(statement(wrong), "answer")).toThrow("inputs[0].value");
  });
});

describe("the address of a page", () => {
  it("ends at the number when its place is known", () => {
    expect(pageAddress("filing://localhost/", "aapl", place)).toBe(
      "filing://localhost/aapl/0000320193-26-000026/a.htm#f-1",
    );
    expect(pageAddress("/", "aapl", { ...place, anchor: null })).toBe("/aapl/0000320193-26-000026/a.htm");
  });

  it("cannot leave its folder", () => {
    expect(pageAddress("/", "..", { ...place, document: "../b.htm" })).toBe(
      "/../0000320193-26-000026/..%2Fb.htm#f-1",
    );
  });
});

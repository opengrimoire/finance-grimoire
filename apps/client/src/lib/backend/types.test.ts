import { readFileSync } from "node:fs";
import { zstdDecompressSync } from "node:zlib";
import { describe, expect, it } from "vitest";
import { pageAddress } from "./backend";
import { fixtureBackend } from "./fixtures";
import { ANSWERS, type CompanyStatus, type Figure, PERIODS, STATEMENTS } from "./types";

const place = {
  kind: "inline",
  accession: "0000320193-26-000026",
  document: "a.htm",
  anchor: "f-1",
} as const;

/** The ratios with a price: a table for each kind of periods, and the numbers of now with their inputs. */
interface RecordedValuation {
  readonly tables: Record<string, unknown>;
  readonly now: Record<string, unknown>;
}

/** Reads the recorded numbers of a company as the server of the fixtures does. */
function recorded(company: string): {
  summary: unknown;
  statements: Record<string, unknown>;
  figures: Record<string, Record<string, unknown>>;
  reported: Record<string, Record<string, unknown>>;
  worth: unknown;
  valuation: RecordedValuation;
  typed: { worth: unknown; valuation: RecordedValuation };
} {
  const file = readFileSync(`fixtures/answers/${company}/numbers.json.zst`);
  return JSON.parse(zstdDecompressSync(file).toString("utf8")) as ReturnType<typeof recorded>;
}

describe("answers of the core", () => {
  it("have the filings of a company, with the newest first", async () => {
    const filings = await fixtureBackend.filings("aapl");
    expect(filings.map((filing) => filing.period)).toEqual(["2026-09-26", "2019-09-28", "2017-09-30"]);
  });

  it("have every statement of every filing in the words of the company", () => {
    for (const [company, filings] of [
      ["aapl", 3],
      ["ba", 9],
      ["nflx", 12],
    ] as const) {
      const reported = Object.entries(recorded(company).reported);
      expect(reported).toHaveLength(filings);
      const states = new Set<string>();
      for (const [accession, statements] of reported) {
        expect(Object.keys(statements).sort()).toEqual([...STATEMENTS].sort());
        for (const [name, content] of Object.entries(statements)) {
          const statement = ANSWERS.reported_statement(content, `${accession} ${name}`);
          if (!statement) throw new Error(`${accession} has no ${name}`);
          const { periods, rows } = statement;
          for (const row of rows) expect([0, periods.length]).toContain(row.figures.length);
          for (const { state } of rows.flatMap((row) => row.figures)) states.add(state);
        }
      }
      expect(states).toContain("reported");
    }
  });

  it("have a company in every step of a download", async () => {
    const companies = await new Promise<readonly CompanyStatus[]>((resolve) => {
      void fixtureBackend.followCompanies(resolve);
    });
    expect(companies.filter(({ ready }) => ready).map(({ id }) => id)).toEqual(["aapl", "ba", "nflx"]);
    expect(new Set(companies.map(({ step }) => step.name))).toEqual(
      new Set(["idle", "waiting", "downloading", "failed"]),
    );
  });

  it("have readable numbers for every recorded company", () => {
    const states = new Set<string>();
    const notes = new Set<string>();
    let restated = 0;
    const visit = (figure: Figure): void => {
      states.add(figure.state);
      if (figure.state === "no_result") figure.inputs.forEach(visit);
      if (figure.state !== "reported" && figure.state !== "calculated") return;
      for (const { name } of figure.notes) notes.add(name);
      restated += figure.versions.length;
      if (figure.state === "calculated") figure.inputs.forEach(visit);
    };
    for (const company of ["aapl", "ba", "nflx"]) {
      const { summary, statements, figures, worth, valuation, typed } = recorded(company);
      const before = ANSWERS.worth(worth, "worth");
      const after = ANSWERS.worth(typed.worth, "typed");
      // Apple has no price in the test data.
      expect(before.prices).toHaveLength(company === "aapl" ? 0 : 1);
      expect(after.prices).toMatchObject([{ state: "price", origin: { name: "typed" } }]);
      for (const { value } of [before, after]) if (value) visit(value);
      expect(ANSWERS.summary(summary, "summary")).not.toBeNull();
      const tables = Object.entries(statements).map(([name, table]) => ANSWERS.statement(table, name));
      expect(tables).toHaveLength((STATEMENTS.length + 1) * PERIODS.length);
      for (const { columns, rows } of tables)
        for (const { cells } of rows) expect(cells).toHaveLength(columns.length);
      for (const { tables: priced, now } of [valuation, typed.valuation]) {
        expect(Object.keys(priced).sort()).toEqual([...PERIODS].sort());
        for (const [name, table] of Object.entries(priced)) {
          const { statement, days, now: last } = ANSWERS.valuation(table, name);
          expect(days).toHaveLength(statement.columns.length);
          expect(last?.cells).toHaveLength(statement.rows.length);
          expect(Object.keys(now).sort()).toEqual(statement.rows.map(({ measure }) => measure).sort());
        }
        for (const [measure, figure] of Object.entries(now)) {
          const read = ANSWERS.figure_now(figure, measure);
          if (read) visit(read);
        }
      }
      for (const [period, measures] of Object.entries(figures))
        for (const [measure, figure] of Object.entries(measures)) {
          const read = ANSWERS.figure(figure, `${period} ${measure}`);
          if (read) visit(read);
        }
    }
    expect([...states].sort()).toEqual([
      "calculated",
      "given",
      "missing",
      "no_result",
      "not_applicable",
      "price",
      "reported",
    ]);
    expect(notes).toContain("without_line");
    expect(restated).toBeGreaterThan(0);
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
    const price = (origin: unknown): unknown => ({
      state: "price",
      value: "12.5",
      unit: "USD/shares",
      period,
      ticker: "ACME",
      origin,
    });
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
        { state: "given", value: "365", unit: "days", period, origin: "days", address: null },
        {
          state: "no_result",
          period,
          cause: { state: "meaningless", reason: "small_change" },
          formula: "quotient",
          measure: "operating_leverage",
          inputs: [
            {
              state: "no_result",
              period,
              cause: { state: "missing", reason: "no_price" },
              formula: null,
              measure: null,
              inputs: [],
            },
          ],
        },
        price({ name: "fails", address: "https://www.sec.gov/a.zip", reported: "2026-09-26" }),
        price({ name: "holdings", address: "https://www.sec.gov/b.zip", reported: "2026-09-26", reports: 3 }),
        price({ name: "typed" }),
      ],
      notes: [
        { name: "unproven", filings: ["b", "a"] },
        { name: "without_line", periods: [period] },
        { name: "left_out", measures: ["leases"] },
        { name: "quarters_differ" },
        { name: "of_class", class: "B", listed: "A" },
      ],
      versions: [{ state: "missing", period, reason: "incomplete" }],
    };
    const statement = (figure: unknown): unknown => ({
      filing: { cik: 1, accession: "a", form: "10-K", filed: "2026-01-01" },
      title: "Income",
      periods: [period],
      rows: [{ label: "Sales", depth: 0, total: false, figures: [figure] }],
    });
    expect(ANSWERS.reported_statement(statement(calculated), "answer")).toEqual(statement(calculated));
    const wrong = { ...calculated, inputs: [{ ...calculated, value: "1e5" }] };
    expect(() => ANSWERS.reported_statement(statement(wrong), "answer")).toThrow("inputs[0].value");
  });
});

describe("the address of a page", () => {
  const first = { part: 1, language: "en" } as const;

  it("ends at the number when its place is known", () => {
    expect(pageAddress("filing://localhost/", "aapl", place, { part: 12, language: "es" })).toBe(
      "filing://localhost/aapl/0000320193-26-000026/a.htm?part=12&language=es#f-1",
    );
    expect(pageAddress("/", "aapl", { ...place, anchor: null }, first)).toBe(
      "/aapl/0000320193-26-000026/a.htm?part=1&language=en",
    );
  });

  it("cannot leave its folder", () => {
    expect(pageAddress("/", "..", { ...place, document: "../b.htm" }, first)).toBe(
      "/../0000320193-26-000026/..%2Fb.htm?part=1&language=en#f-1",
    );
  });
});

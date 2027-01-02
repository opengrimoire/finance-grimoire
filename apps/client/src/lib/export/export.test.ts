import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { zstdCompressSync, zstdDecompressSync } from "node:zlib";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { type PeriodsName, STATEMENTS, type StandardStatement } from "$lib/backend";
import { fixtureBackend } from "$lib/backend/fixtures";
import { compare, type Content } from "$lib/compare/compare";
import { Format } from "$lib/format/format";
import { measureLabel, type TableName } from "$lib/statements/standard";
import { en } from "$lib/texts/en";
import { es } from "$lib/texts/es";
import { comparedExport } from "./compare";
import { csvOf, excelOf } from "./files";
import { forecastExport } from "./forecast";
import { reportedExport } from "./reported";
import { rangesOf } from "./sources";
import { allStatements, standardExport } from "./standard";
import type { ExportTable, Language } from "./table";
import { cellName, type Sheet, type SheetCell, type SheetRow, type Workbook } from "./workbook";

const ENGLISH: Language = { t: en, format: new Format("en-US", en) };
const SPANISH: Language = { t: es, format: new Format("es-MX", es) };
/** Reading and writing a whole company takes longer than a usual test when the computer is busy. */
const WHOLE_FILE = 30_000;
const DAY = "2026-12-24";
const NAMES = {
  aapl: "Apple Inc.",
  ba: "The Boeing Company",
  cemex: "CEMEX, S.A.B. de C.V.",
  nflx: "Netflix, Inc.",
} as const;
type Company = keyof typeof NAMES;

/** Tests of the core and of the app have the same variable. */
const isUpdating = process.env["UPDATE_FIXTURES"] !== undefined;
/** What Excel allows in the name of a sheet and in a cell. */
const LONGEST_NAME = 31;
const FORBIDDEN = /[[\]:*?/\\]|^'|'$/u;
const LONGEST_TEXT = 32_767;
/** Rows of the sheet with the sources before the first number. */
const SOURCES_TOP = 4;
/** Columns of the sheet with the sources. */
const SOURCE = {
  number: 0,
  sheet: 1,
  cell: 2,
  company: 3,
  line: 4,
  words: 5,
  value: 8,
  unit: 9,
  kind: 10,
  formula: 11,
  form: 12,
  tag: 14,
  page: 15,
  remarks: 16,
} as const;

/** Reads a recorded file as the server of the fixtures does. */
function unpacked(path: string): string {
  return zstdDecompressSync(readFileSync(path)).toString("utf8");
}

/**
 * Compares a workbook with the recorded one. `crates/fg-export/tests/recorded.rs` writes the recorded ones to
 * files and reads them back, so together both tests follow a number from the core to the file.
 */
function check(name: string, workbook: Workbook): void {
  const path = `fixtures/exports/${name}.json.zst`;
  const content = JSON.stringify(workbook);
  if (isUpdating) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, zstdCompressSync(content));
  }
  const isCurrent = existsSync(path) && unpacked(path) === content;
  expect(isCurrent, `${name} changed. Set UPDATE_FIXTURES=1 to record it again.`).toBe(true);
}

/** Returns what a person reads in a cell. */
function wordsOf(cell: SheetCell | undefined): string | undefined {
  if (cell === undefined || cell.kind === "empty") return undefined;
  if (cell.kind === "text") return cell.text;
  if (cell.kind === "number") return cell.value;
  return cell.kind === "date" ? cell.day : cell.address;
}

const readRow = ({ cells }: SheetRow): (string | undefined)[] => cells.map(wordsOf);

function sheetNamed(workbook: Workbook, name: string): Sheet {
  const found = workbook.sheets.find((sheet) => sheet.name === name);
  if (!found) throw new Error(`There is no sheet ${name}`);
  return found;
}

/** Finds the row of the sources that explains a cell. */
function sourceOf(workbook: Workbook, sheet: string, cell: string): (string | undefined)[] {
  const sources = workbook.sheets.at(-1)?.rows.slice(SOURCES_TOP).map(readRow) ?? [];
  const found = sources.filter((row) => row[SOURCE.sheet] === sheet && row[SOURCE.cell] === cell);
  expect(found, `${sheet} ${cell}`).toHaveLength(1);
  return found[0] ?? [];
}

/** Finds a number by the name of its line and the day at the end of its column. */
function find(sheet: Sheet, line: string, end: string): { cell: string; value: string | undefined } {
  const heads = sheet.rows.filter(({ kind }) => kind === "header").map(readRow);
  const column = heads[1]?.indexOf(end) ?? -1;
  const row = sheet.rows.findIndex(({ kind, cells }) => kind !== "header" && wordsOf(cells[0]) === line);
  if (row < 0 || column < 0) throw new Error(`There is no ${line} on ${end}`);
  return { cell: cellName(row, column), value: wordsOf(sheet.rows[row]?.cells[column]) };
}

const contentOf = (company: Company, table: TableName, periods: PeriodsName): Promise<StandardStatement> => {
  if (table === "valuation") throw new Error("This table has prices");
  return table === "ratios"
    ? fixtureBackend.ratios(company, periods)
    : fixtureBackend.statement(company, table, periods);
};

async function tableOf(
  company: Company,
  table: TableName,
  periods: PeriodsName,
  language: Language,
): Promise<ExportTable> {
  const content = await contentOf(company, table, periods);
  const source = { company, owner: NAMES[company], table, periods, content, years: undefined };
  return standardExport(fixtureBackend, source, language);
}

/** Every workbook has to be one that Excel opens. */
function expectAllowed(workbook: Workbook): void {
  const names = workbook.sheets.map(({ name }) => name.toLowerCase());
  expect(new Set(names).size).toBe(names.length);
  for (const { name, rows, widths } of workbook.sheets) {
    expect(name.length, name).toBeLessThanOrEqual(LONGEST_NAME);
    expect(name).not.toMatch(FORBIDDEN);
    // One check for the whole sheet, because one for each of its thousands of cells is slow.
    const tooWide = rows.filter(({ cells }) => cells.length > widths.length);
    const tooLong = rows
      .flatMap(({ cells }) => cells)
      .filter((cell) => (wordsOf(cell)?.length ?? 0) >= LONGEST_TEXT);
    expect({ tooWide, tooLong }, name).toEqual({ tooWide: [], tooLong: [] });
  }
}

beforeAll(() => {
  // The server of the fixtures answers in the browser.
  vi.stubGlobal("fetch", (address: string): Promise<Response> => {
    const [, route, company] = address.split("/");
    const name = route === "numbers" ? "numbers" : "forecast";
    return Promise.resolve(new Response(unpacked(`fixtures/answers/${company ?? ""}/${name}.json.zst`)));
  });
});
beforeEach(() => {
  localStorage.clear();
});
afterAll(() => {
  vi.unstubAllGlobals();
});

describe("a file with all statements", () => {
  it(
    "has every number of the core with all its digits",
    async () => {
      const owner = NAMES.ba;
      const tables = await allStatements(fixtureBackend, "ba", owner, ENGLISH);
      const workbook = excelOf(`${owner}, Statements`, tables, DAY, ENGLISH);
      expectAllowed(workbook);
      expect(workbook.sheets).toHaveLength(7);
      let count = 0;
      const { figures } = JSON.parse(unpacked("fixtures/answers/ba/numbers.json.zst")) as {
        figures: Record<string, Record<string, { value?: string }>>;
      };
      for (const periods of ["years", "quarters"] as const) {
        for (const name of STATEMENTS) {
          const sheet = sheetNamed(workbook, `${en.export.sheets[name]}, ${periods}`);
          const statement = await fixtureBackend.statement("ba", name, periods);
          const rows = sheet.rows.filter(({ kind }) => kind === "line" || kind === "total").map(readRow);
          const ends = readRow(
            sheet.rows.filter(({ kind }) => kind === "header")[1] ?? { kind: "header", depth: 0, cells: [] },
          );
          // A line without any number is not in the table.
          for (const { measure } of statement.rows) {
            const row = rows.find(([label]) => label === measureLabel(measure, en));
            for (const { year, span, period } of statement.columns) {
              const place = `${measure} ${period.end}`;
              const quarter = span.kind === "year" ? "year" : `${span.kind}-${String(span.quarter)}`;
              const expected = figures[`${String(year)}-${quarter}`]?.[measure];
              if (!expected) throw new Error(`The core has no ${place}`);
              const written = row?.[ends.indexOf(period.end)];
              expect(written, place).toBe(expected.value);
              if (written !== undefined) count += 1;
            }
          }
        }
      }
      expect(count).toBeGreaterThan(500);
      check("ba-statements-en", workbook);
    },
    WHOLE_FILE,
  );
});

describe("a file with a table", () => {
  it("explains a loss, a gap and a number that a later filing changed", async () => {
    const table = await tableOf("ba", "income", "quarters", ENGLISH);
    const workbook = excelOf(table.title, [table], DAY, ENGLISH);
    const sheet = sheetNamed(workbook, table.sheet);

    const loss = find(sheet, "Net income", "2020-03-31");
    expect(loss.value).toBe("-641000000");
    const source = sourceOf(workbook, table.sheet, loss.cell);
    expect(source[SOURCE.value]).toBe("-641000000");
    expect(source[SOURCE.unit]).toBe("USD");
    expect(source[SOURCE.page]).toMatch(/^https:\/\/www\.sec\.gov\/Archives\/edgar\/data\/12927\//u);

    const sources = workbook.sheets.at(-1)?.rows.slice(SOURCES_TOP).map(readRow) ?? [];
    const gaps = sources.filter((row) => row[SOURCE.kind] === en.export.sources.kinds.none);
    expect(gaps.length).toBeGreaterThan(0);
    for (const gap of gaps) {
      expect(gap[SOURCE.value]).toBeUndefined();
      expect(gap[SOURCE.remarks]).toBeDefined();
    }
    expect(sources.some((row) => row[SOURCE.remarks]?.includes(en.source.versions))).toBe(true);
  });

  it("writes each calculation with the rows of its inputs", async () => {
    const table = await tableOf("ba", "ratios", "last_twelve_months", SPANISH);
    const workbook = excelOf(table.title, [table], DAY, SPANISH);
    expectAllowed(workbook);
    const sources = workbook.sheets.at(-1)?.rows.slice(SOURCES_TOP).map(readRow) ?? [];
    sources.forEach((row, index) => {
      expect(row[SOURCE.number]).toBe(String(index + 1));
      for (const [, first, last] of (row[SOURCE.formula] ?? "").matchAll(/\[(\d+)\](?: a \[(\d+)\])?/gu))
        for (const number of [first, last ?? first]) expect(sources[Number(number) - 1]).toBeDefined();
    });
    const sheet = sheetNamed(workbook, table.sheet);
    const margin = find(sheet, es.ratios["net_margin"] ?? "", "2021-12-31");
    const formula = sourceOf(workbook, table.sheet, margin.cell)[SOURCE.formula] ?? "";
    const [income, revenue] = [...formula.matchAll(/\[(\d+)\]/gu)].map(([, number]) =>
      Number(sources[Number(number) - 1]?.[SOURCE.value]),
    );
    expect(Number(margin.value)).toBeCloseTo((income ?? 0) / (revenue ?? 1), 7);
    check("ba-ratios-es", workbook);
  });

  it("never says that a typed price comes from the regulator", async () => {
    const { typed } = JSON.parse(unpacked("fixtures/answers/ba/numbers.json.zst")) as {
      typed: { day: string; values: Record<string, string> };
    };
    await fixtureBackend.typePrices("ba", typed.day, typed.values);
    const prices = await fixtureBackend.valuation("ba", "quarters");
    const content = prices.statement;
    const shared = { company: "ba", owner: NAMES.ba, table: "valuation", periods: "quarters" } as const;
    const source = { ...shared, content, prices, years: undefined };
    const table = await standardExport(fixtureBackend, source, ENGLISH);
    const workbook = excelOf(table.title, [table], DAY, ENGLISH);
    expectAllowed(workbook);
    const words = workbook.sheets[0]?.rows.map((row) => wordsOf(row.cells[0]));
    expect(words).toContain(en.export.typed);

    const sources = workbook.sheets.at(-1)?.rows.slice(SOURCES_TOP).map(readRow) ?? [];
    const [price] = Object.values(typed.values);
    const own = sources.filter(
      (row) => row[SOURCE.kind] === en.export.sources.kinds.price && row[SOURCE.value] === price,
    );
    expect(own.length).toBeGreaterThan(0);
    for (const row of own) expect(row[SOURCE.page]).toBeUndefined();

    const file = csvOf(table, ENGLISH);
    const rows = file.sheets[0]?.rows.map(readRow) ?? [];
    expect(rows.find(([line]) => line === measureLabel("market_value", en))?.at(-1)).toBe(
      en.export.origins.typed([en.export.archives.sec.name]),
    );
    check("ba-valuation-en", workbook);
    check("ba-valuation-en-csv", file);
  });

  it("names the accounting standard of the company", async () => {
    const table = await tableOf("aapl", "ratios", "years", ENGLISH);
    expect(table.remarks).toContain(en.export.standard("US GAAP"));
  });

  it("has the words of the company, also if they look like a formula", async () => {
    const statement = await fixtureBackend.reportedStatement("aapl", "balance");
    if (!statement) throw new Error("There is no statement");
    const [first] = statement.rows;
    if (!first) throw new Error("The statement is empty");
    const changed = { ...statement, rows: [{ ...first, label: "=1+1" }, ...statement.rows.slice(1)] };
    const table = reportedExport(changed, NAMES.aapl, "Apple", ENGLISH);
    const workbook = excelOf(table.title, [table], DAY, ENGLISH);
    expectAllowed(workbook);
    const written = workbook.sheets[0]?.rows.map((row) => wordsOf(row.cells[0])) ?? [];
    for (const { label } of changed.rows) expect(written).toContain(label);
    check("aapl-reported-en", workbook);
    check("aapl-reported-en-csv", csvOf(table, ENGLISH));
  });

  it("has a comparison with an index and the numbers behind it", async () => {
    const contents = await Promise.all(
      (["ba", "nflx"] as const).map(async (company): Promise<Content> => ({
        company,
        name: NAMES[company],
        statement: await fixtureBackend.statement(company, "income", "years"),
      })),
    );
    const wanted = { measure: "revenue", periods: "years", years: undefined, isIndexed: true } as const;
    const comparable = compare(contents, wanted, en, ENGLISH.format);
    const line = en.compare.indexOf("Revenue");
    const source = { comparable, line, title: `Compare, ${line}`, remarks: [], hasPrices: false };
    const table = await comparedExport(fixtureBackend, source, ENGLISH);
    expect(table.remarks).toContain(en.export.standard("US GAAP"));
    const workbook = excelOf(table.title, [table], DAY, ENGLISH);
    expectAllowed(workbook);
    const sources = workbook.sheets.at(-1)?.rows.slice(SOURCES_TOP).map(readRow) ?? [];
    const indexes = sources.filter((row) => row[SOURCE.formula]?.endsWith("100"));
    expect(indexes.length).toBeGreaterThan(0);
    for (const row of indexes) {
      const [value, base] = [...(row[SOURCE.formula] ?? "").matchAll(/\[(\d+)\]/gu)].map(([, number]) =>
        Number(sources[Number(number) - 1]?.[SOURCE.value]),
      );
      expect(Number(row[SOURCE.value])).toBeCloseTo((100 * (value ?? 0)) / (base ?? 1), 6);
    }
    check("compare-index-en", workbook);
  });

  it("has the forecast with its range and every test in the past", async () => {
    const outlook = await fixtureBackend.forecast("nflx");
    if (outlook.state !== "ready") throw new Error("There is no forecast");
    const { next, past } = await forecastExport(fixtureBackend, "nflx", NAMES.nflx, outlook, SPANISH);
    expect(next.remarks).toContain(es.export.standard("US GAAP"));
    expect(past.remarks).toContain(es.export.standard("US GAAP"));
    expect(next.rows).toHaveLength(outlook.ahead.length);
    expect(past.rows).toHaveLength(outlook.tests.length);
    const workbook = excelOf("Netflix", [next, past], DAY, SPANISH);
    expectAllowed(workbook);
    const sheet = sheetNamed(workbook, next.sheet);
    const written = sheet.rows.slice(-outlook.ahead.length).map(readRow);
    outlook.ahead.forEach(({ value, range }, index) => {
      expect(written[index]?.slice(3)).toEqual([value, range?.low, range?.high]);
    });
    check("nflx-forecast-es", workbook);
    check("nflx-forecast-es-csv", csvOf(past, SPANISH));
  });
});

describe("a CSV file", () => {
  it("has rows of the same length, and names that differ", async () => {
    for (const language of [ENGLISH, SPANISH]) {
      for (const [table, periods] of [
        ["income", "years"],
        ["cash_flow", "last_twelve_months"],
        ["ratios", "quarters"],
      ] as const) {
        const [sheet] = csvOf(await tableOf("nflx", table, periods, language), language).sheets;
        const [names, ...rows] = sheet?.rows ?? [];
        const written = names?.cells.map(wordsOf) ?? [];
        expect(new Set(written).size).toBe(written.length);
        for (const { cells } of rows) expect(cells).toHaveLength(written.length);
      }
    }
  });
});

describe("rows with many inputs", () => {
  it("are short", () => {
    expect(rangesOf([4, 5, 6, 9, 11, 12], "to")).toBe("[4] to [6], [9], [11] to [12]");
    expect(rangesOf([], "to")).toBe("");
  });
});

describe("a file of a company that files with the CNBV", () => {
  it("says the currency of each period, the data file of each number and its archive", async () => {
    const table = await tableOf("cemex", "income", "quarters", ENGLISH);
    const workbook = excelOf(table.title, [table], DAY, ENGLISH);
    expectAllowed(workbook);
    const sheet = sheetNamed(workbook, table.sheet);

    const words = sheet.rows.map((row) => wordsOf(row.cells[0]));
    expect(words.some((one) => one?.includes(en.export.archives.cnbv.about))).toBe(true);
    expect(words.some((one) => one?.includes(en.export.archives.sec.name))).toBe(false);
    expect(words).toContain(en.export.standard("IFRS"));

    const [, ends, currencies] = sheet.rows.filter(({ kind }) => kind === "header").map(readRow);
    expect(currencies?.[0]).toBe(en.export.currency);
    const currencyOn = (end: string): string | undefined => currencies?.[ends?.indexOf(end) ?? -1];
    expect(currencyOn("2017-12-31")).toBe("MXN");
    expect(currencyOn("2019-12-31")).toBe("USD");

    const revenue = find(sheet, measureLabel("revenue", en), "2019-12-31");
    const source = sourceOf(workbook, table.sheet, revenue.cell);
    expect(source[SOURCE.unit]).toBe("USD");
    expect(source[SOURCE.page]).toMatch(/\.xbrl, fact \S+$/u);
    expect(source[SOURCE.form]).toBe(en.filings.forms.cnbv["4"]);

    const file = csvOf(table, ENGLISH);
    const [names, ...rows] = file.sheets[0]?.rows.map(readRow) ?? [];
    expect(names?.some((name) => name?.endsWith(", MXN)"))).toBe(true);
    expect(names?.some((name) => name?.endsWith(", USD)"))).toBe(true);
    expect(rows.find(([line]) => line === measureLabel("revenue", en))?.at(-1)).toBe(
      en.export.archives.cnbv.name,
    );
  });

  it("says the unit of each number of a comparison when a company changed its currency", async () => {
    const contents = await Promise.all(
      (["ba", "cemex"] as const).map(async (company): Promise<Content> => ({
        company,
        name: NAMES[company],
        statement: await fixtureBackend.statement(company, "income", "years"),
      })),
    );
    const wanted = { measure: "revenue", periods: "years", years: undefined, isIndexed: false } as const;
    const comparable = compare(contents, wanted, en, ENGLISH.format);
    const line = measureLabel("revenue", en);
    const source = { comparable, line, title: `Compare, ${line}`, remarks: [], hasPrices: false };
    const table = await comparedExport(fixtureBackend, source, ENGLISH);
    // The file says by itself that the two companies follow different standards.
    expect(table.remarks).toContain(
      en.compare.standards([
        { standard: "US GAAP", names: [NAMES.ba] },
        { standard: "IFRS", names: [NAMES.cemex] },
      ]),
    );
    expectAllowed(excelOf(table.title, [table], DAY, ENGLISH));

    const [names, ...rows] = csvOf(table, ENGLISH).sheets[0]?.rows.map(readRow) ?? [];
    const unitOf = (company: Company, year: string): string | undefined => {
      const ending = `${year}, ${en.export.unit.toLowerCase()}`;
      const column = names?.findIndex((name) => name?.endsWith(ending)) ?? -1;
      return rows.find(([name]) => name === NAMES[company])?.[column];
    };
    expect(unitOf("cemex", "2017")).toBe("MXN");
    expect(unitOf("cemex", "2019")).toBe("USD");
    expect(unitOf("ba", "2019")).toBe("USD");
  });
});

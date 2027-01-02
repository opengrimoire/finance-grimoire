import { expect, it } from "vitest";
import type { Figure } from "$lib/backend";
import { calculatedExample, reportedExample, sourceAt, YEAR } from "$lib/backend/examples";
import { words } from "$lib/texts/index.svelte";
import { isSamePeriod, labelOf, notesOf, originOf, sentenceOf, tagWords, writtenAs } from "./sentence";

const source = sourceAt("f-1");

it("a tag becomes words", () => {
  expect(tagWords("EntityCommonStockSharesOutstanding")).toBe("Entity common stock shares outstanding");
  expect(tagWords("IRSTaxPaid")).toBe("IRS tax paid");
});

it("a part of a result has the words of the company, or the best name that exists", () => {
  const missing: Figure = { state: "missing", period: YEAR, reason: "not_reported" };
  const price: Figure = {
    state: "price",
    value: "1",
    unit: "USD/shares",
    period: YEAR,
    ticker: "ACME",
    origin: { name: "typed" },
  };
  const names = [
    reportedExample("1"),
    reportedExample("1", "USD", { source: { ...source, label: null, tag: "NetIncomeLoss" } }),
    reportedExample("1", "shares", {
      source: { ...source, label: null, tag: "EntityCommonStockSharesOutstanding" },
    }),
    calculatedExample("1", "USD", { measure: "gross_profit" }),
    calculatedExample("1"),
    missing,
    price,
    calculatedExample("1", "USD", { notes: [{ name: "of_class", class: "B", listed: "A" }] }),
  ].map((figure) => labelOf(figure, "Revenue", words));
  expect(names).toEqual([
    "Net sales",
    "Net income loss",
    "Shares on the cover of the filing",
    "Gross profit",
    "Several lines together",
    "Revenue",
    "Price of ACME",
    "Class B shares",
  ]);
});

it("shares that trade in units are counted as units, with the number of shares in one", () => {
  const perUnit: Figure = {
    state: "given",
    value: "5",
    unit: "ratio",
    period: YEAR,
    origin: "shares_per_unit",
    address: null,
  };
  const units = calculatedExample("2", "units", {
    formula: "quotient",
    inputs: [reportedExample("10", "shares"), perUnit],
  });
  expect(labelOf(units, "Market value", words)).toBe("Units");
  expect(labelOf(perUnit, "Market value", words)).toBe("Shares in one unit");
});

it("a class of shares says when it uses the price of another one", () => {
  const notes = (listed: string | null): string[] =>
    notesOf(calculatedExample("1", "USD", { notes: [{ name: "of_class", class: "B", listed }] }), words);
  expect(notes(null)).toEqual([]);
  expect(notes("A")).toEqual([
    "The class B shares have no price, because they are not listed. This uses the price of the class A shares.",
  ]);
});

it("a price says which row of which file it comes from", () => {
  const address = "https://www.sec.gov/a.zip";
  const reported = "2026-09-30";
  expect(originOf({ name: "fails", address, reported }, words)).toContain("this one is of 30 Sep 2026");
  expect(originOf({ name: "holdings", address, reported, reports: 1 }, words)).toContain("one fund");
  expect(originOf({ name: "holdings", address, reported, reports: 3 }, words)).toContain("the middle one");
  const inFunds = { name: "funds", address, reported, agreeing: 6, funds: 7 } as const;
  const funds = originOf({ ...inFunds, compared_in: null }, words);
  expect(funds).toContain("6 of 7 funds");
  expect(funds).toContain("The SEC got its report on 30 Sep 2026.");
  expect(funds).toContain("It is not a closing price of an exchange.");
  const compared = originOf({ ...inFunds, compared_in: "MXN" }, words);
  expect(compared).toContain("6 of 7 funds have the same price in Mexican pesos");
  expect(compared).not.toContain("have this price");
});

it("the panel says how the document writes the number", () => {
  const written = (value: string, scale: number): string | undefined =>
    writtenAs(reportedExample(value, "USD", { source: { ...source, scale } }), words);
  expect(written("478834000000", 6)).toBe("478,834 in the document, in millions");
  expect(written("4500000", 9)).toBe("0.0045 in the document, in billions");
  expect(written("6.11", 0)).toBeUndefined();
});

it("a long division has only decimals that a person reads", () => {
  expect(sentenceOf(calculatedExample("1.3333333333333333333333333333", "USD/shares"), words)).toBe(
    "1.333333 US dollars per share",
  );
});

it("a balance belongs to the period that ends on its day", () => {
  expect(isSamePeriod(YEAR, { start: null, end: YEAR.end })).toBe(true);
  expect(isSamePeriod(YEAR, { start: "2026-06-28", end: YEAR.end })).toBe(false);
});

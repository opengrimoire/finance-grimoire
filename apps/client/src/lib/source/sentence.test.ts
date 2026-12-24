import { expect, it } from "vitest";
import type { Figure } from "$lib/backend";
import { calculatedExample, reportedExample, sourceAt, YEAR } from "$lib/backend/examples";
import { words } from "$lib/texts/index.svelte";
import { isSamePeriod, labelOf, sentenceOf, tagWords, writtenAs } from "./sentence";

const source = sourceAt("f-1");

it("a tag becomes words", () => {
  expect(tagWords("EntityCommonStockSharesOutstanding")).toBe("Entity common stock shares outstanding");
  expect(tagWords("IRSTaxPaid")).toBe("IRS tax paid");
});

it("a part of a result has the words of the company, or the best name that exists", () => {
  const missing: Figure = { state: "missing", period: YEAR, reason: "not_reported" };
  const names = [
    reportedExample("1"),
    reportedExample("1", "USD", { source: { ...source, label: null, tag: "NetIncomeLoss" } }),
    calculatedExample("1", "USD", { measure: "gross_profit" }),
    calculatedExample("1"),
    missing,
  ].map((figure) => labelOf(figure, "Revenue", words));
  expect(names).toEqual([
    "Net sales",
    "Net income loss",
    "Gross profit",
    "Several lines together",
    "Revenue",
  ]);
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

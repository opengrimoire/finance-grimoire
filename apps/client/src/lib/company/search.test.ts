import { describe, expect, it } from "vitest";
import type { CompanyStatus } from "$lib/backend";
import { findCompanies, inOrder, mistakesIn } from "./search";

const company = (id: string, name?: string, ...tickers: readonly string[]): CompanyStatus => ({
  id,
  profile:
    name === undefined
      ? null
      : {
          name,
          country: "US",
          tickers: tickers.length === 0 ? [id.toUpperCase()] : tickers,
          exchange: "NYSE",
          fiscal_year_end_month: 12,
          industry: { en: "", es: "" },
          comparison: "second_reading",
        },
  ready: false,
  size: 0,
  done: 0,
  used: 0,
  revision: "",
  step: { name: "idle" },
});

const all = [
  company("aapl", "Apple"),
  company("amzn", "Amazon"),
  company("ba", "Boeing"),
  company("dal", "Delta Air Lines"),
  company("dis", "Walt Disney"),
  company("fcx", "Freeport-McMoRan"),
  company("googl", "Alphabet", "GOOGL", "GOOG"),
  company("ko", "Coca-Cola"),
  company("mcd", "McDonald's"),
  company("msft", "Microsoft"),
  company("wmt", "Walmart"),
  company("new"),
];
const found = (query: string): readonly string[] => findCompanies(all, query).map(({ id }) => id);

describe("the search of companies", () => {
  it("finds names and tickers, with the best one first", () => {
    expect(found("ko")).toEqual(["ko"]);
    expect(found("GOOG")).toEqual(["googl"]);
    expect(found("a")[0]).toBe("aapl");
    expect(found("walt")).toEqual(["dis"]);
    expect(found("wal")).toEqual(["dis", "wmt"]);
    expect(found("disney")).toEqual(["dis"]);
    expect(found("new")).toEqual(["new"]);
  });

  it("does not depend on spaces, signs, accents and capital letters", () => {
    for (const query of ["cocacola", "coca cola", "Coca-Cola", " CÓCA "])
      expect(found(query)).toEqual(["ko"]);
    for (const query of ["mcdonalds", "McDonald’s", "mc donald"]) expect(found(query)).toEqual(["mcd"]);
  });

  it("accepts small mistakes, and only when nothing fits without them", () => {
    expect(found("aplle")).toEqual(["aapl"]);
    expect(found("mircosoft")).toEqual(["msft"]);
    expect(found("dinsey")).toEqual(["dis"]);
    expect(found("google")).toEqual(["googl"]);
    expect(found("bowing")).toEqual(["ba"]);
    expect(found("xq")).toEqual([]);
    expect(found("toyota")).toEqual([]);
  });

  it("counts two letters in the wrong order as one mistake, and ignores the rest of the text", () => {
    expect(mistakesIn("aplpe", "apple")).toBe(1);
    expect(mistakesIn("micr", "microsoft")).toBe(0);
    expect(mistakesIn("nike", "")).toBe(4);
  });

  it("starts with the companies that the user opened last", () => {
    const ordered = inOrder(all, ["wmt", "gone", "ba"]).map(({ id }) => id);
    expect(ordered.slice(0, 4)).toEqual(["wmt", "ba", "googl", "amzn"]);
  });
});

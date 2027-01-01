import { describe, expect, it } from "vitest";
import type { Figure } from "$lib/backend";
import { calculatedExample as calculated, YEAR as period } from "$lib/backend/examples";
import { currenciesOf, type Row } from "./table";

const row = (key: string, ...figures: readonly (Figure | undefined)[]): Row<Figure> => ({
  key,
  label: key,
  depth: 0,
  figures,
});
const missing: Figure = { state: "missing", period, reason: "not_reported" };

describe("currenciesOf", () => {
  it("has nothing to say about a table with one currency", () => {
    const rows = [
      row("revenue", calculated("1", "USD"), calculated("2", "USD")),
      row("earnings", calculated("1", "USD/shares"), missing),
      row("margin", calculated("0.2", "percent"), undefined),
    ];
    expect(currenciesOf(rows, 2)).toBeUndefined();
    expect(currenciesOf([], 2)).toBeUndefined();
  });

  it("names the currencies of each column after a change of currency", () => {
    const rows = [
      row("revenue", calculated("60", "MXN"), calculated("3", "USD"), calculated("3", "USD"), missing),
      row("earnings", calculated("1", "MXN/shares"), calculated("1", "MXN/shares"), undefined, missing),
      row("shares", calculated("5", "shares"), calculated("5", "shares"), calculated("5", "shares"), missing),
    ];
    expect(currenciesOf(rows, 4)).toEqual([["MXN"], ["MXN", "USD"], ["USD"], []]);
  });
});

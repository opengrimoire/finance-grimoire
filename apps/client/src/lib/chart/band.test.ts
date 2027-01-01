import { describe, expect, it } from "vitest";
import type { Figure } from "$lib/backend";
import { calculatedExample as calculated, YEAR as period } from "$lib/backend/examples";
import type { Row } from "$lib/table/table";
import { bandOf, slotOf, toggled } from "./band";

const row = (key: string, ...figures: readonly Figure[]): Row<Figure> => ({
  key,
  label: key.toUpperCase(),
  depth: 0,
  figures,
});
const missing: Figure = { state: "missing", period, reason: "not_reported" };

describe("toggled", () => {
  it("gives a row the first free color and keeps the colors of the others", () => {
    const three = ["a", "b", "c"].reduce((picked: readonly (string | undefined)[], one) => {
      return toggled(picked, one) ?? [];
    }, []);
    const without = toggled(three, "a") ?? [];
    expect(slotOf(without, "a")).toBeUndefined();
    expect([slotOf(without, "b"), slotOf(without, "c")]).toEqual([1, 2]);
    expect(slotOf(toggled(without, "d") ?? [], "d")).toBe(0);
  });

  it("has five colors", () => {
    expect(toggled(["a", "b", "c", "d", "e"], "f")).toBeUndefined();
    expect(slotOf(toggled(["a", "b", "c", "d", "e"], "e") ?? [], "e")).toBeUndefined();
  });
});

describe("bandOf", () => {
  const rows = [
    row("revenue", missing, calculated("5000000000", "USD")),
    row("income", calculated("1", "USD"), calculated("2", "USD")),
    row("margin", calculated("0.2", "percent"), missing),
    row("interest", missing, missing),
  ];

  it("has one chart for each unit and names the rows without a number", () => {
    const { charts, empty } = bandOf(rows, ["revenue", "margin", "income", "interest"], true);
    expect(charts.map(({ unit, kind, series }) => [unit, kind, series.map(({ key }) => key)])).toEqual([
      ["USD", "line", ["revenue", "income"]],
      ["percent", "line", ["margin"]],
    ]);
    expect(empty).toEqual(["INTEREST"]);
  });

  it("draws a row that changes its currency once for each currency", () => {
    const changed = row("revenue", calculated("60", "MXN"), missing, calculated("3", "USD"));
    const { charts } = bandOf([changed], ["revenue"], false);
    expect(charts.map(({ unit }) => unit)).toEqual(["MXN", "USD"]);
    const values = charts.map(({ series }) =>
      series[0]?.points.map((point) => point && ("value" in point.figure ? point.figure.value : "none")),
    );
    expect(values).toEqual([
      ["60", "none", undefined],
      [undefined, "none", "3"],
    ]);
  });

  it("uses bars only for money of one row", () => {
    expect(bandOf(rows, ["revenue"], true).charts[0]?.kind).toBe("bar");
    expect(bandOf(rows, ["revenue"], false).charts[0]?.kind).toBe("line");
    expect(bandOf(rows, ["margin"], true).charts[0]?.kind).toBe("line");
  });

  it("ignores a row that the table does not have", () => {
    expect(bandOf(rows, ["other"], true)).toEqual({ charts: [], empty: [] });
  });
});

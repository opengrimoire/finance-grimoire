import { describe, expect, it } from "vitest";
import { axisOf, type ChartCell, closest, drawn, moveInChart, ticksThatFit } from "./chart";

describe("axisOf", () => {
  it("uses three to five round numbers", () => {
    for (const values of [[12, 97], [1, 3], [880, 1013], [0.031, 0.094], [-40, 75], [-9, -7], [5], []]) {
      const { ticks, least, most } = axisOf(values);
      expect(ticks.length, String(values)).toBeGreaterThanOrEqual(3);
      expect(ticks.length, String(values)).toBeLessThanOrEqual(5);
      expect(least).toBeLessThanOrEqual(Math.min(...values, Infinity));
      expect(most).toBeGreaterThanOrEqual(Math.max(...values, -Infinity));
    }
  });

  it("starts at zero only when the values are far from each other", () => {
    expect(axisOf([10, 100]).least).toBe(0);
    expect(axisOf([90, 100]).least).toBeGreaterThan(0);
    expect(axisOf([-100, -10]).most).toBe(0);
  });

  it("gives the decimals that its numbers need", () => {
    expect(axisOf([0, 100]).decimals).toBe(0);
    expect(axisOf([0, 1]).decimals).toBe(1);
    expect(axisOf([0.01, 0.09]).decimals).toBe(2);
  });
});

describe("drawn", () => {
  it("keeps a gap where a number is missing", () => {
    const figure = { state: "forecast", value: "2500000", unit: "USD" } as const;
    const key = { year: 2026, span: { kind: "quarter", quarter: 1 }, measure: "revenue" } as const;
    const points = [
      { figure: { ...figure, key } },
      undefined,
      { figure: { ...figure, key }, range: { low: "2000000", high: "3000000" } },
    ];
    expect(drawn({ key: "a", name: "A", slot: 0, points }, -6)).toEqual([
      { column: 0, value: 2.5, low: 2.5, high: 2.5 },
      undefined,
      { column: 2, value: 2.5, low: 2, high: 3 },
    ]);
  });
});

describe("ticksThatFit", () => {
  it("keeps the newest text and leaves out the ones without space", () => {
    expect(ticksThatFit([0, 40, 80, 120], 40)).toEqual([0, 1, 2, 3]);
    expect(ticksThatFit([0, 40, 80, 120], 41)).toEqual([1, 3]);
    expect(ticksThatFit([0, 40, 80, 120], 100)).toEqual([0, 3]);
    expect(ticksThatFit([10], 40)).toEqual([0]);
    expect(ticksThatFit([], 40)).toEqual([]);
  });
});

describe("closest", () => {
  it("skips the places without a number", () => {
    expect(closest([0, undefined, 20], 11)).toBe(2);
    expect(closest([undefined], 11)).toBeUndefined();
  });
});

describe("moveInChart", () => {
  const known = ["11011", "01110"];
  const has = ({ column, series }: ChartCell): boolean => known[series]?.[column] === "1";
  const go = (key: string, column: number, series: number): ChartCell | undefined =>
    moveInChart(key, { column, series }, has, { columns: 5, series: 2 });

  it("goes over a gap", () => {
    expect(go("ArrowRight", 1, 0)).toEqual({ column: 3, series: 0 });
    expect(go("ArrowLeft", 3, 0)).toEqual({ column: 1, series: 0 });
  });

  it("stays at the ends", () => {
    expect(go("ArrowRight", 4, 0)).toEqual({ column: 4, series: 0 });
    expect(go("ArrowDown", 4, 0)).toEqual({ column: 4, series: 0 });
    expect(go("Home", 3, 1)).toEqual({ column: 1, series: 1 });
    expect(go("End", 1, 1)).toEqual({ column: 3, series: 1 });
  });

  it("goes to another series and ignores other keys", () => {
    expect(go("ArrowDown", 1, 0)).toEqual({ column: 1, series: 1 });
    expect(go("ArrowUp", 1, 1)).toEqual({ column: 1, series: 0 });
    expect(go("a", 1, 1)).toBeUndefined();
  });
});

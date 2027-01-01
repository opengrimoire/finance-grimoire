import { describe, expect, it } from "vitest";
import type { Figure } from "$lib/backend";
import { calculatedExample as calculated, reportedExample, YEAR as period } from "$lib/backend/examples";
import { en } from "$lib/texts/en";
import { es } from "$lib/texts/es";
import { systemLanguage } from "$lib/texts/index.svelte";
import { indexOf, shift } from "./decimal";
import { chartScale, Format, lengthOf, rowStyle, scaleOf, sizeOf } from "./format";

const english = new Format("en-US", en);
const spanish = new Format("es-MX", es);
const reported = (value: string): Figure => reportedExample(value, "USD/shares", { decimals: 2 });

describe("a power of ten", () => {
  it("moves the decimal point without rounding", () => {
    for (const [value, power, expected] of [
      ["478834000000", -6, "478834"],
      ["-1234567", -6, "-1.234567"],
      ["5", -6, "0.000005"],
      ["0.4693", 2, "46.93"],
      ["12.5", 3, "12500"],
      ["792281625142643375935.43950335", -9, "792281625142.64337593543950335"],
      ["0", -6, "0"],
    ] as const) {
      expect(shift(value, power)).toBe(expected);
    }
  });
});

describe("a number in a table", () => {
  it("has the scale of the table, a real minus sign and the decimals of its unit", () => {
    const style = { scale: 6 };
    for (const [value, unit, expected] of [
      ["478834000000", "USD", "478,834"],
      ["-1234500000", "USD", "\u22121,235"],
      ["7.4", "USD/shares", "7.40"],
      ["14900000000", "shares", "14,900"],
      ["0.46931", "percent", "46.9%"],
      ["-0.0004", "percent", "0.0%"],
      ["1.005", "ratio", "1.01"],
      ["9007199254740993000001", "USD", "9,007,199,254,740,993"],
    ] as const) {
      for (const format of [english, spanish])
        expect(format.figure(calculated(value, unit), style)).toBe(expected);
    }
  });

  it("shows its state when it has no value", () => {
    const states: Figure[] = [
      { state: "missing", period, reason: "not_reported" },
      { state: "meaningless", period, reason: "negative_base" },
      { state: "not_applicable", period, reason: "no_such_item" },
    ];
    expect(states.map((figure) => english.figure(figure, { scale: 6 }))).toEqual(["\u2013", "n/m", "n/a"]);
    expect(states.map((figure) => spanish.figure(figure, { scale: 6 }))).toEqual(["\u2013", "n/s", "n/a"]);
    expect(states.map((figure) => english.plain(figure, { scale: 6 }))).toEqual(["", "", ""]);
  });

  it("keeps the decimals that a company reports per share", () => {
    const row = [reported("0.235"), reported("0.22"), calculated("0.2283333333", "USD/shares")];
    expect(row.map((figure) => english.figure(figure, rowStyle(row, 6)))).toEqual([
      "0.235",
      "0.220",
      "0.228",
    ]);
    const par = [reported("0.00001")];
    expect(par.map((figure) => english.figure(figure, rowStyle(par, 6)))).toEqual(["0.00001"]);
    expect(rowStyle([reported("7.4")], 6)).toEqual({ scale: 6 });
  });

  it("is plain in a spreadsheet", () => {
    expect(spanish.plain(calculated("-1234567890", "USD"), { scale: 6 })).toBe("-1235");
  });

  it("gets more decimals when it would look like zero", () => {
    const row = [calculated("400000", "USD"), calculated("25000000", "USD")];
    expect(rowStyle(row, 6)).toEqual({ scale: 6, decimals: 1 });
    expect(row.map((figure) => english.figure(figure, rowStyle(row, 6)))).toEqual(["0.4", "25.0"]);
    const small = [calculated("4000", "USD"), calculated("25000000", "USD")];
    expect(small.map((figure) => english.figure(figure, rowStyle(small, 6)))).toEqual(["0.004", "25.000"]);
    expect(rowStyle([calculated("0", "USD"), calculated("-600000", "USD")], 6)).toEqual({ scale: 6 });
  });
});

describe("words", () => {
  it("name large numbers, and a billion is mil millones in Spanish", () => {
    for (const [value, first, second] of [
      ["391035000000", "391.0 billion", "391.0 mil millones"],
      ["-2745000", "\u22122.7 million", "\u22122.7 millones"],
      ["3512000000000", "3.5 trillion", "3.5 billones"],
      ["999999", "999,999", "999,999"],
    ] as const) {
      expect(english.large(value)).toBe(first);
      expect(spanish.large(value)).toBe(second);
    }
  });

  it("give a number of a chart four digits, and its axis a unit", () => {
    const write = (value: string, unit = "USD"): string =>
      english.brief(calculated(value, unit), { scale: 0 });
    expect(["391035000000", "12643000000", "-1234567890", "999"].map((value) => write(value))).toEqual([
      "391.0 billion",
      "12.64 billion",
      "\u22121.235 billion",
      "999",
    ]);
    expect(write("0.4567", "percent")).toBe("45.7%");
    expect(english.brief({ state: "missing", period, reason: "not_reported" }, { scale: 0 })).toBe("\u2013");
    expect(chartScale([calculated("391035000000", "USD"), calculated("12", "USD")])).toBe(9);
    expect(chartScale([calculated("1500", "ratio")])).toBe(0);
    expect(english.scaledUnit("USD", 9)).toBe("Billions of US dollars");
    expect(english.scaledUnit("days", 0)).toBe("Days");
    expect(english.scaledUnit("percent", 0)).toBe("");
  });

  it("state the unit of a table once", () => {
    const figures = [calculated("1", "USD"), calculated("1", "USD/shares")];
    expect(english.tableUnit(figures, 6)).toBe("Millions of US dollars, except per share");
    expect(spanish.tableUnit(figures, 6)).toBe(
      "Millones de dólares estadounidenses, excepto datos por acción",
    );
    expect(spanish.tableUnit([calculated("1", "USD"), calculated("1", "shares")], 0)).toBe(
      "Dólares estadounidenses y acciones",
    );
    expect(english.tableUnit([calculated("1", "percent")], 6)).toBe("");
    const changed = [calculated("1", "MXN"), calculated("1", "USD"), calculated("1", "shares")];
    expect(english.tableUnit(changed, 6)).toBe("Millions of Mexican pesos, US dollars and shares");
    expect(spanish.tableUnit(changed, 6)).toBe(
      "Millones de pesos mexicanos, dólares estadounidenses y de acciones",
    );
  });

  it("write the size of files, and something small is not zero", () => {
    expect(english.size(5_345_678)).toBe("5.3 MB");
    expect(spanish.size(12_000)).toBe("0.1 MB");
    expect(english.size(0)).toBe("0.0 MB");
  });

  it("write a number completely", () => {
    expect(english.exact("478834000000", "USD")).toBe("478,834,000,000 US dollars");
    expect(spanish.exact("7.4", "USD/shares")).toBe("7.40 dólares estadounidenses por acción");
    expect(english.exact("182.5", "MXN/units")).toBe("182.50 Mexican pesos per unit");
    expect(spanish.exact("182.5", "MXN/units")).toBe("182.50 pesos mexicanos por unidad");
    expect(english.exact("3578226270", "units")).toBe("3,578,226,270 units");
    expect(english.exact("0.46931", "percent")).toBe("46.93%");
  });

  it("write dates and periods in the same order in both languages", () => {
    expect(english.date("2026-09-06")).toBe("6 Sep 2026");
    expect(spanish.date("2026-09-06")).toBe("6 sep 2026");
    expect(spanish.date("2026-01-31")).toBe("31 ene 2026");
    expect(english.period(period)).toBe("Year to 26 Sep 2026");
    expect(spanish.period({ start: null, end: "2026-09-26" })).toBe("Al 26 sep 2026");
  });
});

describe("a period", () => {
  it("has the length of its days", () => {
    for (const [start, end, expected] of [
      [null, "2026-09-26", "moment"],
      ["2026-03-29", "2026-06-27", "quarter"],
      ["2025-09-28", "2026-03-28", "half"],
      ["2025-09-28", "2026-06-27", "nineMonths"],
      ["2022-09-25", "2023-09-30", "year"],
      ["2026-09-01", "2026-09-26", "other"],
    ] as const) {
      expect(lengthOf({ start, end })).toBe(expected);
    }
  });
});

it("a document in thousands is shown in thousands", () => {
  const figure = (decimals: number | null): Figure => reportedExample("1000", "USD", { decimals });
  expect(scaleOf([figure(-3), figure(-3), figure(-6), figure(2)])).toBe(3);
  expect(scaleOf([figure(-6), figure(-8), figure(null)])).toBe(6);
  expect(scaleOf([])).toBe(0);
});

it("the first language of the system that the app has is used", () => {
  expect(systemLanguage(["fr-CA", "es-419", "en"])).toBe("es");
  expect(systemLanguage(["fr"])).toBe("en");
});

it("a standard table is shown in the largest unit that keeps its numbers readable", () => {
  const sized = (...values: readonly string[]): number =>
    sizeOf(values.map((value) => reportedExample(value, "USD")));
  expect(sized("478834000000", "12")).toBe(6);
  expect(sized("-1234567")).toBe(3);
  expect(sized("999")).toBe(0);
  expect(sizeOf([reportedExample("14776353000", "shares")])).toBe(0);
});

it("an index is exact for numbers of any size", () => {
  expect(indexOf("416161000000", "93736000000", 8)).toBe("443.97136639");
  expect(indexOf("0.2697", "0.2697", 8)).toBe("100");
  expect(indexOf("-1", "3", 2)).toBe("-33.33");
  expect(indexOf("2", "3", 2)).toBe("66.67");
  expect(() => indexOf("1", "0", 2)).toThrow(RangeError);
  expect(english.exact("443.97136639", "index")).toBe("443.97");
  expect(english.amount("443.97136639", "index", { scale: 6 })).toBe("444.0");
});

it("a month has its name in the language of the interface", () => {
  expect(new Format("en-US", en).month(9)).toBe("September");
  expect(new Format("es-MX", es).month(12)).toBe("diciembre");
});

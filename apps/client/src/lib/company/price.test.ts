import { describe, expect, it } from "vitest";
import { dayOf, daysToType, readPrice } from "./price";

describe("a typed price", () => {
  it.each([
    ["123.45", "123.45"],
    [" $ 1,234.5 ", "1234.5"],
    ["1234567", "1234567"],
    ["007.10", "7.10"],
    ["0.00000001", "0.00000001"],
    ["100,000,000", "100000000"],
  ])("can be written as %s", (text, value) => {
    expect(readPrice(text)).toBe(value);
  });

  it.each([
    "",
    "abc",
    "0",
    "0.00",
    "-5",
    "1,5",
    "12,34.5",
    "1.2.3",
    "1e5",
    ".5",
    "0.123456789",
    "100000001",
    "0,123",
  ])("is not %s", (text) => {
    expect(readPrice(text)).toBeUndefined();
  });
});

describe("the days for a typed price", () => {
  it("are the weekdays after the last known price", () => {
    // 27 November 2026 is a Friday.
    expect(daysToType("2026-11-27", "2026-12-02", 60)).toEqual(["2026-12-02", "2026-12-01", "2026-11-30"]);
    expect(daysToType("2026-11-27", "2026-11-29", 60)).toEqual([]);
    expect(daysToType("2026-11-27", "2026-11-20", 60)).toEqual([]);
  });

  it("have a limit when there is no price or an old one", () => {
    expect(daysToType(null, "2026-12-06", 3)).toEqual(["2026-12-04", "2026-12-03", "2026-12-02"]);
    expect(daysToType("2022-10-31", "2026-12-24", 60)).toHaveLength(60);
  });

  it("end on the day of the device and not on the one of Greenwich", () => {
    expect(dayOf(new Date(2026, 0, 5, 23, 59))).toBe("2026-01-05");
  });
});

import { describe, expect, it } from "vitest";
import { isInRange, moveInGrid, rangeOf, toTabSeparated } from "./grid";

/** A heading, two lines, a heading, one line and a heading at the end. */
const shape = { headings: [true, false, false, true, false, true], columns: 3, page: 3 };

describe("moving in a table", () => {
  it("skips headings in a column of numbers, but not in the labels", () => {
    const cases = [
      ["ArrowDown", { row: 2, column: 2 }, { row: 4, column: 2 }],
      ["ArrowDown", { row: 2, column: 0 }, { row: 3, column: 0 }],
      ["ArrowUp", { row: 1, column: 2 }, { row: 1, column: 2 }],
      ["ArrowDown", { row: 4, column: 1 }, { row: 4, column: 1 }],
      ["PageDown", { row: 2, column: 1 }, { row: 4, column: 1 }],
      ["PageUp", { row: 4, column: 1 }, { row: 1, column: 1 }],
      ["PageUp", { row: 2, column: 1 }, { row: 1, column: 1 }],
      ["PageDown", { row: 1, column: 0 }, { row: 4, column: 0 }],
    ] as const;
    for (const [key, from, to] of cases) expect(moveInGrid(key, false, from, shape), key).toEqual(to);
  });

  it("stays inside the table and stops at the label of a heading", () => {
    expect(moveInGrid("ArrowRight", false, { row: 1, column: 3 }, shape)).toEqual({ row: 1, column: 3 });
    expect(moveInGrid("ArrowRight", false, { row: 0, column: 0 }, shape)).toEqual({ row: 0, column: 0 });
    expect(moveInGrid("ArrowLeft", false, { row: 1, column: 0 }, shape)).toEqual({ row: 1, column: 0 });
    expect(moveInGrid("End", false, { row: 1, column: 0 }, shape)).toEqual({ row: 1, column: 3 });
    expect(moveInGrid("End", true, { row: 1, column: 0 }, shape)).toEqual({ row: 5, column: 0 });
    expect(moveInGrid("Home", true, { row: 4, column: 2 }, shape)).toEqual({ row: 0, column: 0 });
    expect(moveInGrid("x", false, { row: 4, column: 2 }, shape)).toBeUndefined();
  });
});

it("a range has the same cells from each of its corners", () => {
  const range = rangeOf({ row: 4, column: 1 }, { row: 2, column: 3 });
  expect(range).toEqual({ top: 2, bottom: 4, left: 1, right: 3 });
  expect(isInRange({ row: 3, column: 2 }, range)).toBe(true);
  expect(isInRange({ row: 3, column: 0 }, range)).toBe(false);
});

it("a text with a tab or a line break stays in one cell", () => {
  expect(
    toTabSeparated([
      ["Net\tsales\n(total)", "1"],
      ["", "-2"],
    ]),
  ).toBe("Net sales (total)\t1\n\t-2");
});

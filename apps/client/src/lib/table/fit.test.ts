import { expect, it } from "vitest";
import { labelWidthFor } from "./fit";

it("the labels have their usual width when all columns fit", () => {
  expect(labelWidthFor(1000, 100, 3, 16)).toBe(320);
  expect(labelWidthFor(500, 90, 2, 16)).toBe(225);
});

it("otherwise only whole columns are visible", () => {
  for (const room of [432, 640, 777, 1001, 1440]) {
    const width = labelWidthFor(room, 93, 40, 16);
    expect(width).toBeGreaterThanOrEqual(128);
    expect(width).toBeLessThanOrEqual(320 + 93);
    expect((room - width) % 93).toBe(0);
  }
});

it("the labels stay readable without room for one column", () => {
  expect(labelWidthFor(200, 93, 3, 16)).toBe(128);
});

it("with text at 200%, one whole number stays beside the labels", () => {
  expect(labelWidthFor(467, 150, 40, 32)).toBe(317);
});

it("beside the source panel, the labels take the space of one period more", () => {
  expect(labelWidthFor(428, 88, 40, 16)).toBe(252);
});

import { tick } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { reportedExample, sourceAt } from "$lib/backend/examples";
import { type Checked, FOLLOW_DELAY, SourcePanel } from "./panel.svelte";

function checked(row: string, focus = vi.fn()): Checked {
  const figure = reportedExample("1", "USD", { source: sourceAt(row) });
  return { company: "aapl", table: "income", cell: { row, column: "2026" }, label: row, figure, focus };
}

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

it("opens at once, and the same number closes it and gets the focus", async () => {
  const panel = new SourcePanel();
  const number = checked("f-1");
  panel.toggle(number);
  expect(panel.place?.anchor).toBe("f-1");
  expect(panel.cellIn("income")).toEqual(number.cell);
  expect(panel.cellIn("balance")).toBeUndefined();
  panel.toggle(checked("f-1"));
  expect(panel.checked).toBeUndefined();
  expect(panel.place).toBeUndefined();
  await tick();
  expect(number.focus).toHaveBeenCalledOnce();
});

it("follows the keyboard only while it is open, and loads only the last page", () => {
  const panel = new SourcePanel();
  panel.follow(checked("f-1"));
  expect(panel.checked).toBeUndefined();
  panel.toggle(checked("f-1"));
  panel.follow(checked("f-2"));
  panel.follow(checked("f-3"));
  expect(panel.checked?.label).toBe("f-3");
  expect(panel.place?.anchor).toBe("f-1");
  vi.advanceTimersByTime(FOLLOW_DELAY);
  expect(panel.place?.anchor).toBe("f-3");
});

it("does not open a page after it was closed", () => {
  const panel = new SourcePanel();
  panel.toggle(checked("f-1"));
  panel.follow(checked("f-2"));
  panel.close();
  vi.advanceTimersByTime(FOLLOW_DELAY);
  expect(panel.place).toBeUndefined();
});

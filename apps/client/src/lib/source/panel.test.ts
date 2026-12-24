import { tick } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Figure } from "$lib/backend";
import { type Checked, FOLLOW_DELAY, SourcePanel } from "./panel.svelte";

const period = { start: null, end: "2026-09-26" };

function checked(row: string, focus = vi.fn()): Checked {
  const figure: Figure = {
    state: "reported",
    value: "1",
    unit: "USD",
    period,
    decimals: -6,
    source: {
      filing: { cik: 1, accession: "a", form: "10-K", filed: "2026-10-30" },
      namespace: "us-gaap",
      tag: "Assets",
      place: { kind: "inline", accession: "a", document: "a.htm", anchor: row },
    },
  };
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

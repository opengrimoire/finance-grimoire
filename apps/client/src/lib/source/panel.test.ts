import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Figure } from "$lib/backend";
import { reportedExample, sourceAt } from "$lib/backend/examples";
import { type Checked, FOLLOW_DELAY, SourcePanel } from "./panel.svelte";

function checked(row: string, focus = vi.fn()): Checked {
  const figure = reportedExample("1", "USD", { source: sourceAt(row) });
  return {
    company: "aapl",
    table: "income",
    cell: { row, column: "2026" },
    label: row,
    period: figure.period,
    shown: figure,
    figure,
    focus,
  };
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

it("closes when its table gets new content, and returns the focus only if the table is still there", async () => {
  const panel = new SourcePanel();
  const number = checked("f-1");
  panel.toggle(number);
  panel.renew("balance");
  expect(panel.checked).toBeUndefined();
  await tick();
  expect(number.focus).not.toHaveBeenCalled();
  panel.toggle(number);
  panel.renew("income");
  expect(panel.checked).toBeUndefined();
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

describe("a number whose source is asked for", () => {
  /** Makes a number whose source arrives when the test wants it. */
  function asked(row: string): { number: Checked; answer: () => void; fail: () => void } {
    const { promise, resolve, reject } = Promise.withResolvers<Figure>();
    const known = checked(row);
    return {
      number: { ...known, figure: () => promise },
      answer: () => {
        resolve(reportedExample("1", "USD", { source: sourceAt(row) }));
      },
      fail: () => {
        reject(new Error("no answer"));
      },
    };
  }

  it("keeps the page before until the source is known", async () => {
    const panel = new SourcePanel();
    panel.toggle(checked("f-1"));
    const next = asked("f-2");
    panel.follow(next.number);
    vi.advanceTimersByTime(FOLLOW_DELAY);
    expect(panel.checked?.label).toBe("f-2");
    expect(panel.current).toBeUndefined();
    expect(panel.place?.anchor).toBe("f-1");
    next.answer();
    await vi.runAllTimersAsync();
    expect(panel.current?.state).toBe("reported");
    expect(panel.place?.anchor).toBe("f-2");
  });

  it("ignores an answer that comes too late", async () => {
    const panel = new SourcePanel();
    const slow = asked("f-1");
    panel.toggle(slow.number);
    panel.toggle(checked("f-2"));
    slow.answer();
    await vi.runAllTimersAsync();
    expect(panel.place?.anchor).toBe("f-2");
  });

  it("says when the source cannot be read", async () => {
    const log = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const panel = new SourcePanel();
    const broken = asked("f-1");
    panel.toggle(broken.number);
    broken.fail();
    await vi.runAllTimersAsync();
    expect(panel.isBroken).toBe(true);
    panel.toggle(checked("f-2"));
    expect(panel.isBroken).toBe(false);
    log.mockRestore();
  });
});

describe("the way through the inputs", () => {
  const input = (anchor: string): Figure => reportedExample("1", "USD", { source: sourceAt(anchor) });

  it("goes deeper, and back to the button that was pressed", () => {
    const panel = new SourcePanel();
    panel.enter(input("f-1"), "input-0");
    expect(panel.path).toEqual([]);
    panel.toggle(checked("f-0"));
    panel.enter(input("f-1"), "input-0");
    panel.enter(input("f-2"), "input-3");
    expect(panel.place?.anchor).toBe("f-2");
    expect(panel.back(1)?.from).toBe("input-3");
    expect(panel.place?.anchor).toBe("f-1");
    expect(panel.back(0)?.from).toBe("input-0");
    expect(panel.place?.anchor).toBe("f-0");
  });

  it("starts again with the next number, and the page stays until that one is known", () => {
    const panel = new SourcePanel();
    panel.toggle(checked("f-0"));
    panel.enter(input("f-1"), "input-0");
    panel.follow(checked("f-2"));
    expect(panel.path).toEqual([]);
    expect(panel.place?.anchor).toBe("f-1");
    vi.advanceTimersByTime(FOLLOW_DELAY);
    expect(panel.place?.anchor).toBe("f-2");
  });
});

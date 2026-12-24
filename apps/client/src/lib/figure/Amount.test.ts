import { type ComponentProps, flushSync, mount, unmount } from "svelte";
import { afterEach, expect, it } from "vitest";
import type { KeyedNumber, Showable } from "$lib/backend";
import { calculatedExample, YEAR } from "$lib/backend/examples";
import { words } from "$lib/texts/index.svelte";
import Amount from "./Amount.svelte";

const style = { scale: 6 };

function show(figure: Showable): HTMLElement {
  const target = document.createElement("div");
  mounted.push(mount(Amount, { target, props: { figure, style } }));
  flushSync();
  return target;
}

const mounted: object[] = [];
afterEach(async () => {
  words.language = "en";
  await Promise.all(mounted.splice(0).map((component) => unmount(component)));
});

it("shows a number and follows the language of its state", () => {
  expect(show(calculatedExample("-2000000")).textContent.trim()).toBe("\u22122");

  const state = show({ state: "meaningless", period: YEAR, reason: "negative_base" });
  expect(state.querySelector("[aria-hidden]")?.textContent).toBe("n/m");
  expect(state.querySelector(".sr-only")?.textContent).toBe("No meaning");
  words.language = "es";
  flushSync();
  expect(state.querySelector("[aria-hidden]")?.textContent).toBe("n/s");
  expect(state.querySelector(".sr-only")?.textContent).toBe("Sin significado");
});

/** The compiler checks this test. `check:types` fails when a line below is allowed. */
it("does not accept a number without a source", () => {
  const number = { state: "reported", value: "2000000", unit: "USD", restated: false } as const;
  const keyed: KeyedNumber = { ...number, key: { year: 2026, span: { kind: "year" }, measure: "revenue" } };
  const accepted: ComponentProps<typeof Amount> = { figure: keyed, style };
  // @ts-expect-error A number of a table needs the way to its source.
  const withoutKey: ComponentProps<typeof Amount> = { figure: number, style };
  // @ts-expect-error A plain number does not say where it comes from.
  const plain: ComponentProps<typeof Amount> = { figure: 2, style };
  // @ts-expect-error A text does not say it either.
  const text: ComponentProps<typeof Amount> = { figure: "2", style };
  expect([accepted, withoutKey, plain, text]).toHaveLength(4);
  expect(show(keyed).textContent.trim()).toBe("2");
});

it("marks a number that filings give with other values too", () => {
  words.language = "en";
  const keyed = (restated: boolean): KeyedNumber => ({
    state: "reported",
    value: "2000000",
    unit: "USD",
    restated,
    key: { year: 2026, span: { kind: "year" }, measure: "revenue" },
  });
  const spoken = (figure: KeyedNumber): string | undefined =>
    show(figure).querySelector(".sr-only")?.textContent;
  expect(spoken(keyed(true))).toBe(`, ${words.t.otherVersions}`);
  expect(spoken(keyed(false))).toBeUndefined();
});

import { flushSync, mount, unmount } from "svelte";
import { afterEach, expect, it } from "vitest";
import type { Figure } from "$lib/backend";
import { words } from "$lib/texts/index.svelte";
import Amount from "./Amount.svelte";

const period = { start: null, end: "2026-09-26" };

function show(figure: Figure): HTMLElement {
  const target = document.createElement("div");
  mounted.push(mount(Amount, { target, props: { figure, style: { scale: 6 } } }));
  flushSync();
  return target;
}

const mounted: object[] = [];
afterEach(async () => {
  words.language = "en";
  await Promise.all(mounted.splice(0).map((component) => unmount(component)));
});

it("shows a number and follows the language of its state", () => {
  const value = show({
    state: "calculated",
    value: "-2000000",
    unit: "USD",
    period,
    formula: "sum",
    measure: null,
    inputs: [],
  });
  expect(value.textContent.trim()).toBe("\u22122");

  const state = show({ state: "meaningless", period, reason: "negative_base" });
  expect(state.querySelector("[aria-hidden]")?.textContent).toBe("n/m");
  expect(state.querySelector(".sr-only")?.textContent).toBe("No meaning");
  words.language = "es";
  flushSync();
  expect(state.querySelector("[aria-hidden]")?.textContent).toBe("n/s");
  expect(state.querySelector(".sr-only")?.textContent).toBe("Sin significado");
});

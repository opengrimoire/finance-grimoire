import { expect, test } from "vitest";

import { buildSteps, readOptions } from "./data-build.ts";

/** Returns the words of each step that say what it does. */
function names(args: string[]): string[] {
  return buildSteps(readOptions(args), "/data").map((step) => step.args.join(" "));
}

test("the comparison comes before the pack", () => {
  const steps = names([]);
  const position = (word: string) => steps.findIndex((step) => step.includes(` ${word}`));
  const order = ["download", "extract", "reference", "prices", "compare", "pack"].map(position);
  expect(order).toEqual([0, 1, 2, 3, 4, 5]);
});

test("every step gets the chosen companies", () => {
  for (const step of names(["aapl", "xom"])) expect(step).toMatch(/ aapl xom$/u);
});

test("only the pack renews, and only named companies", () => {
  const steps = names(["--renew", "aapl"]);
  expect(steps.filter((step) => step.includes("--renew"))).toEqual([steps.at(-1)]);
  expect(() => readOptions(["--renew"])).toThrow("needs the companies");
  expect(() => readOptions(["--fast"])).toThrow("--fast");
});

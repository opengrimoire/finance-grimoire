import { expect, test } from "@playwright/test";

test("the included font has digits of equal width", async ({ page }) => {
  await page.goto("/");
  const result = await page.evaluate(async () => {
    const family = getComputedStyle(document.documentElement).fontFamily.split(",", 1)[0] ?? "";
    const widths = (font: string, weight: number): number[] => {
      const text = document.createElement("span");
      text.style.cssText = `position:absolute;font:${String(weight)} 100px ${font};font-variant-numeric:tabular-nums`;
      document.body.append(text);
      const found = Array.from({ length: 10 }, (_, digit) => {
        text.textContent = String(digit).repeat(10);
        return text.getBoundingClientRect().width;
      });
      text.remove();
      return found;
    };
    // Without a loaded font, the test would measure the font of the machine.
    const loaded = await Promise.all(
      [400, 600].map((weight) => document.fonts.load(`${String(weight)} 14px ${family}`)),
    );
    return {
      family,
      loaded: loaded.map((faces) => faces.map((face) => face.status)),
      normal: widths(family, 400),
      strong: widths(family, 600),
      other: widths("monospace", 400),
    };
  });
  expect(result.family).toContain("Source Sans 3");
  expect(result.loaded).toEqual([["loaded"], ["loaded"]]);
  expect(new Set(result.normal).size).toBe(1);
  expect(new Set(result.strong).size).toBe(1);
  expect(result.normal[0]).not.toBe(result.other[0]);
});

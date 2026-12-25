import { expect, type Page, test } from "@playwright/test";
import findProblems from "./axe";

const TABLE = "/src/dev/table.html";

const last = (page: Page) => page.getByTestId("last");
const cell = (page: Page, row: number, column: number) =>
  page.locator(`tbody tr:nth-child(${String(row + 1)}) > :nth-child(${String(column + 1)})`);

/** Copies and returns the text that the page gives to the clipboard. */
async function copy(page: Page): Promise<string> {
  await page.evaluate(() => {
    document.addEventListener(
      "copy",
      (event) => (document.body.dataset["copied"] = event.clipboardData?.getData("text/plain") ?? ""),
      { once: true },
    );
  });
  await page.keyboard.press("Control+C");
  return page.evaluate(() => document.body.dataset["copied"] ?? "");
}

test.beforeEach(async ({ page }) => {
  await page.goto(TABLE);
});

for (const theme of ["light", "dark"]) {
  test(`a large table is accessible in the ${theme} theme`, async ({ page }) => {
    await page.goto(`${TABLE}?${theme}`);
    await cell(page, 3, 40).click();
    await page.keyboard.press("Shift+ArrowUp");
    expect(await findProblems(page)).toEqual([]);
  });
}

test("opens at the newest period, with one stop for the Tab key", async ({ page }) => {
  await expect(cell(page, 1, 40)).toBeInViewport({ ratio: 1 });
  await expect(cell(page, 1, 1)).not.toBeInViewport();
  await expect(page.locator("table [tabindex='0']")).toHaveCount(1);
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await expect(page.locator("table [tabindex='0']")).toHaveCount(1);
});

test("the focused cell is never under the header or the labels", async ({ page }) => {
  await cell(page, 1, 40).click();
  await page.keyboard.press("Control+End");
  await expect(cell(page, 59, 40)).toBeFocused();
  for (let step = 0; step < 39; step += 1) await page.keyboard.press("ArrowLeft");
  await expect(cell(page, 59, 1)).toBeFocused();
  await page.keyboard.press("PageUp");
  await page.keyboard.press("PageUp");
  await page.keyboard.press("PageUp");
  await page.keyboard.press("PageUp");
  await expect(cell(page, 1, 1)).toBeFocused();
  const [focused, head, name] = await Promise.all([
    cell(page, 1, 1).boundingBox(),
    page.locator("thead th").first().boundingBox(),
    cell(page, 1, 0).boundingBox(),
  ]);
  expect(focused?.y).toBeGreaterThanOrEqual((head?.y ?? 0) + (head?.height ?? 0) - 1);
  expect(focused?.x).toBeGreaterThanOrEqual((name?.x ?? 0) + (name?.width ?? 0) - 1);
  await expect(last(page)).toHaveText("move r1 q0");
});

test("a click or Enter checks a number, and the mark follows only a check", async ({ page }) => {
  await cell(page, 3, 39).click();
  await expect(last(page)).toHaveText("check r3 q38 calculated");
  await expect(cell(page, 3, 39)).toHaveAttribute("aria-current", "true");
  await page.keyboard.press("ArrowRight");
  await expect(last(page)).toHaveText("move r3 q39");
  await expect(page.locator("[aria-current]")).toHaveCount(1);
  await expect(cell(page, 3, 39)).toHaveAttribute("aria-current", "true");
  await page.keyboard.press("Enter");
  await expect(cell(page, 3, 40)).toHaveAttribute("aria-current", "true");
  await cell(page, 5, 36).click();
  await expect(last(page)).toHaveText("check r5 q35 missing");
});

test("copies one cell, a range and the table for a spreadsheet", async ({ page }) => {
  await cell(page, 4, 40).click();
  const shown = (await cell(page, 4, 40).innerText()).replace("\u2212", "-").replaceAll(",", "");
  expect(shown).toMatch(/^-\d{4,}$/u);
  expect(await copy(page)).toBe(shown);

  await cell(page, 6, 38).click({ modifiers: ["Shift"] });
  await expect(page.locator("[aria-selected='true']")).toHaveCount(9);
  expect(await page.evaluate(() => getSelection()?.isCollapsed)).toBe(true);
  const range = (await copy(page)).split("\n").map((line) => line.split("\t"));
  expect(range.map((line) => line.length)).toEqual([3, 3, 3]);
  expect(range[0]?.[2]).toBe(shown);
  expect(range.flat().join("")).not.toMatch(/[,\u2212\u2013]/u);

  await page.keyboard.press("Control+A");
  const all = (await copy(page)).split("\n").map((line) => line.split("\t"));
  expect(all).toHaveLength(61);
  expect(all[0]?.slice(0, 2)).toEqual(["Millions of US dollars, except per share", "Q1 2017 1 Mar 2017"]);
  expect(all[1]?.[0]).toBe("Group 1");
  await page.keyboard.press("ArrowUp");
  await expect(page.locator("[aria-selected='true']")).toHaveCount(0);
});

test("copies the cell that has only the keyboard focus", async ({ page }) => {
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.locator("table [tabindex='0']").focus();
  const shown = (await cell(page, 1, 40).innerText()).replace("\u2212", "-").replaceAll(",", "");
  expect(await copy(page)).toBe(shown);
});

test("no period is cut at any width", async ({ page }) => {
  for (const width of [1440, 1024, 777, 640, 480]) {
    await page.setViewportSize({ width, height: 700 });
    await expect(cell(page, 1, 40)).toBeInViewport({ ratio: 1 });
    await expect
      .poll(() =>
        page.locator("table").evaluate((table: HTMLTableElement) => {
          const row = [...(table.tBodies[0]?.rows[1]?.cells ?? [])].map((one) => one.getBoundingClientRect());
          const edge = row[0]?.right ?? 0;
          return row.slice(1).filter((one) => one.left < edge - 1 && one.right > edge + 1).length;
        }),
      )
      .toBe(0);
  }
});

test("the header and the labels stay in place, and the edges tell that there is more", async ({ page }) => {
  const head = page.locator("thead th").last();
  const label = cell(page, 9, 0);
  const place = await Promise.all([head.boundingBox(), label.boundingBox()]);
  await page.locator("table").evaluate((table) => table.parentElement?.scrollBy(-500, 100));
  await expect(page.locator("div.pointer-events-none")).toHaveCount(3);
  const moved = await Promise.all([head.boundingBox(), label.boundingBox()]);
  expect(moved[0]?.y).toBe(place[0]?.y);
  expect(moved[1]?.x).toBe(place[1]?.x);
});

test("a marked number stays visible when the table gets narrow", async ({ page }) => {
  await cell(page, 2, 36).click();
  await page.setViewportSize({ width: 480, height: 560 });
  await expect(cell(page, 2, 36)).toBeInViewport({ ratio: 1 });
  // The width of a column depends on how the system draws the font. The labels are at most half a column wider than their share.
  const [labels, column] = await Promise.all([
    cell(page, 8, 0).boundingBox(),
    cell(page, 8, 36).boundingBox(),
  ]);
  expect(labels?.width).toBeLessThanOrEqual(480 * 0.45 + (column?.width ?? 0) / 2);
});

test("a key moves the focus in a large table without a delay that a person sees", async ({ page }) => {
  await cell(page, 1, 40).click();
  const time = await page.evaluate(async () => {
    const start = performance.now();
    for (let step = 0; step < 30; step += 1) {
      document.activeElement?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true }),
      );
      await new Promise(requestAnimationFrame);
    }
    return (performance.now() - start) / 30;
  });
  expect(time).toBeLessThan(100);
});

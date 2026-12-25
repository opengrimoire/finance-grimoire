import { expect, type Page, test } from "@playwright/test";
import findProblems from "./axe";
import { choose, enlargeText } from "./company";
import { openRatios, ratioCell, ratioCells } from "./ratios";
import { openValuation, typePrice } from "./valuation";

const panel = (page: Page) => page.getByRole("complementary", { name: "Source" });

test("the ratios stand below the question that they answer", async ({ page }) => {
  await openRatios(page, "Netflix");
  await expect(page.getByRole("rowheader", { name: "Can it pay its bills? Liquidity" })).toBeVisible();
  await expect(ratioCell(page, "return_on_equity")).toHaveText("53.5%");
  await expect(page.getByText("use the 12 months that end with the quarter")).toBeVisible();
  expect(await findProblems(page)).toEqual([]);
  await choose(page, "Periods", "Years");
  await expect(ratioCell(page, "return_on_equity")).toHaveText("42.8%");
  await expect(page.getByText("use the 12 months that end with the quarter")).toBeHidden();
});

test("a ratio leads to its inputs, to their average and to a filing", async ({ page }) => {
  await openRatios(page, "Netflix");
  await ratioCell(page, "return_on_equity").click();
  await panel(page)
    .getByRole("button", { name: /27,620,144,000/u })
    .click();
  await expect(panel(page).getByText("Equity of the parent company, average")).toBeVisible();
  expect(await findProblems(page)).toEqual([]);
  await panel(page)
    .getByRole("button", { name: /29,286,253,000/u })
    .click();
  await expect(panel(page).locator("iframe")).toBeVisible();
});

test("a company without inventories has no days of inventory", async ({ page }) => {
  await openRatios(page, "Netflix");
  await expect(ratioCell(page, "days_of_inventory")).toContainText("n/a");
  await ratioCell(page, "days_of_inventory").click();
  await expect(panel(page).getByText("The company does not have this kind of item.")).toBeVisible();
});

test("negative equity gives no meaning, with the numbers that show it", async ({ page }) => {
  await openRatios(page, "Boeing");
  await expect(ratioCell(page, "debt_to_equity")).toContainText("n/m");
  await ratioCell(page, "debt_to_equity").click();
  await expect(panel(page).getByText("negative or almost zero")).toBeVisible();
  await expect(panel(page).getByText(/17,635,000,000/u)).toBeVisible();
  expect(await findProblems(page)).toEqual([]);
});

test("a past ratio with a price shows the day of the price", async ({ page }) => {
  await openValuation(page, "Netflix");
  await expect(page.getByText("Day of the price")).toBeVisible();
  await expect(page.getByRole("columnheader").last()).toHaveText(/27 Nov 2026\s*Latest price/u);
  await expect(ratioCell(page, "price_to_earnings")).toHaveText("16.94");
  expect(await findProblems(page)).toEqual([]);
  await ratioCell(page, "price_to_earnings").click();
  await panel(page)
    .getByRole("button", { name: /250,198,437,269\.79/u })
    .click();
  await expect(panel(page).getByRole("button", { name: /60\.93/u })).toBeVisible();
});

test("a typed price changes only the last column", async ({ page }) => {
  await openValuation(page, "Netflix");
  await expect(ratioCell(page, "price_to_earnings")).toHaveText("16.94");
  const before = await ratioCells(page, "price_to_earnings").allInnerTexts();
  await ratioCell(page, "price_to_earnings").click();
  await typePrice(page);
  await expect(page.getByRole("columnheader").last()).toHaveText(/23 Dec 2026\s*Typed price/u);
  await expect(ratioCell(page, "price_to_earnings")).toHaveText("34.33");
  const after = await ratioCells(page, "price_to_earnings").allInnerTexts();
  expect(after.slice(0, -1)).toEqual(before.slice(0, -1));
  // The numbers behind the panel are new, so it closes.
  await expect(panel(page)).toBeHidden();
  await ratioCell(page, "price_to_earnings").click();
  await expect(panel(page).getByRole("button", { name: /506,925,932,725\.35/u })).toBeVisible();
});

test("a company without prices has no column for the newest one", async ({ page }) => {
  await openValuation(page, "Apple");
  await expect(page.getByRole("columnheader").last()).toHaveText(/No price/u);
  await expect(page.getByText("Latest price")).toBeHidden();
  await ratioCell(page, "price_to_sales").click();
  await expect(panel(page).getByText("The app has no price for this column.").first()).toBeVisible();
});

test("a question is never cut, also with large text in a narrow window", async ({ page }) => {
  await page.setViewportSize({ width: 640, height: 900 });
  await enlargeText(page);
  await openRatios(page, "Boeing");
  const grid = await page.getByRole("grid").locator("..").boundingBox();
  const question = page.getByRole("rowheader", { name: /How much does profit move/u });
  await question.scrollIntoViewIfNeeded();
  const text = await question.locator("span").first().boundingBox();
  if (!grid || !text) throw new Error("The table is not there");
  expect(text.x + text.width).toBeLessThanOrEqual(grid.x + grid.width);
});

import { expect, type Page, test } from "@playwright/test";
import findProblems from "./axe";
import { enlargeText } from "./company";
import { forecastChart, openForecast } from "./forecast";

const panel = (page: Page) => page.getByRole("complementary", { name: "Source" });
const past = (page: Page) => page.getByRole("table", { name: "Past forecasts" });

test("the result states the errors of the tests, and the page has no problem", async ({ page }) => {
  await openForecast(page);
  await expect(page.getByText("The forecast uses Holt-Winters")).toContainText(
    "In 102 past tests, the method chosen each time missed by 6.6% on average, and “same as last year” missed by 11.9%.",
  );
  const next = page.getByRole("table", { name: "Next quarters" });
  await expect(next.getByRole("row", { name: /^Q1 2027/u })).toContainText("13,050 to 14,620");
  const methods = page.getByRole("table", { name: "Methods in past tests" });
  await expect(methods.getByRole("row", { name: /^Method chosen each time/u })).toContainText("−5.3 points");
  await expect(page.getByRole("main")).not.toContainText(/will be|expected return/iu);
  expect(await findProblems(page)).toEqual([]);
});

test("a forecast explains its method and leads to a filing", async ({ page }) => {
  await openForecast(page);
  await page.getByRole("button", { name: /13,250/u }).click();
  await expect(panel(page).getByText("Q4 2026", { exact: true })).toBeVisible();
  await expect(panel(page).getByText("It uses only filings that were public on 21 Oct 2026.")).toBeVisible();
  await expect(panel(page).getByText("Its width comes from 14 past errors.")).toBeVisible();
  expect(await findProblems(page)).toEqual([]);
  await panel(page)
    .getByRole("button", { name: /12,874,176,000/u })
    .click();
  await expect(panel(page).getByRole("link", { name: "Open at the SEC" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toBeHidden();
  await expect(page.getByRole("button", { name: /13,250/u })).toBeFocused();
});

test("a click in the chart opens the filing of a known quarter", async ({ page }) => {
  await openForecast(page);
  const { width = 0 } = (await forecastChart(page).boundingBox()) ?? {};
  // The oldest quarter is a fourth one, which is calculated. The next one is in a filing.
  await forecastChart(page).hover({ position: { x: width / 15, y: 100 } });
  await expect(page.getByText("Q1 2022").first()).toBeVisible();
  await forecastChart(page).click({ position: { x: width / 15, y: 100 } });
  await expect(panel(page).getByRole("heading", { name: "Revenue" })).toBeVisible();
  await expect(panel(page).getByRole("link", { name: "Open at the SEC" })).toBeVisible();
});

test("the keyboard reads the chart and moves the checked number", async ({ page }) => {
  await openForecast(page);
  const chart = forecastChart(page);
  await chart.focus();
  await expect(chart).toHaveAttribute("aria-valuetext", "Q3 2027, Revenue: 14,390, 13,030 to 15,900");
  await page.keyboard.press("ArrowLeft");
  await expect(chart).toHaveAttribute("aria-valuetext", /^Q2 2027/u);
  await page.keyboard.press("Enter");
  await expect(panel(page).getByText("Q2 2027", { exact: true })).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(panel(page).getByText("Q1 2027", { exact: true })).toBeVisible();
  await page.keyboard.press("Home");
  await expect(chart).toHaveAttribute("aria-valuetext", /^Q4 2021/u);
});

test("the chart shows five years or all quarters", async ({ page }) => {
  await openForecast(page);
  const quarters = page.getByRole("table", { name: "Revenue by quarter" }).getByRole("row");
  await expect(quarters).toHaveCount(25);
  await page.getByRole("radiogroup", { name: "History" }).getByRole("radio", { name: "All" }).click();
  await expect(quarters).toHaveCount(52);
});

test("the past forecasts show what was known on their day", async ({ page }) => {
  await openForecast(page);
  await expect(past(page).getByRole("row")).toHaveCount(30);
  const newest = past(page).getByRole("row", { name: /^Q3 2026/u });
  await expect(newest).toContainText("17 Jul 2026");
  await newest.getByRole("button", { name: /12,760/u }).click();
  await expect(panel(page).getByText("It uses only filings that were public on 17 Jul 2026.")).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await expect(panel(page).getByRole("heading", { name: "Revenue", exact: true })).toBeVisible();
  await expect(panel(page).getByText("12,874,176,000 US dollars")).toBeVisible();
  await page.getByRole("radiogroup", { name: "Quarters ahead" }).getByRole("radio", { name: "All" }).click();
  await expect(panel(page)).toBeHidden();
  await expect(past(page).getByRole("row")).toHaveCount(105);
});

test("a company with too few quarters says why it has no forecast", async ({ page }) => {
  for (const [name, found] of [
    ["Boeing", 13],
    ["Apple", 0],
  ] as const) {
    await openForecast(page, name);
    await expect(
      page.getByText(
        `A forecast needs 20 quarters of revenue without a gap, and the newest filings have ${String(found)}.`,
      ),
    ).toBeVisible();
  }
  expect(await findProblems(page)).toEqual([]);
});

test("the page fits with large text in a small window", async ({ page }) => {
  await enlargeText(page);
  await page.setViewportSize({ width: 800, height: 560 });
  await openForecast(page);
  await expect(forecastChart(page)).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  expect(await findProblems(page)).toEqual([]);
});

import { expect, test } from "@playwright/test";
import { charts, choose, markedNumber, numberCell, openCompany } from "./company";
import { openRatios } from "./ratios";

const inChart = "In the chart";

test("the chart starts with revenue and net income, and a click on a label changes it", async ({ page }) => {
  await openCompany(page);
  const revenue = page.getByRole("rowheader", { name: "Revenue", exact: true });
  await expect(charts(page)).toHaveAccessibleName("Chart of Income statement: Revenue, Net income");
  await expect(revenue).toHaveAccessibleDescription(inChart);
  await revenue.click();
  await expect(charts(page)).toHaveAccessibleName("Chart of Income statement: Net income");
  await expect(revenue).not.toHaveAccessibleDescription(inChart);
  await page.keyboard.press("Space");
  await expect(charts(page)).toHaveAccessibleName("Chart of Income statement: Revenue, Net income");
  await expect(revenue).toBeFocused();
});

test("a row with another unit has its own chart", async ({ page }) => {
  await openCompany(page);
  await page.getByRole("rowheader", { name: "Diluted earnings per share" }).click();
  await expect(charts(page)).toHaveCount(2);
  await expect(charts(page).last()).toHaveAccessibleName(/: Diluted earnings per share$/u);
});

test("the chart has five colors and says when they are used", async ({ page }) => {
  await openCompany(page);
  for (const name of ["Cost of revenue", "Gross profit", "Operating income"])
    await page.getByRole("rowheader", { name, exact: true }).click();
  const message = page.getByRole("status").filter({ hasText: "The chart has space for 5 lines." });
  await expect(message).toHaveCount(0);
  await page.getByRole("rowheader", { name: "Interest expense" }).click();
  await expect(message).toBeVisible();
  await page.getByRole("rowheader", { name: "Gross profit" }).click();
  await expect(message).toHaveCount(0);
});

test("a chart without a chosen row says how to choose one", async ({ page }) => {
  await openCompany(page);
  for (const name of ["Revenue", "Net income"])
    await page.getByRole("rowheader", { name, exact: true }).click();
  await expect(charts(page)).toHaveCount(0);
  await expect(page.getByText("Click the name of a line in the table")).toBeVisible();
  await page.getByRole("rowheader", { name: "Income from discontinued operations" }).click();
  await expect(page.getByText("Without numbers in these periods")).toBeVisible();
});

test("the keyboard checks a number of the chart in the same way as in the table", async ({ page }) => {
  await openCompany(page);
  await charts(page).focus();
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("complementary", { name: "Source" })).toContainText(
    "15,956,000,000 US dollars",
  );
  await expect(markedNumber(page)).toHaveText("15,956");
  await page.keyboard.press("Escape");
  await expect(charts(page)).toBeFocused();
});

test("the closed chart stays closed for every table and the next start", async ({ page }) => {
  await openCompany(page);
  await page.getByRole("button", { name: "Hide chart" }).click();
  await expect(charts(page)).toHaveCount(0);
  await page.getByRole("rowheader", { name: "Gross profit" }).click();
  await openRatios(page, "Boeing");
  await expect(charts(page)).toHaveCount(0);
  await page.getByRole("button", { name: "Show chart" }).click();
  await expect(charts(page)).toHaveAccessibleName("Chart of Ratios: Net margin, Return on assets");
});

test("the chosen rows stay with another statement and another kind of periods", async ({ page }) => {
  await openCompany(page);
  await page.getByRole("rowheader", { name: "Net income", exact: true }).click();
  await choose(page, "Statement", "Balance sheet");
  await expect(charts(page)).toHaveAccessibleName("Chart of Balance sheet: Total assets, Total equity");
  await choose(page, "Statement", "Income statement");
  await choose(page, "Periods", "Years");
  await expect(numberCell(page, "62,286")).toBeVisible();
  await expect(charts(page)).toHaveAccessibleName("Chart of Income statement: Revenue");
});

test("a click on a label keeps the table at its newest period", async ({ page }) => {
  await openCompany(page);
  const newest = page.getByRole("columnheader").last();
  await expect(newest).toBeInViewport({ ratio: 1 });
  // The pointer of a person does not scroll before it clicks, but a click of the test tool does.
  const label = await page.getByRole("rowheader", { name: "Gross profit" }).boundingBox();
  if (!label) throw new Error("The label is not on the page");
  await page.mouse.click(label.x + 20, label.y + label.height / 2);
  await expect(charts(page)).toHaveAccessibleName(/, Gross profit$/u);
  await expect(newest).toBeInViewport({ ratio: 1 });
});

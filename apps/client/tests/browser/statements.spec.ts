import { expect, test } from "@playwright/test";
import { choose, markedNumber, numberCell, openCompany } from "./company";

test("a company opens at its newest quarter, with the same lines as every other one", async ({ page }) => {
  await openCompany(page);
  await expect(page.getByRole("heading", { name: "Boeing" })).toBeVisible();
  await expect(page.getByText("NYSE, year ends in December")).toBeVisible();
  const newest = page.getByRole("columnheader").last();
  await expect(newest).toContainText("30 Sep 2022");
  await expect(newest).toContainText("Q3 2022");
  await expect(newest).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("rowheader", { name: "Revenue", exact: true })).toBeVisible();
  await expect(numberCell(page, "15,956")).toBeVisible();
});

test("the lists choose the statement, the periods and the years", async ({ page }) => {
  await openCompany(page);
  const heads = page.getByRole("columnheader");
  await choose(page, "Number of years", "3 years");
  await choose(page, "Periods", "Years");
  await expect(heads.last()).toContainText("2021");
  await expect(heads).toHaveText([/2019/u, /2020/u, /2021/u]);
  await choose(page, "Statement", "Cash flow");
  await expect(page.getByRole("grid", { name: "Cash flow" })).toBeVisible();
  // The cash flow explains how the income becomes cash.
  await expect(page.getByRole("rowheader").first()).toHaveText("Net income");
  await choose(page, "Periods", "Last 12 months");
  await expect(heads.last()).toContainText("12 months to");
});

test("the choices stay from one company to the next", async ({ page }) => {
  await openCompany(page);
  await choose(page, "Statement", "Balance sheet");
  await page.keyboard.press("Alt+ArrowLeft");
  await page.getByRole("button", { name: "Netflix", exact: true }).click();
  await expect(page.getByRole("grid", { name: "Balance sheet" })).toBeVisible();
  await expect(page.getByRole("rowheader", { name: "Inventories" })).toBeVisible();
  await expect(page.getByRole("gridcell", { name: "Does not apply" }).first()).toBeAttached();
});

test("a number of the table opens its filing, with the words of the company beside the label", async ({
  page,
}) => {
  await openCompany(page);
  await numberCell(page, "15,956").click();
  const source = page.getByRole("complementary", { name: "Source" });
  await expect(source).toContainText("15,956,000,000 US dollars");
  await expect(source.getByRole("heading")).toContainText("Revenue Revenues");
  await expect(markedNumber(page)).toHaveText("15,956");
  await page.keyboard.press("Escape");
  await expect(source).toHaveCount(0);
  await expect(numberCell(page, "15,956")).toBeFocused();
});

test("a number that is missing says why", async ({ page }) => {
  await openCompany(page);
  const line = page.getByRole("row", { name: /^Dividends per share/u });
  await line.getByRole("gridcell", { name: "Missing" }).last().click();
  await expect(page.getByRole("complementary", { name: "Source" })).toContainText(
    "The filing has no number for this line and period.",
  );
});

test("the keys choose a part of the company, and one that does not exist yet stays closed", async ({
  page,
}) => {
  await openCompany(page);
  await page.keyboard.press("Control+Digit4");
  const forecast = page.getByRole("tab", { name: "Forecast" });
  await expect(forecast).toBeFocused();
  await expect(forecast).toHaveAttribute("aria-disabled", "true");
  await expect(page.getByRole("tooltip")).toHaveText("Work in progress");
  await page.keyboard.press("Control+Digit1");
  await expect(page.getByRole("tab", { name: "Statements" })).toBeFocused();
  await expect(page.getByRole("grid")).toBeVisible();
});

test("statements that cannot be read have a way to try again", async ({ page }) => {
  await page.route("**/numbers/ba", (route) => route.abort());
  await page.goto("/");
  await page.getByRole("button", { name: "Boeing", exact: true }).click();
  await expect(page.getByText("The data on this device cannot be read.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Try again" })).toBeVisible();
});

import { expect, type Page, test } from "@playwright/test";
import findProblems from "./axe";
import { charts, openCompany } from "./company";
import { numberOf, openCompareFirst } from "./compare";
import { explanation } from "./explain";
import { openValuation, typePrice } from "./valuation";

/** The company of the fixtures that files with the CNBV. It reports in pesos first and in dollars later. */
const COMPANY = "Cemex";

const panel = (page: Page) => page.getByRole("complementary", { name: "Source" });

test("a statement names each currency, and each period says its own", async ({ page }) => {
  await openCompany(page, COMPANY);
  await expect(page.getByText("Millions of Mexican pesos and US dollars, except per share")).toBeVisible();
  const heads = page.getByRole("columnheader");
  await expect(heads.filter({ hasText: /MXN$/u }).first()).toBeVisible();
  await expect(heads.filter({ hasText: /USD$/u }).last()).toBeVisible();
  await expect(charts(page)).toHaveCount(2);
  await expect(charts(page).first()).toHaveAccessibleName(/^Chart of Income statement in Mexican pesos: /u);
  await expect(charts(page).last()).toHaveAccessibleName(/^Chart of Income statement in US dollars: /u);
  expect(await findProblems(page)).toEqual([]);
});

test("the company says its accounting standard and explains it", async ({ page }) => {
  await openCompany(page, COMPANY);
  await page.getByText("IFRS", { exact: true }).hover();
  await expect(explanation(page)).toContainText("International Financial Reporting Standards");
  expect(await findProblems(page)).toEqual([]);
});

test("the source of a number names the tag, the file and the fact, without a link", async ({ page }) => {
  await openCompany(page, COMPANY);
  await page.getByRole("gridcell").filter({ hasText: /\d/u }).last().click();
  for (const name of ["Tag", "File", "Fact"]) {
    await expect(panel(page).getByRole("term").filter({ hasText: name })).toBeVisible();
  }
  await expect(panel(page).getByText(/\.xbrl$/u)).toBeVisible();
  await expect(panel(page).getByRole("link")).toHaveCount(0);
  await expect(panel(page).locator("iframe")).toHaveCount(0);
  expect(await findProblems(page)).toEqual([]);
});

test("the reports have the names of the CNBV and no page to open", async ({ page }) => {
  await openCompany(page, COMPANY);
  await page.getByRole("tab", { name: "Filings" }).click();
  const list = page.getByRole("table");
  await expect(list.getByText("Fourth quarter report").first()).toBeVisible();
  await expect(list.locator("[data-filing]")).toHaveCount(0);
  await expect(list.getByRole("link")).toHaveCount(0);
  expect(await findProblems(page)).toEqual([]);
});

test("the valuation takes a price for one unit of shares, in the currency of the statements", async ({
  page,
}) => {
  await openValuation(page, COMPANY);
  await expect(page.getByText("The app has no price of this company.")).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Price of CEMEX" })).toHaveAccessibleDescription(
    "For one unit of 3 shares",
  );
  await typePrice(page);
  const price = page.getByRole("button", { name: "Price of CEMEX 123.45" });
  // A CPO of Cemex has three shares, so the price is not for one share.
  await expect(price.locator("xpath=..")).toContainText("US dollars per unit");
  await price.click();
  await expect(panel(page)).toContainText("You typed this price.");
  await page.getByRole("button", { name: /^Market value/u }).click();
  await panel(page)
    .getByRole("button", { name: /^Units/u })
    .click();
  await expect(panel(page)).toContainText("Shares in one unit");
  expect(await findProblems(page)).toEqual([]);
});

test("a comparison says when the accounting rules differ", async ({ page }) => {
  await openCompareFirst(page);
  await numberOf(page, COMPANY, /\d/u).first().waitFor();
  await expect(
    page.getByText(/The accounting rules differ.*US GAAP: Apple, Boeing\. IFRS: Cemex\./u),
  ).toBeVisible();
  expect(await findProblems(page)).toEqual([]);
});

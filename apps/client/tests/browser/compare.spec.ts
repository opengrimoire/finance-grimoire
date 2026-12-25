import { expect, test } from "@playwright/test";
import findProblems from "./axe";
import { charts, choose, markedNumber } from "./company";
import { companyList, numberOf, openCompare, toggleCompanies } from "./compare";

const source = { name: "Source" };

test("companies stand in one table with the real end of each period", async ({ page }) => {
  await openCompare(page);
  await expect(charts(page)).toHaveAccessibleName("Chart of Revenue: Apple, Boeing, Netflix");
  await expect(numberOf(page, "Apple", "478,834")).toContainText("26 Sep 2026");
  await expect(numberOf(page, "Boeing", "62,286")).toContainText("31 Dec 2021");
  await expect(page.getByRole("columnheader").last()).toHaveText(/^Year\s*2026$/u);
  expect(await findProblems(page)).toEqual([]);
});

test("a cell and a point open the same source", async ({ page }) => {
  await openCompare(page);
  const panel = page.getByRole("complementary", source);
  await charts(page).focus();
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await expect(panel).toContainText("478,834,000,000 US dollars");
  await expect(panel).toContainText("Apple");
  await page.keyboard.press("Escape");
  await expect(charts(page)).toBeFocused();

  const cell = numberOf(page, "Boeing", "62,286");
  await cell.click();
  await expect(panel).toContainText("62,286,000,000 US dollars");
  await expect(panel).toContainText("Boeing");
  await expect(markedNumber(page)).toHaveText("62,286");
  await page.keyboard.press("Escape");
  await expect(cell).toBeFocused();
});

test("an index shows its base and its formula", async ({ page }) => {
  await openCompare(page);
  await toggleCompanies(page, "Boeing");
  await page.getByRole("radio", { name: "First period = 100" }).click();
  await expect(
    page.getByText("100 is the number of each company in the first column, year 2024"),
  ).toBeVisible();
  await expect(page.getByRole("columnheader")).toHaveCount(3);
  await expect(numberOf(page, "Apple", /^100\.0/u)).toContainText("28 Sep 2024");
  // 478,834 / 391,035, the revenue of Apple in the fiscal years 2026 and 2024.
  const newest = numberOf(page, "Apple", "26 Sep 2026");
  await expect(newest).toContainText("122.5");
  await newest.click();
  const panel = page.getByRole("complementary", source);
  const formula = panel.getByRole("list", { name: "How it is calculated" });
  await expect(panel.getByRole("heading")).toContainText("Revenue (first period = 100)");
  await expect(formula).toHaveText(
    /478,834,000,000.*divided by.*391,035,000,000.*times.*100.*equals[^0-9]*122\.45/su,
  );
  await formula.getByRole("button").last().click();
  await expect(markedNumber(page)).toHaveText("391,035");
  await page.keyboard.press("Escape");
  await expect(newest).toBeFocused();
  expect(await findProblems(page)).toEqual([]);
});

test("companies without a common period have no index", async ({ page }) => {
  await openCompare(page);
  await page.getByRole("radio", { name: "First period = 100" }).click();
  await expect(
    page.getByText("These companies have no period in which all of them have a number"),
  ).toBeVisible();
  await expect(numberOf(page, "Apple", "478,834")).toBeVisible();
});

test("a company without the item says so", async ({ page }) => {
  await openCompare(page);
  await choose(page, "Table", "Balance sheet");
  await choose(page, "Line", "Inventories");
  await expect(page.getByText("Without this item: Netflix.")).toBeVisible();
  await numberOf(page, "Netflix", "n/a").last().click();
  await expect(page.getByRole("complementary", source)).toContainText("does not have this kind of item");
});

test("the numbers with a price show its day", async ({ page }) => {
  await openCompare(page);
  await choose(page, "Table", "Valuation");
  await expect(page.getByText("Day of the price")).toBeVisible();
  await expect(charts(page)).toHaveAccessibleName(/^Chart of Price to earnings: /u);
  await page.getByRole("combobox", { name: "Periods" }).click();
  await expect(page.getByRole("option")).toHaveCount(2);
});

test("the keyboard adds and removes companies", async ({ page }) => {
  await openCompare(page);
  await companyList(page).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("option", { name: "Apple" })).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("b");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("option", { name: "Boeing" })).toHaveAttribute("aria-selected", "false");
  await expect(charts(page)).toHaveAccessibleName("Chart of Revenue: Apple, Netflix");
  await page.keyboard.press("Escape");
  await expect(companyList(page)).toBeFocused();
  await toggleCompanies(page, "Apple", "Netflix");
  await expect(page.getByText("Choose at least one company.")).toBeVisible();
});

test("the comparison stays while the user is in another part of the app", async ({ page }) => {
  await openCompare(page);
  await toggleCompanies(page, "Netflix");
  await choose(page, "Line", "Net income");
  await page.getByRole("button", { name: "Settings" }).click();
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(charts(page)).toHaveAccessibleName("Chart of Net income: Apple, Boeing");
});

test("a download of another company changes nothing in the comparison", async ({ page }) => {
  await openCompare(page);
  await numberOf(page, "Boeing", "62,286").click();
  const panel = page.getByRole("complementary", source);
  await expect(markedNumber(page)).toHaveText("62,286");
  // The core tells the progress of a download many times, always with the whole list.
  await page.evaluate(async () => {
    for (let report = 0; report < 5; report += 1) {
      dispatchEvent(new Event("companies"));
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
  });
  await expect(panel).toContainText("62,286,000,000 US dollars");
  await expect(markedNumber(page)).toHaveText("62,286");
});

test("a comparison without the numbers of one company is not offered as a file", async ({ page }) => {
  await page.route(/\/numbers\/ba/u, (route) => route.abort());
  await openCompare(page);
  await expect(numberOf(page, "Apple", "478,834")).toBeVisible();
  await expect(numberOf(page, "Boeing", "62,286")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Export", exact: true })).toBeDisabled();
});

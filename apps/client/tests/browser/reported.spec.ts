import { expect, type Page, test } from "@playwright/test";
import companies from "../../fixtures/answers/companies.json" with { type: "json" };
import { ANSWERS } from "../../src/lib/backend/types";
import { enlargeText, choose, markedNumber, numberCell, openCompany } from "./company";
import { putCompanies } from "./list";

const panel = (page: Page) => page.getByRole("complementary", { name: "Source" });
const title = (page: Page, name: string) => page.getByRole("heading", { name, exact: true });

/** Opens a company of the fixtures in its own words. */
async function openWords(page: Page, name: string): Promise<void> {
  await openCompany(page, name);
  await page.getByRole("radio", { name: "As reported" }).click();
}

test("a filing has the title, the lines and the periods of the company", async ({ page }) => {
  await openWords(page, "Boeing");
  await expect(title(page, "Condensed Consolidated Statements Of Operations")).toBeVisible();
  await expect(page.getByRole("combobox", { name: "Filing" })).toContainText("Quarterly report");
  await expect(page.getByRole("columnheader")).toHaveCount(4);
  const products = page.getByRole("row", { name: /^Product /u });
  await expect(products).toHaveCount(2);
  await products.first().getByRole("gridcell", { name: "13,331" }).click();
  await expect(markedNumber(page)).toHaveText("13,331");
  await choose(page, "Statement", "Balance sheet");
  await expect(title(page, "Condensed Consolidated Statements Of Financial Position")).toBeVisible();
  await expect(page.getByRole("columnheader")).toHaveCount(2);
});

test("a number of a filing leads to other filings that give another one", async ({ page }) => {
  await openWords(page, "Apple");
  await choose(page, "Statement", "Cash flow");
  await page.getByRole("combobox", { name: "Filing" }).click();
  await page.getByRole("option", { name: /^Annual report, .*2017/u }).click();
  await page.getByRole("gridcell", { name: /^63,598/u }).click();
  await expect(panel(page)).toContainText("Other filings give another number:");
  await panel(page).getByRole("listitem").getByRole("button").click();
  await expect(markedNumber(page)).toHaveText("64,225");
});

test("a split does not make another number", async ({ page }) => {
  await openWords(page, "Netflix");
  await page.getByRole("combobox", { name: "Filing" }).click();
  await page.getByRole("option", { name: /^Annual report, .*2024/u }).click();
  await page
    .getByRole("gridcell", { name: /^19\.83/u })
    .first()
    .click();
  await expect(markedNumber(page)).toHaveText("19.83");
  await expect(panel(page)).not.toContainText("Other filings give another number:");
});

test("a filing without a statement says so, and the choice of the filing stays", async ({ page }) => {
  await page.route("**/numbers/nflx", async (route) => {
    const answer = await route.fetch();
    const numbers = (await answer.json()) as { reported: Record<string, Record<string, unknown>> };
    delete numbers.reported["0001065280-26-000212"]?.["cash_flow"];
    await route.fulfill({ response: answer, json: numbers });
  });
  await openWords(page, "Netflix");
  const filing = page.getByRole("combobox", { name: "Filing" });
  await filing.click();
  await page
    .getByRole("option", { name: /^Quarterly report, .*Jun/u })
    .first()
    .click();
  await choose(page, "Statement", "Cash flow");
  await expect(page.getByText("This filing does not have this statement.")).toBeVisible();
  await choose(page, "Statement", "Balance sheet");
  await expect(title(page, "Consolidated Balance Sheets")).toBeVisible();
  await expect(filing).toContainText("Jun");
});

test("new files of the company close the number that came from the old ones", async ({ page }) => {
  await openWords(page, "Boeing");
  await numberCell(page, "15,956").click();
  await expect(markedNumber(page)).toHaveText("15,956");
  await putCompanies(
    page,
    ANSWERS.companies(companies, "companies").map((company) =>
      company.id === "ba" ? { ...company, used: company.used + 1 } : company,
    ),
  );
  await expect(panel(page)).toHaveCount(0);
  await expect(numberCell(page, "15,956")).toBeVisible();
});

test("with large text in a small window, a number and the list of filings stay in reach", async ({
  page,
}) => {
  await page.setViewportSize({ width: 640, height: 560 });
  await enlargeText(page);
  await openWords(page, "Apple");
  await numberCell(page, "478,834").click();
  await expect(markedNumber(page)).toHaveText("478,834");
  await page.keyboard.press("Escape");
  await expect(panel(page)).toBeHidden();
  await page.getByRole("tab", { name: "Filings" }).click();
  await page
    .getByRole("button", { name: /^Annual report/u })
    .last()
    .click();
  const filing = page.locator("iframe");
  await filing.scrollIntoViewIfNeeded();
  await expect(filing).toBeInViewport({ ratio: 0.9 });
  expect((await filing.boundingBox())?.height).toBeGreaterThan(400);
});

test("in a usual window, only the table and the list scroll, not the page around them", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await openCompany(page);
  const left = () =>
    page
      .getByRole("tabpanel")
      .evaluate(({ parentElement: page }) => (page?.scrollHeight ?? 0) - (page?.clientHeight ?? 0));
  expect(await left()).toBe(0);
  // The smallest window has space for the table only.
  await page.setViewportSize({ width: 800, height: 560 });
  await page.getByRole("button", { name: "Hide chart" }).click();
  expect(await left()).toBe(0);
  await openWords(page, "Apple");
  expect(await left()).toBe(0);
  await page.getByRole("tab", { name: "Filings" }).click();
  await expect(page.getByRole("table")).toBeVisible();
  expect(await left()).toBe(0);
});

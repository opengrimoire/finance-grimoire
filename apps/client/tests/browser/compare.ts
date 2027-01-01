import type { Locator, Page } from "@playwright/test";

/** The list of the companies to compare. */
export const companyList = (page: Page): Locator =>
  page.getByRole("combobox", { name: /^(Companies|Empresas) \(/u });

/** The company of the fixtures that follows other accounting rules and changed its currency. It is among the first three. */
const OTHER_RULES = "Cemex";
/** The company of the fixtures that is not among the first three. */
const FOURTH = "Netflix";

/** Opens the comparison. It starts with the first three companies of the fixtures: Apple, Boeing and Cemex. */
export async function openCompareFirst(page: Page): Promise<void> {
  await page.goto("/");
  const entry = page.getByRole("button", { name: /^(Compare|Comparar)$/u });
  // Below 900 px, the areas are in a menu.
  const menu = page.getByRole("button", { name: /^(Menu|Menú)$/u });
  await entry.or(menu).first().waitFor();
  if (!(await entry.isVisible())) await menu.click();
  await entry.click();
  await page.getByRole("grid").waitFor();
}

/** Opens the comparison with the companies of one country and one currency: Apple, Boeing and Netflix. */
export async function openCompare(page: Page): Promise<void> {
  await openCompareFirst(page);
  await toggleCompanies(page, OTHER_RULES, FOURTH);
  await page.getByRole("rowheader", { name: FOURTH }).waitFor();
}

/** Adds companies to the comparison, or removes the ones that are in it. */
export async function toggleCompanies(page: Page, ...names: readonly string[]): Promise<void> {
  await companyList(page).click();
  for (const name of names) await page.getByRole("option", { name, exact: true }).click();
  await page.keyboard.press("Escape");
}

/** Finds a number by the name of its company and a part of its text. */
export const numberOf = (page: Page, company: string, text: string | RegExp): Locator =>
  page
    .getByRole("row")
    .filter({ has: page.getByRole("rowheader", { name: company }) })
    .getByRole("gridcell")
    .filter({ hasText: text });

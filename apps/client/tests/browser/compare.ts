import { expect, type Locator, type Page } from "@playwright/test";

/** The list of the companies to compare. */
export const companyList = (page: Page): Locator =>
  page.getByRole("combobox", { name: /^(Companies|Empresas) \(/u });

/** The companies of the fixtures with one country and one currency. */
const SAME_RULES = ["Apple", "Boeing", "Netflix"];

/**
 * Opens the comparison. A page that opened no company starts with the first three of the fixtures: Apple, Boeing
 * and Cemex.
 */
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
  await chooseCompanies(page, SAME_RULES);
}

/**
 * Leaves exactly these companies in the comparison. The comparison starts with the companies that the user opened
 * last, so a test that opened a company before does not know the start.
 */
async function chooseCompanies(page: Page, wanted: readonly string[]): Promise<void> {
  await companyList(page).click();
  const options = page.getByRole("option");
  await options.first().waitFor();
  const chosen = (await page.getByRole("option", { selected: true }).allInnerTexts()).map((name) =>
    name.trim(),
  );
  const added = wanted.filter((name) => !chosen.includes(name));
  const removed = chosen.filter((name) => !wanted.includes(name));
  // It removes before it adds, so the list is never full.
  for (const name of [...removed, ...added]) await page.getByRole("option", { name, exact: true }).click();
  await expect(page.getByRole("option", { selected: true })).toHaveCount(wanted.length);
  for (const name of wanted)
    await expect(page.getByRole("option", { name, exact: true })).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Escape");
  // A company whose numbers cannot be read has no row, so only the changes say that the table followed.
  for (const name of added) await page.getByRole("rowheader", { name }).waitFor();
  for (const name of removed) await page.getByRole("rowheader", { name }).waitFor({ state: "detached" });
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

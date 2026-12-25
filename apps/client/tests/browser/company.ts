import type { Locator, Page } from "@playwright/test";

/** Opens a company of the fixtures at its newest quarters. */
export async function openCompany(page: Page, name = "Boeing"): Promise<void> {
  await page.goto("/");
  await page.getByRole("button", { name, exact: true }).click();
  await page.getByRole("grid").waitFor();
}

/** Opens Apple at the income statement of its newest annual report, in the words of the company. */
export async function openReported(page: Page): Promise<void> {
  await openCompany(page, "Apple");
  await page.getByRole("radio", { name: /As reported|Como se reportó/u }).click();
  await numberCell(page, "478,834").waitFor();
}

/** Chooses an option of a list. */
export async function choose(page: Page, list: string, option: string): Promise<void> {
  await page.getByRole("combobox", { name: list }).click();
  await page.getByRole("option", { name: option, exact: true }).click();
}

/** Shows another annual report of the company. `period` is its last day, as the interface writes it. */
export async function chooseFiling(page: Page, period: string): Promise<void> {
  await page.getByRole("combobox", { name: /Filing|Reporte/u }).click();
  await page.getByRole("option", { name: period }).click();
}

/** Finds a number of the table. */
export function numberCell(page: Page, value: string): Locator {
  return page.getByRole("gridcell", { name: value, exact: true }).first();
}

/** Finds what the page of a filing marks. */
export function markedNumber(page: Page): Locator {
  return page.locator("iframe").contentFrame().locator(":target");
}

/** Opens the list of the filings of a company. */
export async function openFilings(page: Page, name: string): Promise<void> {
  await openCompany(page, name);
  await page.getByRole("tab", { name: /Filings|Reportes/u }).click();
  await page.locator("[data-filing]").first().waitFor();
}

/** Doubles the size of text, as the settings of a system can do. Call it before the page opens. */
export async function enlargeText(page: Page): Promise<void> {
  await page.addInitScript(() => {
    // This event comes before the app starts.
    document.addEventListener("readystatechange", () => (document.documentElement.style.fontSize = "200%"));
  });
}

/** The charts above the table, one for each unit. */
export const charts = (page: Page): Locator => page.getByRole("slider", { name: /^(Chart of|Gráfica de) /u });

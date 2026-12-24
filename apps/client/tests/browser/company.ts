import type { Locator, Page } from "@playwright/test";

/** Opens the only company of the fixtures at its income statement. */
export async function openCompany(page: Page): Promise<void> {
  await page.goto("/");
  await page.getByRole("button", { name: "Apple", exact: true }).click();
  await page.getByRole("grid").waitFor();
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

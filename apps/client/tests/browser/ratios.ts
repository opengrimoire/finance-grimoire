import type { Locator, Page } from "@playwright/test";
import { en } from "../../src/lib/texts/en";
import { es } from "../../src/lib/texts/es";
import { openCompany } from "./company";

/** Opens the ratios of a company at its newest quarters. */
export async function openRatios(page: Page, name: string): Promise<void> {
  await openCompany(page, name);
  await page.getByRole("tab", { name: /^(Ratios|Razones)/u }).click();
  await page.getByRole("grid", { name: /^(Ratios|Razones)/u }).waitFor();
}

/** Finds the cells of a ratio in both languages. */
export function ratioCells(page: Page, ratio: string): Locator {
  const header = [en.ratios[ratio], es.ratios[ratio]]
    .filter((label) => label !== undefined)
    .map((label) => page.getByRole("rowheader", { name: label, exact: true }))
    .reduce((one, other) => one.or(other));
  return page.getByRole("row").filter({ has: header }).getByRole("gridcell");
}

/** Finds the newest cell of a ratio. */
export const ratioCell = (page: Page, ratio: string): Locator => ratioCells(page, ratio).last();

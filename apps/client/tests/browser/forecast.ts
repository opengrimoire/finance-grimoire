import type { Locator, Page } from "@playwright/test";
import { openCompany } from "./company";

/** Opens the forecast of a company. */
export async function openForecast(page: Page, name = "Netflix"): Promise<void> {
  await openCompany(page, name);
  await page.getByRole("tab", { name: /^(Forecast|Pronóstico)/u }).click();
}

/** Finds the chart with the known quarters and the forecast. */
export const forecastChart = (page: Page): Locator => page.getByRole("slider");

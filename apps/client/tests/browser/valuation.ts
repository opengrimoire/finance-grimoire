import type { Page } from "@playwright/test";
import { openCompany } from "./company";

/** The only price that the core of the tests accepts, as the interface writes it. */
export const TYPED_PRICE = { day: "23 Dec 2026", value: "123.45" } as const;

/** Opens the valuation of a company on a fixed day, because the days of the form depend on it. */
export async function openValuation(page: Page, name: string): Promise<void> {
  await page.clock.setFixedTime(new Date(2026, 11, 24, 12));
  await openCompany(page, name);
  await page.getByRole("tab", { name: /Valuation|Valuación/u }).click();
  await page.getByRole("textbox").waitFor();
}

/** Uses the price that the core of the tests accepts. */
export async function typePrice(page: Page): Promise<void> {
  await page.getByRole("combobox", { name: /^(Day|Día)( |$)/u }).click();
  await page.getByRole("option", { name: TYPED_PRICE.day.slice(0, 2) }).click();
  await page.getByRole("textbox").fill(TYPED_PRICE.value);
  await page.getByRole("textbox").press("Enter");
  await page.getByRole("columnheader", { name: /(Typed price|Precio escrito)$/u }).waitFor();
  await page.getByRole("button", { name: /123\.45/u }).waitFor();
}

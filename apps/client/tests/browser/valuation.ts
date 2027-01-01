import type { Page } from "@playwright/test";
import { openCompany } from "./company";

/** The only price that the core of the tests accepts, as the interface writes it. */
export const TYPED_PRICE = { day: "23 Dec 2026", value: "123.45" } as const;

/** What the valuation says for a company without prices. */
const NO_PRICE =
  /^(The app has no price of this company\.|La aplicación no tiene un precio de esta empresa\.)$/u;

/**
 * Opens the valuation of a company on a fixed day, because the days of the form depend on it. A company whose
 * classes take no prices has no form.
 */
export async function openValuation(page: Page, name: string): Promise<void> {
  await page.clock.setFixedTime(new Date(2026, 11, 24, 12));
  await openCompany(page, name);
  await page.getByRole("tab", { name: /Valuation|Valuación/u }).click();
  await page.getByRole("textbox").or(page.getByText(NO_PRICE)).first().waitFor();
}

/** Uses the price that the core of the tests accepts. */
export async function typePrice(page: Page): Promise<void> {
  await page.getByRole("combobox", { name: /^(Day|Día)( |$)/u }).click();
  // The newest days come first, and a company without prices has the same day of earlier months below.
  await page
    .getByRole("option", { name: TYPED_PRICE.day.slice(0, 2) })
    .first()
    .click();
  await page.getByRole("textbox").fill(TYPED_PRICE.value);
  await page.getByRole("textbox").press("Enter");
  await page.getByRole("columnheader", { name: /(Typed price|Precio escrito)$/u }).waitFor();
  await page.getByRole("button", { name: /123\.45/u }).waitFor();
}

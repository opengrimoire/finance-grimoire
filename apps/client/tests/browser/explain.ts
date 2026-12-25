import type { Locator, Page } from "@playwright/test";
import { en } from "../../src/lib/texts/en";
import { es } from "../../src/lib/texts/es";

/** The explanation that is open now. */
export const explanation = (page: Page): Locator => page.getByRole("tooltip");

/** The label of a line in the table. Its name can also be the start of a longer one. */
export const lineLabel = (page: Page, name: string): Locator =>
  page.getByRole("rowheader", { name, exact: true });

/** Rests the pointer on the words of a line until the app explains it. */
export async function explainLine(page: Page, name: string): Promise<void> {
  await lineLabel(page, name).locator("span").first().hover();
  await explanation(page).waitFor();
}

/** Explains the line of a measure or a ratio in the language of the page. */
export async function explainRow(page: Page, id: string): Promise<void> {
  const language = await page.locator("html").getAttribute("lang");
  const { measures, ratios } = language?.startsWith("es") === true ? es : en;
  const name = ratios[id] ?? measures[id];
  if (name === undefined) throw new Error(`The app has no name for ${id}`);
  await explainLine(page, name);
}

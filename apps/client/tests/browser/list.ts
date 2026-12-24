import type { Page } from "@playwright/test";
import type { CompanyStatus, ListState } from "../../src/lib/backend";

/** Sets what the core answers when the app asks for a new list of data. Call it before the page loads. */
export async function putList(page: Page, state: ListState): Promise<void> {
  await page.addInitScript((text) => {
    if (localStorage.getItem("list") === null) localStorage.setItem("list", text);
  }, JSON.stringify(state));
}

/** Shows these companies, as when their files change. The page must be open. */
export async function putCompanies(page: Page, companies: readonly CompanyStatus[]): Promise<void> {
  await page.evaluate((text) => {
    localStorage.setItem("companies", text);
    dispatchEvent(new Event("companies"));
  }, JSON.stringify(companies));
}

import { expect, type Page, test } from "@playwright/test";
import type { ListState } from "../../src/lib/backend";
import { numberCell } from "./company";
import { putList } from "./list";

const good = { version: 3, expires: "2026-12-01T00:00:00Z", expired: false, revoked: false };
const companies = (page: Page) => page.getByRole("button", { name: "Apple", exact: true });

test("an expired list has a notice, and the data still opens", async ({ page }) => {
  await putList(page, { list: { ...good, expired: true }, problem: "connection" });
  await page.goto("/");
  await expect(page.getByRole("status")).toContainText("1 Dec 2026");
  await companies(page).click();
  await expect(numberCell(page, "478,834")).toBeVisible();
});

test("a device without a network is quiet when its list is good", async ({ page }) => {
  await putList(page, { list: good, problem: "connection" });
  await page.goto("/");
  await expect(companies(page)).toBeVisible();
  await expect(page.getByRole("status")).toHaveCount(0);
});

test("another try takes the notice away", async ({ page }) => {
  await putList(page, { list: null, problem: "connection" });
  await page.goto("/");
  const retry = page.getByRole("button", { name: "Try again", exact: true });
  await expect(retry).toBeVisible();
  const answer: ListState = { list: good, problem: null };
  await page.evaluate((text) => {
    localStorage.setItem("list", text);
  }, JSON.stringify(answer));
  await retry.click();
  await expect(page.getByRole("status")).toHaveCount(0);
});

import { expect, type Page, test } from "@playwright/test";
import type { ListState } from "../../src/lib/backend";
import { putList } from "./list";

const good = { version: 3, expires: "2026-12-01T00:00:00Z", expired: false, revoked: false };
const companies = (page: Page) => page.getByRole("button", { name: "Apple", exact: true });

test("an expired list has a notice, and the data still opens", async ({ page }) => {
  await putList(page, { list: { ...good, expired: true }, problem: "connection" });
  await page.goto("/");
  await expect(page.getByRole("status")).toContainText("1 Dec 2026");
  await companies(page).click();
  await expect(page.getByRole("grid", { name: "Income statement" })).toBeVisible();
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

test("the first list arrives by itself when the server answers", async ({ page }) => {
  await putList(page, { list: null, problem: "connection" });
  await page.goto("/");
  const notice = page.getByRole("status");
  await expect(notice).toContainText("cannot reach the server");
  await page.evaluate(
    (text) => {
      localStorage.setItem("list", text);
    },
    JSON.stringify({ list: good, problem: null } satisfies ListState),
  );
  // Longer than the pause between two tries.
  await expect(notice).toHaveCount(0, { timeout: 10_000 });
});

test("another try that fails at once can still be seen", async ({ page }) => {
  await putList(page, { list: null, problem: "connection" });
  await page.goto("/");
  const retry = page.getByRole("button", { name: "Try again", exact: true });
  await retry.click();
  await expect(retry).toHaveAttribute("aria-busy", "true");
  await expect(retry).not.toHaveAttribute("aria-busy", "true");
});

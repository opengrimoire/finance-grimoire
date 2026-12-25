import { expect, type Page, test } from "@playwright/test";
import { putCompanies } from "./list";
import type { CompanyStatus } from "../../src/lib/backend";

const SIZE = 5_300_000;

/** Opens the app and waits until it listens to the core. */
async function openApp(page: Page): Promise<void> {
  await page.goto("/");
  await page.getByRole("table", { name: "Companies" }).waitFor();
}

const nvidia = (change: Partial<CompanyStatus> = {}): CompanyStatus => ({
  id: "nvda",
  ready: false,
  profile: null,
  size: SIZE,
  done: 0,
  used: 0,
  revision: "",
  step: { name: "idle" },
  ...change,
});

/** The name of the company, which opens or downloads it. */
const opener = (page: Page) => page.getByRole("button", { name: "NVDA", exact: true });

test("a company downloads in its row and opens when it is complete", async ({ page }) => {
  await openApp(page);
  await putCompanies(page, [nvidia()]);
  await expect(opener(page)).toHaveAccessibleDescription("Download, 5.3 MB");
  await opener(page).click();
  await expect(opener(page)).toBeFocused();
  await expect(opener(page)).toHaveAccessibleDescription("Waiting");
  await putCompanies(page, [nvidia({ done: 2_100_000, step: { name: "downloading" } })]);
  await expect(opener(page)).toHaveAccessibleDescription("2.1 MB of 5.3 MB");
  await expect(page.getByRole("progressbar", { name: "NVDA" })).toHaveAttribute("aria-valuenow", "2100000");
  await putCompanies(page, [nvidia({ ready: true, size: 0 })]);
  await expect(page.getByRole("progressbar")).toHaveCount(0);
  await opener(page).click();
  await expect(page.getByRole("heading", { name: "NVDA" })).toBeVisible();
});

test("a cancelled download can start again, and the keyboard keeps its place", async ({ page }) => {
  await openApp(page);
  await putCompanies(page, [nvidia({ done: 1, step: { name: "downloading" } })]);
  await page.getByRole("button", { name: "Cancel, NVDA" }).click();
  await expect(opener(page)).toBeFocused();
  await expect(opener(page)).toHaveAccessibleDescription("Download, 5.3 MB");
});

test("a failed download says why, and goes on only when another try can help", async ({ page }) => {
  await openApp(page);
  await putCompanies(page, [nvidia({ step: { name: "failed", problem: "newer_app" } })]);
  const row = page.getByRole("row").filter({ hasText: "NVDA" });
  await expect(row).toContainText("newer version of the app");
  await expect(row.getByRole("button", { name: "Try again, NVDA" })).toHaveCount(0);
  await row.getByRole("button", { name: "Cancel, NVDA" }).click();
  await expect(opener(page)).toBeFocused();
  await expect(opener(page)).toHaveAccessibleDescription("Download, 5.3 MB");
  await putCompanies(page, [nvidia({ step: { name: "failed", problem: "connection" } })]);
  await expect(row).toContainText("cannot reach the server");
  await row.getByRole("button", { name: "Try again, NVDA" }).click();
  await expect(opener(page)).toBeFocused();
  await expect(opener(page)).toHaveAccessibleDescription("Waiting");
});

test("an old company still opens, and offers its update beside it", async ({ page }) => {
  await openApp(page);
  await putCompanies(page, [nvidia({ ready: true, size: 1_200_000 })]);
  await page.getByRole("button", { name: "Update, 1.2 MB, NVDA" }).click();
  await expect(opener(page)).toHaveAccessibleDescription("Waiting");
  await opener(page).click();
  await expect(page.getByRole("heading", { name: "NVDA" })).toBeVisible();
});

test("a company whose files go away says so on its page, and downloads them again there", async ({
  page,
}) => {
  await openApp(page);
  await putCompanies(page, [nvidia({ ready: true, size: 0 })]);
  await opener(page).click();
  const content = page.getByRole("tabpanel");
  await putCompanies(page, [nvidia({ step: { name: "failed", problem: "damaged" } })]);
  await expect(content).toContainText("damaged on this device");
  await content.getByRole("button", { name: "Try again" }).click();
  await expect(content).toBeFocused();
  await expect(content).toContainText("Waiting");
  await putCompanies(page, [nvidia({ done: 2_100_000, step: { name: "downloading" } })]);
  await expect(content.getByRole("progressbar", { name: "NVDA" })).toBeVisible();
  await content.getByRole("button", { name: "Cancel" }).click();
  await expect(content).toContainText("not on this device");
  await expect(content.getByRole("button", { name: "Download, 5.3 MB" })).toBeVisible();
});

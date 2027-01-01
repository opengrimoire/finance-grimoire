import { expect, test } from "@playwright/test";
import findProblems from "./axe";

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Settings" }).click();
});

test("the settings tell where the data comes from and what the app is", async ({ page }) => {
  const main = page.getByRole("main");
  await expect(main).toContainText("https://opengrimoire.github.io/finance-grimoire-data/");
  await expect(main).toContainText(
    "contacts only opengrimoire.github.io, github.com, and githubusercontent.com.",
  );
  await expect(main).toContainText("Finance Grimoire 0.1.0");
  await expect(main).toContainText("not investment advice");
  await expect(main).toContainText("the SEC in the United States and the CNBV in Mexico");
});

test("the licenses of all parts of the app can be read with the keyboard", async ({ page }) => {
  const licenses = page.getByRole("button", { name: "Licenses" });
  await licenses.focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Licenses" });
  // One part of the interface, its font and one part of the core.
  for (const name of [/^svelte .*MIT$/u, /source-sans-3 .*OFL-1\.1$/u])
    await expect(dialog.getByRole("button", { name })).toBeVisible();
  const reqwest = dialog.getByRole("button", { name: /^reqwest / });
  await reqwest.focus();
  await page.keyboard.press("Enter");
  const text = page.getByRole("dialog", { name: /^reqwest / });
  await expect(text).toContainText("Apache License");
  expect(await findProblems(page)).toEqual([]);
  // The keys of the page wait behind a dialog.
  await page.keyboard.press("/");
  await expect(text).toBeVisible();
  await text.getByRole("button", { name: "Back" }).click();
  await expect(reqwest).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(licenses).toBeFocused();
});

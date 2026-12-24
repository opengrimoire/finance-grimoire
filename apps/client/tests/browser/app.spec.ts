import { expect, test } from "@playwright/test";

test("the interface starts without an error", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  await page.goto("/");
  await expect(page.locator("main")).toBeAttached();
  expect(errors).toEqual([]);
});

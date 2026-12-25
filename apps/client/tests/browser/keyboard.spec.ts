import { expect, test } from "@playwright/test";
import { markedNumber, numberCell } from "./company";

test("the whole path, from the search to the page of a filing, works without a mouse", async ({ page }) => {
  const { keyboard } = page;
  await page.goto("/");
  await expect(page.getByRole("searchbox")).toBeFocused();
  await keyboard.type("app");
  await keyboard.press("Enter");
  await page.getByRole("grid").waitFor();

  await keyboard.press("Control+Digit1");
  await expect(page.getByRole("tab", { name: "Statements" })).toBeFocused();
  await keyboard.press("Tab");
  await expect(page.getByRole("combobox", { name: "Statement" })).toBeFocused();
  // The other lists, and then the words of the company.
  await keyboard.press("Tab");
  await keyboard.press("Tab");
  await keyboard.press("Tab");
  await expect(page.getByRole("radio", { name: "Standard" })).toBeFocused();
  await keyboard.press("ArrowRight");
  await numberCell(page, "478,834").waitFor();

  await keyboard.press("Tab");
  await keyboard.press("Control+End");
  await keyboard.press("Control+Home");
  for (let row = 0; row < 3; row += 1) await keyboard.press("ArrowDown");
  await keyboard.press("End");
  await expect(numberCell(page, "478,834")).toBeFocused();
  await keyboard.press("Enter");
  await expect(markedNumber(page)).toHaveText("478,834");
  await keyboard.press("ArrowLeft");
  await expect(markedNumber(page)).toHaveText("416,161");
  await keyboard.press("Escape");
  await expect(page.getByRole("complementary")).toBeHidden();
  await expect(numberCell(page, "416,161")).toBeFocused();

  await keyboard.press("Control+Digit5");
  await page.locator("[data-filing]").first().waitFor();
  // The names of two columns have an explanation, so the keyboard gets there before the list.
  await keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Period to" })).toBeFocused();
  await keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Filed", exact: true })).toBeFocused();
  await keyboard.press("Tab");
  await keyboard.press("Enter");
  await expect(page.locator("iframe")).toBeVisible();
  await keyboard.press("Alt+ArrowLeft");
  await expect(page.locator("[data-filing]").first()).toBeVisible();
  await keyboard.press("Alt+ArrowLeft");
  await expect(page.getByRole("searchbox")).toBeVisible();
});

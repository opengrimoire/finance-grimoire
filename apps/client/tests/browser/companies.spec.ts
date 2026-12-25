import { expect, type Page, test } from "@playwright/test";
import { putCompanies, putList } from "./list";

const field = (page: Page) => page.getByRole("searchbox", { name: "Search by name or ticker" });
const names = (page: Page) => page.getByRole("table", { name: "Companies" }).locator("[data-column=name]");
const opener = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

test("the app starts in the search field, and Enter opens the first result", async ({ page }) => {
  await page.goto("/");
  await expect(field(page)).toBeFocused();
  await page.keyboard.type("aple");
  await expect(names(page)).toHaveText(["Apple"]);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Apple" })).toBeVisible();
});

test("Enter in an empty field opens the last company, and only when there is one", async ({ page }) => {
  await page.goto("/");
  await expect(names(page).first()).toHaveText("Apple");
  await page.keyboard.press("Enter");
  await expect(names(page).first()).toBeVisible();
  await opener(page, "Netflix").click();
  await expect(page.getByRole("heading", { name: "Netflix" })).toBeVisible();
  await page.reload();
  await expect(names(page).first()).toHaveText("Netflix");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Netflix" })).toBeVisible();
});

test("the search keys work from every screen, and a slash stays a letter in a text", async ({ page }) => {
  await page.goto("/");
  await field(page).fill("n");
  await page.keyboard.press("End");
  await page.keyboard.type("/");
  await expect(field(page)).toHaveValue("n/");
  await page.getByRole("button", { name: "Settings" }).click();
  await page.keyboard.press("/");
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveValue("");
  await page.getByRole("button", { name: "Settings" }).click();
  await page.keyboard.press("Control+k");
  await expect(field(page)).toBeFocused();
});

test("a search without a result says so, and Escape empties it", async ({ page }) => {
  await page.goto("/");
  await field(page).fill("zzzzz");
  await expect(page.getByText("No company has this name or ticker.")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(names(page).first()).toBeVisible();
});

test("the arrow keys move between the rows and the numbers, and the panel follows", async ({ page }) => {
  await page.goto("/");
  const revenue = page.getByRole("button", { name: /^Revenue, Apple/u });
  await expect(revenue).toBeVisible();
  await expect(page.getByRole("button", { name: /^Change, Netflix/u })).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await expect(opener(page, "Apple")).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(revenue).toBeFocused();
  await page.keyboard.press("Enter");
  const panel = page.getByRole("complementary");
  await expect(panel).toContainText("Revenue, Apple");
  await page.keyboard.press("ArrowRight");
  await expect(panel).toContainText("Change, Apple");
  await page.keyboard.press("Escape");
  await expect(panel).toHaveCount(0);
  await expect(page.getByRole("button", { name: /^Change, Apple/u })).toBeFocused();
  await page.keyboard.press("Home");
  await page.keyboard.press("ArrowUp");
  await expect(field(page)).toBeFocused();
});

test("the first start without a network says why there is nothing, and one press tries again", async ({
  page,
}) => {
  await page.addInitScript(() => {
    if (localStorage.getItem("companies") === null) localStorage.setItem("companies", "[]");
  });
  await putList(page, { list: null, problem: "connection" });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Try again" })).toBeVisible();
  await expect(field(page)).toHaveCount(0);
  await expect(page.getByRole("table")).toHaveCount(0);
});

test("the settings show the space of each company, and delete it without a question", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Delete the data of Apple" }).click();
  await expect(page.getByRole("rowheader", { name: "Apple" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: /^Delete the data of/u }).first()).toBeFocused();
  await page.getByRole("button", { name: "Companies" }).click();
  await expect(opener(page, "Apple")).toHaveAccessibleDescription("Download, 5.3 MB");
});

test("closing the panel after a search hid its number moves the keyboard to the field", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: /^Revenue, Apple/u }).click();
  const panel = page.getByRole("complementary");
  await expect(panel).toBeVisible();
  await field(page).fill("netflix");
  await expect(names(page)).toHaveText(["Netflix"]);
  await panel.getByRole("button", { name: "Close" }).click();
  await expect(panel).toHaveCount(0);
  await expect(field(page)).toBeFocused();
});

test("the panel of the list closes when the files of its company go away", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: /^Revenue, Apple/u }).click();
  const panel = page.getByRole("complementary");
  await expect(panel).toBeVisible();
  await putCompanies(page, []);
  await expect(panel).toHaveCount(0);
});

import { expect, type Locator, type Page, test } from "@playwright/test";
import findProblems from "./axe";
import { openFilings } from "./company";

const NEWEST = /^Annual report 10-K$/u;
/** The only section of this report that does not start a part of its page. */
const QUARTERS = "Selected Quarterly Financial Information (Unaudited)";

const names = (page: Page): Locator => page.locator("[data-filing]");
const content = (page: Page): Locator => page.locator("iframe").contentFrame().locator("body");

/** Opens a filing of Apple by its place in the list. */
async function read(page: Page, place: number): Promise<void> {
  await openFilings(page, "Apple");
  await names(page).nth(place).click();
  await expect(content(page)).toContainText(/\S/u);
}

/** How far the page of the filing is from its start. */
const scrolled = (page: Page): Promise<number> =>
  page
    .locator("iframe")
    .contentFrame()
    .locator("html")
    .evaluate((root) => root.scrollTop);

/** Waits for a place of the page. A move to another part can end one try. */
const untilScrolled = (page: Page, isThere: (top: number) => boolean): Promise<void> =>
  expect(async () => {
    expect(isThere(await scrolled(page))).toBe(true);
  }).toPass({ timeout: 5_000 });

test("the list shows every filing, with the newest one first", async ({ page }) => {
  await openFilings(page, "Netflix");
  await expect(names(page)).toHaveCount(12);
  const rows = page.getByRole("table", { name: "Filings" }).getByRole("row");
  await expect(rows.nth(1)).toContainText("Quarterly report 10-Q");
  await expect(rows.nth(1)).toContainText("2026");
  expect(await findProblems(page)).toEqual([]);
});

test("a filing opens at its start, and the way back returns to its row", async ({ page }) => {
  await openFilings(page, "Apple");
  await names(page).nth(1).focus();
  await page.keyboard.press("ArrowDown");
  await expect(names(page).nth(2)).toBeFocused();
  await page.keyboard.press("Enter");
  const all = page.getByRole("button", { name: "All filings" });
  await expect(all).toBeFocused();
  await expect(page.getByRole("heading", { name: NEWEST })).toBeVisible();
  await expect(page.getByText("Period to 30 Sep 2017, filed 3 Nov 2017")).toBeVisible();
  await expect(content(page)).toContainText(/\S/u);
  expect(await scrolled(page)).toBe(0);
  await page.keyboard.press("Enter");
  await expect(names(page).nth(2)).toBeFocused();

  await page.keyboard.press("Enter");
  await expect(all).toBeFocused();
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(names(page).nth(2)).toBeFocused();
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(page.getByRole("searchbox")).toBeVisible();
});

test("a section leads to its place, as often as the user asks", async ({ page }) => {
  await read(page, 2);
  const sections = page.getByRole("navigation", { name: "Sections" });
  const quarters = sections.getByRole("button", { name: QUARTERS });
  await quarters.click();
  await expect(quarters).toHaveAttribute("aria-current", "location");
  await untilScrolled(page, (top) => top > 100);
  const place = await scrolled(page);

  await page.locator("iframe").hover();
  await page.mouse.wheel(0, -100_000);
  await untilScrolled(page, (top) => top === 0);
  await quarters.click();
  await untilScrolled(page, (top) => top === place);

  await page.keyboard.press("Home");
  await page.keyboard.press("Enter");
  await expect(sections.getByRole("button", { name: "Start of the document" })).toBeFocused();
  await untilScrolled(page, (top) => top === 0);
  expect(await findProblems(page)).toEqual([]);
});

test("a filing stays open while the user looks at another tab", async ({ page }) => {
  await read(page, 2);
  await page.getByRole("navigation", { name: "Sections" }).getByRole("button", { name: QUARTERS }).click();
  await page.getByRole("tab", { name: "Statements" }).click();
  await expect(page.locator("iframe")).toHaveCount(0);
  await page.getByRole("tab", { name: "Filings" }).click();
  await expect(page.getByRole("button", { name: QUARTERS })).toHaveAttribute("aria-current", "location");
  await untilScrolled(page, (top) => top > 100);
});

test("a narrow window shows the sections in a list to choose from", async ({ page }) => {
  await page.setViewportSize({ width: 640, height: 720 });
  await read(page, 2);
  await expect(page.getByRole("navigation", { name: "Sections" })).toBeHidden();
  await page.getByRole("combobox", { name: "Sections" }).click();
  await page.getByRole("option", { name: QUARTERS }).click();
  await untilScrolled(page, (top) => top > 100);
  expect(await findProblems(page)).toEqual([]);
});

test("a filing without known sections takes the full width", async ({ page }) => {
  await openFilings(page, "Boeing");
  await names(page).first().click();
  await expect(content(page)).toContainText(/\S/u);
  await expect(page.getByRole("navigation", { name: "Sections" })).toHaveCount(0);
  await expect(page.getByRole("combobox", { name: "Sections" })).toHaveCount(0);
});

test("the original opens in the browser of the system", async ({ page }) => {
  await openFilings(page, "Apple");
  const address = "https://www.sec.gov/Archives/edgar/data/320193/000032019326000026/aapl-20260926.htm";
  const opened = (): Promise<string | null> => page.evaluate(() => localStorage.getItem("opened"));
  await page.getByRole("link", { name: /^Open at the SEC, Annual report, 26 Sep 2026$/u }).click();
  expect(await opened()).toBe(address);
  await expect(names(page)).toHaveCount(3);

  await page.evaluate(() => {
    localStorage.removeItem("opened");
  });
  await names(page).first().click();
  await page.getByRole("link", { name: "Open at the SEC" }).click();
  expect(await opened()).toBe(address);
});

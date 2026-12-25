import { expect, test } from "@playwright/test";
import findProblems from "./axe";
import { markedNumber, numberCell, openReported } from "./company";

const WIDE = { width: 1440, height: 900 };
const NARROW = { width: 640, height: 700 };
const SALES = "478,834";
const MARKER = "rgb(255, 225, 115)";

test.describe("the first start", () => {
  test.use({ locale: "es-MX", colorScheme: "dark" });

  test("follows the language and the theme of the system until the user chooses", async ({ page }) => {
    await page.goto("/");
    const root = page.locator("html");
    await expect(root).toHaveAttribute("lang", "es");
    await expect(root).toHaveAttribute("data-theme", "dark");
    await page.emulateMedia({ colorScheme: "light" });
    await expect(root).toHaveAttribute("data-theme", "light");
    await page.getByRole("button", { name: "Configuración" }).click();
    await page.getByRole("radio", { name: "Oscuro" }).click();
    await page.getByRole("radio", { name: "English" }).click();
    await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
    await page.reload();
    await expect(root).toHaveAttribute("lang", "en");
    await expect(root).toHaveAttribute("data-theme", "dark");
  });
});

test("a planned area keeps its place and only says that it is in progress", async ({ page }) => {
  await page.setViewportSize(WIDE);
  await page.goto("/");
  const planned = page.getByRole("navigation").locator("[aria-disabled=true]");
  await expect(planned).toHaveText([
    "Portfolios",
    "Market",
    "Projects",
    "Economy",
    "Retirement",
    "Chat",
    "Plugins",
  ]);
  // It says that it is disabled, so the click needs force.
  await planned.last().click({ force: true });
  await expect(page.getByRole("tooltip")).toHaveText("Work in progress");
  await expect(page.getByRole("button", { name: "Apple", exact: true })).toBeVisible();
});

test("a number opens its source beside the table, and the keyboard goes on", async ({ page }) => {
  await page.setViewportSize(WIDE);
  await openReported(page);
  const table = page.getByRole("grid");
  const cell = numberCell(page, SALES);
  await cell.click();
  const source = page.getByRole("complementary", { name: "Source" });
  await expect(source).toContainText("478,834,000,000 US dollars");
  await expect(source).toContainText("10-K, filed 3 Nov 2026");
  await expect(page.locator("p[aria-live]")).toHaveText("Net sales, 478,834,000,000 US dollars");
  await expect(markedNumber(page)).toHaveText(SALES);
  await expect(cell).toHaveCSS("background-color", MARKER);
  await expect(cell).toBeFocused();
  // The panel moves the page. It never covers it.
  const [left, right] = [await table.boundingBox(), await source.boundingBox()];
  expect((left?.x ?? 0) + (left?.width ?? 0)).toBeLessThanOrEqual(right?.x ?? 0);

  await page.keyboard.press("ArrowDown");
  const next = page.locator("td[aria-current=true]");
  await expect(next).not.toHaveText(SALES);
  await expect(next).toBeFocused();
  await expect(markedNumber(page)).toHaveText((await next.textContent())?.trim() ?? "none");

  await page.keyboard.press("Escape");
  await expect(source).toHaveCount(0);
  await expect(page.locator("td[aria-current=true]")).toHaveCount(0);
  await expect(page.locator("td:focus")).toHaveCount(1);
  await page.keyboard.press("Enter");
  await expect(source).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(source).toHaveCount(0);
});

test("the panel keeps the width that the user chose", async ({ page }) => {
  await page.setViewportSize(WIDE);
  await openReported(page);
  await numberCell(page, SALES).click();
  const source = page.getByRole("complementary", { name: "Source" });
  await expect(markedNumber(page)).toHaveText(SALES);
  const width = async (): Promise<number> => Math.round((await source.boundingBox())?.width ?? 0);
  // 40% of the window without the navigation and the space at the right edge.
  await expect.poll(width).toBe(503);

  const box = await source.boundingBox();
  if (!box) throw new Error("The panel has no place");
  await page.mouse.move(box.x + 3, 400);
  await page.mouse.down();
  await page.mouse.move(box.x - 150, 420, { steps: 5 });
  await page.mouse.move(box.x + 60, 420, { steps: 5 });
  await page.mouse.move(box.x - 100, 420, { steps: 5 });
  await page.mouse.up();
  const chosen = await width();
  expect(Math.abs(chosen - 603)).toBeLessThan(10);

  await page.reload();
  await openReported(page);
  await numberCell(page, SALES).click();
  await expect.poll(async () => Math.abs((await width()) - chosen)).toBeLessThan(10);
  await page.getByRole("separator").press("End");
  await expect.poll(width).toBe(380);
  await page.getByRole("separator").press("Home");
  // The page keeps 360 px. The app stores the width of the panel in whole percents.
  await expect.poll(width).toBe(Math.round(0.71 * 1258));
  await expect(markedNumber(page)).toBeInViewport();
});

test("without room, the panel covers the page and has a way back", async ({ page }) => {
  await page.setViewportSize(NARROW);
  await openReported(page);
  await numberCell(page, SALES).click();
  const source = page.getByRole("complementary", { name: "Source" });
  const back = page.getByRole("button", { name: "Back to the table" });
  await expect(back).toBeFocused();
  await expect(markedNumber(page)).toBeInViewport();
  await expect.poll(async () => (await source.boundingBox())?.width).toBe(NARROW.width - 12);
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(source).toHaveCount(0);
  await expect(numberCell(page, SALES)).toBeFocused();

  // More room must not lose the number.
  await page.keyboard.press("Enter");
  await expect(back).toBeVisible();
  await page.setViewportSize(WIDE);
  await expect(back).toHaveCount(0);
  await expect(markedNumber(page)).toHaveText(SALES);
  await expect(numberCell(page, SALES)).toHaveCSS("background-color", MARKER);
});

test("the menu does not come back after the window was wide", async ({ page }) => {
  await page.setViewportSize(NARROW);
  await page.goto("/");
  await page.getByRole("button", { name: "Menu" }).click();
  await expect(page.getByRole("button", { name: "Settings" })).toBeVisible();
  await page.setViewportSize(WIDE);
  await expect(page.getByRole("button", { name: "Menu" })).toHaveCount(0);
  await page.setViewportSize(NARROW);
  await expect(page.getByRole("button", { name: "Menu" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Settings" })).toHaveCount(0);
});

test("the lists keep the keyboard while another table is prepared", async ({ page }) => {
  await page.setViewportSize(WIDE);
  await openReported(page);
  const statement = page.getByRole("combobox", { name: "Statement" });
  await statement.press("Enter");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("grid", { name: "Balance sheet" })).toBeVisible();
  await expect(statement).toBeFocused();
});

test("the menu, the way back and the list of keys work without a mouse", async ({ page }) => {
  await page.setViewportSize(NARROW);
  await openReported(page);
  await page.getByRole("button", { name: "Menu" }).press("Enter");
  await page.getByRole("button", { name: "Settings" }).press("Enter");
  await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
  await page.keyboard.press("Alt+ArrowLeft");
  await expect(page.getByRole("grid")).toBeVisible();
  await page.keyboard.press("?");
  const keys = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(keys).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(keys).toHaveCount(0);
});

test("the link opens the original document at the regulator", async ({ page }) => {
  await openReported(page);
  await numberCell(page, SALES).click();
  await page.getByRole("link", { name: "Open at the SEC" }).click();
  const opened = (): Promise<string | null> => page.evaluate(() => localStorage.getItem("opened"));
  await expect
    .poll(opened)
    .toBe("https://www.sec.gov/Archives/edgar/data/320193/000032019326000026/aapl-20260926.htm");
});

for (const colorScheme of ["light", "dark"] as const) {
  for (const size of [WIDE, NARROW]) {
    test(`is accessible, ${colorScheme}, ${String(size.width)}`, async ({ page }) => {
      await page.setViewportSize(size);
      await page.emulateMedia({ colorScheme });
      await openReported(page);
      expect(await findProblems(page)).toEqual([]);
      await numberCell(page, SALES).click();
      await expect(markedNumber(page)).toHaveText(SALES);
      expect(await findProblems(page)).toEqual([]);
      await page.keyboard.press("Escape");
      if (size === NARROW) await page.getByRole("button", { name: "Menu" }).click();
      await page.getByRole("button", { name: "Settings" }).click();
      expect(await findProblems(page)).toEqual([]);
    });
  }
}

test("the title bar has the buttons of the window, also over a dialog", async ({ page }) => {
  await page.setViewportSize(WIDE);
  await page.goto("/");
  const last = (): Promise<string | null> => page.evaluate(() => localStorage.getItem("window"));
  const bar = page.getByRole("banner");
  await expect(bar).toHaveText("Finance Grimoire");
  await bar.getByRole("button", { name: "Maximize window" }).click();
  await bar.getByRole("button", { name: "Restore window" }).click();
  await expect.poll(last).toBe("normal");
  await bar.getByRole("button", { name: "Minimize window" }).click();
  await expect.poll(last).toBe("minimized");

  const opener = page.getByRole("button", { name: "Compare", exact: true });
  await opener.focus();
  await page.keyboard.press("?");
  const dialog = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(dialog).toBeVisible();
  expect(await findProblems(page)).toEqual([]);
  await dialog.getByRole("button", { name: "Close window" }).click();
  await expect.poll(last).toBe("closed");
  // The buttons of the window do not take the focus, so the dialog still returns it.
  await page.keyboard.press("Escape");
  await expect(opener).toBeFocused();
});

test("a narrow window has one bar, with the menu in it", async ({ page }) => {
  await page.setViewportSize(NARROW);
  await page.goto("/");
  const bar = page.getByRole("banner");
  await expect(bar.getByRole("button", { name: "Menu" })).toBeVisible();
  await expect(bar.getByRole("button", { name: "Close window" })).toBeInViewport();
  await expect.poll(async () => (await bar.boundingBox())?.height).toBe(36);
});

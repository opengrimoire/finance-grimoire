import { expect, type Page, test } from "@playwright/test";
import findProblems from "./axe";
import { charts, choose, enlargeText, openCompany } from "./company";
import { explainLine, explanation, lineLabel } from "./explain";
import { openForecast } from "./forecast";
import { openRatios, ratioCell } from "./ratios";

const panel = (page: Page) => page.getByRole("complementary", { name: "Source" });

test("a term says what it is and shows its calculation, and it stays while it is read", async ({ page }) => {
  await openRatios(page, "Boeing");
  await explainLine(page, "Current ratio");
  const note = explanation(page);
  await expect(note).toContainText("How many times the current assets cover");
  await expect(note.getByRole("list", { name: "How it is calculated" })).toContainText(
    "Total current liabilities",
  );
  expect(await findProblems(page)).toEqual([]);
  // The pointer goes to the text and rests there for longer than the time to leave.
  await note.hover();
  await page.waitForTimeout(500);
  await expect(note).toBeVisible();
  await page.mouse.move(700, 5);
  await expect(note).toBeHidden();
});

test("a pointer that only passes over the terms opens nothing", async ({ page }) => {
  await openRatios(page, "Boeing");
  for (const name of ["Current ratio", "Quick ratio", "Cash ratio"]) {
    await lineLabel(page, name).locator("span").first().hover();
  }
  await page.mouse.move(700, 5);
  await page.waitForTimeout(600);
  await expect(explanation(page)).toBeHidden();
});

test("another term has its own numbers", async ({ page }) => {
  await openRatios(page, "Boeing");
  await explainLine(page, "Current ratio");
  await expect(explanation(page)).toContainText("Total current liabilities");
  // It is the next term that the pointer meets, before the first explanation closes.
  await lineLabel(page, "Quick ratio").locator("span").first().hover();
  await expect(explanation(page)).toContainText("short-term investments and receivables cover");
  await expect(explanation(page).getByRole("list")).toContainText(
    "Cash, short-term investments and receivables",
  );
  await expect(explanation(page)).toHaveCount(1);
  // This one is out of sight, so the table scrolls to it.
  await lineLabel(page, "Return on assets").locator("span").first().hover();
  await expect(explanation(page).getByRole("list")).toContainText("Total assets, average");
  await expect(explanation(page)).not.toContainText("Total current liabilities");
});

test("a click on a line belongs to the chart, and opens the explanation when there is none", async ({
  page,
}) => {
  await openCompany(page);
  const line = lineLabel(page, "Gross profit");
  await line.click();
  await page.waitForTimeout(600);
  await expect(explanation(page)).toBeHidden();
  await page.getByRole("button", { name: "Hide chart" }).click();
  await expect(charts(page)).toHaveCount(0);
  await line.click();
  await expect(explanation(page)).toContainText("What is left of the revenue");
  await line.click();
  await expect(explanation(page)).toBeHidden();
});

test("the keyboard gets the explanation of a term, and Escape closes only that", async ({ page }) => {
  await openRatios(page, "Boeing");
  await ratioCell(page, "current_ratio").click();
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press("Home");
  const line = lineLabel(page, "Current ratio");
  await expect(line).toBeFocused();
  // A screen reader has the text at once.
  await expect(line).toHaveAccessibleDescription(/How many times the current assets cover/u);
  await expect(explanation(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(explanation(page)).toBeHidden();
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toBeHidden();
});

test("a pointer that passes over another term keeps the explanation of the keyboard", async ({ page }) => {
  await openRatios(page, "Boeing");
  await ratioCell(page, "current_ratio").click();
  await page.keyboard.press("Escape");
  await page.keyboard.press("Home");
  await expect(explanation(page)).toContainText("How many times the current assets cover");
  await lineLabel(page, "Quick ratio").locator("span").first().hover();
  await page.mouse.move(0, 0);
  // Longer than the time that the pointer has to go from a term to its explanation.
  await page.waitForTimeout(400);
  await expect(explanation(page)).toContainText("How many times the current assets cover");
});

test("a reported line has no calculation", async ({ page }) => {
  await openCompany(page);
  await choose(page, "Periods", "Years");
  await explainLine(page, "Revenue");
  await page.waitForTimeout(300);
  await expect(explanation(page).getByRole("list")).toHaveCount(0);
});

test("the forecast explains its methods, its range and its error", async ({ page }) => {
  await openForecast(page);
  await page.getByRole("button", { name: "Theta", exact: true }).click();
  await expect(explanation(page)).toContainText("adds a part of the long trend");
  await page.getByRole("button", { name: "Range (80%)" }).click();
  await expect(explanation(page)).toContainText("at least 80% of the newest past errors");
});

test("an explanation is complete with large text in a narrow window", async ({ page }) => {
  await page.setViewportSize({ width: 640, height: 900 });
  await enlargeText(page);
  await openRatios(page, "Boeing");
  await explainLine(page, "Current ratio");
  await expect(explanation(page).getByRole("list")).toBeVisible();
  const box = await explanation(page).boundingBox();
  if (!box) throw new Error("The explanation is not there");
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(640);
  expect(box.y + box.height).toBeLessThanOrEqual(900);
});

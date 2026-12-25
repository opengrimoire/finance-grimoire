import { expect, test } from "@playwright/test";
import findProblems from "./axe";
import { choose, openCompany, openFilings } from "./company";
import { openCompare, toggleCompanies } from "./compare";
import { answerDialog, chooseFile, exportButton, readRow, written } from "./export";
import { openForecast } from "./forecast";

test("a file has the table that the page shows", async ({ page }) => {
  await openCompany(page);
  await choose(page, "Periods", "Years");
  await expect(page.getByRole("columnheader", { name: /Q3/u })).toHaveCount(0);
  const { workbook, format, name } = await written(page, "This table as CSV");
  expect(format).toBe("csv");
  expect(name).toMatch(/Boeing, Income statement, Years$/u);
  const rows = workbook.sheets[0]?.rows.map(readRow) ?? [];
  expect(rows[0]?.slice(0, 2)).toEqual(["Line", "Unit"]);
  expect(rows.find(([line]) => line === "Revenue")).toContain("62286000000");
  await expect(page.getByRole("status").filter({ hasText: "Exported" })).toHaveText(/^Exported: .*\.csv/u);
  await expect(exportButton(page)).toBeFocused();
  expect(await findProblems(page)).toEqual([]);

  await page.getByRole("button", { name: "Open the folder" }).click();
  expect(await page.evaluate(() => localStorage.getItem("opened"))).toBe("folder");
});

test("the key opens the list of files, and the arrows choose one", async ({ page }) => {
  await openCompany(page);
  await page.keyboard.press("Control+e");
  await expect(page.getByRole("menuitem", { name: "This table as CSV" })).toBeFocused();
  expect(await findProblems(page)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toBeHidden();
  await expect(exportButton(page)).toBeFocused();
  await page.keyboard.press("Control+e");
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await expect(page.getByText(/^Exported: .*Statements\.xlsx$/u)).toBeVisible();
});

test("a closed dialog says nothing, and a file that was not written says why", async ({ page }) => {
  await openCompany(page);
  await answerDialog(page, "closed");
  await chooseFile(page, "This table as Excel");
  await expect(exportButton(page)).not.toHaveAttribute("aria-disabled");
  await expect(page.getByText("Exported", { exact: false })).toHaveCount(0);
  await answerDialog(page, "failed");
  await chooseFile(page, "This table as Excel");
  await expect(page.getByText(/could not/u)).toBeVisible();
  await answerDialog(page, "saved");
  await chooseFile(page, "This table as Excel");
  await expect(page.getByText(/could not/u)).toBeHidden();
});

test("each part of the page offers its own files", async ({ page }) => {
  const labels = async (): Promise<string[]> => {
    await page.keyboard.press("Control+e");
    await page.getByRole("menuitem").first().waitFor();
    const names = await page.getByRole("menuitem").allInnerTexts();
    await page.keyboard.press("Escape");
    return names;
  };
  const statements = "All statements as Excel";
  await openForecast(page);
  await expect.poll(labels).toHaveLength(4);
  await openFilings(page, "Boeing");
  await expect.poll(labels).toEqual([statements]);
  await page.getByRole("tab", { name: "Ratios" }).click();
  await expect.poll(labels).toHaveLength(3);
  await openCompare(page);
  await expect.poll(labels).toEqual(["This table as CSV", "This table as Excel"]);
});

test("a comparison and a reported statement are files too", async ({ page }) => {
  await openCompare(page);
  await toggleCompanies(page, "Boeing");
  await page.getByRole("radio", { name: "First period = 100" }).click();
  await expect(page.getByText(/100 is the number/u)).toBeVisible();
  const compared = await written(page, "This table as Excel");
  expect(compared.workbook.sheets.map(({ name }) => name)).toEqual(["Compare", "Sources"]);
  await openCompany(page);
  await page.getByRole("radio", { name: "As reported" }).click();
  await expect(page.getByRole("combobox", { name: /Filing/u })).toBeVisible();
  const reported = await written(page, "This table as Excel");
  expect(reported.workbook.sheets[0]?.rows.length).toBeGreaterThan(20);
  expect(reported.name).toContain("10-");
});

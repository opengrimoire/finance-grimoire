import type { Locator, Page } from "@playwright/test";
import type { ExportFile } from "../../src/lib/backend/backend";
import type { SheetRow } from "../../src/lib/export/workbook";

/** The button with the files that a page can write. */
export const exportButton = (page: Page): Locator =>
  page.getByRole("button", { name: /^(Export|Exportar)$/u });

/** Chooses a file of the menu. */
export async function chooseFile(page: Page, name: string | RegExp): Promise<void> {
  await exportButton(page).click();
  await page.getByRole("menuitem", { name, exact: true }).click();
}

/** Says what happens in the dialog that saves a file. */
export async function answerDialog(page: Page, answer: "closed" | "failed" | "saved"): Promise<void> {
  await page.evaluate((wanted) => {
    localStorage.setItem("saving", wanted);
  }, answer);
}

/** Chooses a file of the menu and returns what the app would write. */
export async function written(page: Page, name: string): Promise<ExportFile> {
  await page.evaluate(() => {
    addEventListener("saved", (event) => {
      Reflect.set(globalThis, "savedFile", Reflect.get(event, "detail"));
    });
  });
  await chooseFile(page, name);
  const file = await page.waitForFunction(() => Reflect.get(globalThis, "savedFile") as unknown);
  return (await file.jsonValue()) as ExportFile;
}

/** Returns the words and the numbers of a row. */
export const readRow = ({ cells }: SheetRow): string[] =>
  cells.map((cell) => {
    if (cell.kind === "empty") return "";
    if (cell.kind === "text") return cell.text;
    if (cell.kind === "number") return cell.value;
    return cell.kind === "date" ? cell.day : cell.address;
  });

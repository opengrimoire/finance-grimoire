import type { Page } from "@playwright/test";
import {
  enlargeText,
  charts,
  chooseFiling,
  markedNumber,
  numberCell,
  openCompany,
  openFilings,
  openReported,
} from "./company";
import { numberOf, openCompare, openCompareFirst, toggleCompanies } from "./compare";
import { explainRow, explanation } from "./explain";
import { answerDialog, chooseFile, exportButton } from "./export";
import { forecastChart, openForecast } from "./forecast";
import { putList } from "./list";
import { openRatios, ratioCell } from "./ratios";
import { openValuation, typePrice } from "./valuation";

/** A state of the interface that is worth looking at. */
export interface Screen {
  readonly name: string;
  /** Brings the page from the start screen to this state. */
  readonly open?: (page: Page) => Promise<void>;
}

async function check(page: Page, value: string): Promise<void> {
  await numberCell(page, value).click();
  await markedNumber(page).waitFor();
}

/** Chooses an option by its place, because its name depends on the language. */
async function chooseIn(page: Page, list: number, option: number): Promise<void> {
  await page.getByRole("combobox").nth(list).click();
  await page.getByRole("option").nth(option).click();
}

async function openSettings(page: Page): Promise<void> {
  const menu = page.getByRole("button", { name: /^Men/u });
  if (await menu.isVisible()) await menu.click();
  await page.getByRole("button", { name: /Settings|Configuración/u }).click();
}

export const SCREENS: readonly Screen[] = [
  {
    name: "start",
    open: async (page: Page): Promise<void> => {
      await page.getByRole("button", { name: /^(Change|Variación), Netflix/u }).waitFor();
    },
  },
  {
    name: "list-expired",
    open: async (page: Page): Promise<void> => {
      const list = { version: 3, expires: "2026-12-01T00:00:00Z", expired: true, revoked: false };
      await putList(page, { list, problem: "connection" });
      await page.reload();
      await page.getByRole("status").waitFor();
    },
  },
  {
    name: "first-start-offline",
    open: async (page: Page): Promise<void> => {
      await page.evaluate(() => {
        localStorage.setItem("companies", "[]");
      });
      await putList(page, { list: null, problem: "connection" });
      await page.reload();
      await page.getByRole("status").waitFor();
    },
  },
  {
    name: "search",
    open: async (page: Page): Promise<void> => {
      await page.getByRole("searchbox").fill("ne");
    },
  },
  { name: "statement", open: (page) => openCompany(page) },
  {
    name: "statement-source",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      await check(page, "15,956");
    },
  },
  {
    name: "statement-charts",
    open: async (page: Page): Promise<void> => {
      await openCompany(page, "Netflix");
      for (const row of [2, 10]) await page.getByRole("rowheader").nth(row).dispatchEvent("click");
      await page
        .getByRole("rowheader", { name: /^(Diluted earnings|Utilidad diluida)/u })
        .dispatchEvent("click");
      await charts(page).nth(1).waitFor();
    },
  },
  {
    name: "statement-bars",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      await page.getByRole("rowheader").first().dispatchEvent("click");
      await charts(page).hover();
    },
  },
  {
    name: "statement-twelve-months",
    open: async (page: Page): Promise<void> => {
      await openCompany(page, "Netflix");
      await chooseIn(page, 0, 2);
      await chooseIn(page, 1, 2);
      await numberCell(page, "14,767").waitFor();
    },
  },
  {
    name: "balance-sheet",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      await chooseIn(page, 0, 1);
      await page
        .getByRole("row", { name: /^(Total equity|Capital contable total|Total del capital)/u })
        .waitFor();
    },
  },
  {
    name: "calculated",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      await numberCell(page, "1,027").click();
      await page.locator('[data-step="input-1"]').waitFor();
    },
  },
  {
    name: "calculated-notes",
    open: async (page: Page): Promise<void> => {
      await openCompany(page, "Netflix");
      await chooseIn(page, 0, 2);
      await page
        .getByRole("row", { name: /^(Other operating|Otros flujos de op)/u })
        .getByRole("gridcell")
        .last()
        .click();
      await page.locator('[data-step="input-1"]').waitFor();
    },
  },
  {
    name: "versions",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      const row = page.getByRole("row", { name: /^(Basic average|Promedio de acciones, b)/u });
      await row
        .getByRole("gridcell", { name: /with other versions|con otras versiones/u })
        .first()
        .click();
      await markedNumber(page).waitFor();
    },
  },
  { name: "reported", open: openReported },
  {
    name: "reported-quarters",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      await page.getByRole("radio", { name: /As reported|Como se reportó/u }).click();
      await numberCell(page, "15,956").waitFor();
    },
  },
  {
    name: "source",
    open: async (page: Page): Promise<void> => {
      await openReported(page);
      await check(page, "478,834");
    },
  },
  {
    name: "source-matched",
    open: async (page: Page): Promise<void> => {
      await openReported(page);
      await chooseFiling(page, "2017");
      await check(page, "229,234");
    },
  },
  { name: "ratios", open: (page) => openRatios(page, "Boeing") },
  { name: "ratios-none", open: (page) => openRatios(page, "Netflix") },
  {
    name: "ratios-source",
    open: async (page: Page): Promise<void> => {
      await openRatios(page, "Netflix");
      await ratioCell(page, "return_on_equity").click();
      await page.locator('[data-step="input-1"]').waitFor();
    },
  },
  {
    name: "ratios-average",
    open: async (page: Page): Promise<void> => {
      await openRatios(page, "Netflix");
      await ratioCell(page, "return_on_equity").click();
      await page.locator('[data-step="input-1"]').click();
      await page.getByRole("button", { name: /29,286,253,000/u }).waitFor();
    },
  },
  {
    name: "ratios-reason",
    open: async (page: Page): Promise<void> => {
      await openRatios(page, "Boeing");
      await ratioCell(page, "debt_to_equity").click();
      await page.locator('[data-step="input-1"]').waitFor();
    },
  },
  {
    name: "explained-ratio",
    open: async (page: Page): Promise<void> => {
      await openRatios(page, "Boeing");
      await explainRow(page, "current_ratio");
      await explanation(page).getByRole("list").waitFor();
    },
  },
  {
    name: "explained-reported",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      await explainRow(page, "selling_general_and_administrative");
    },
  },
  {
    name: "explained-method",
    open: async (page: Page): Promise<void> => {
      await openForecast(page);
      await page.getByRole("button", { name: "Theta", exact: true }).click();
      await explanation(page).waitFor();
    },
  },
  {
    name: "large-text-explained",
    open: async (page: Page): Promise<void> => {
      await enlargeText(page);
      await openRatios(page, "Boeing");
      await explainRow(page, "current_ratio");
      await explanation(page).getByRole("list").waitFor();
    },
  },
  { name: "valuation", open: (page) => openValuation(page, "Netflix") },
  {
    name: "valuation-price",
    open: async (page: Page): Promise<void> => {
      await openValuation(page, "Netflix");
      await page.getByRole("button", { name: /60\.93/u }).click();
      await page.getByRole("link", { name: /SEC/u }).waitFor();
    },
  },
  {
    name: "valuation-value",
    open: async (page: Page): Promise<void> => {
      await openValuation(page, "Netflix");
      await page.getByRole("button", { name: /250,198/u }).click();
      await page.locator('[data-step="input-1"]').waitFor();
    },
  },
  {
    name: "valuation-typed",
    open: async (page: Page): Promise<void> => {
      await openValuation(page, "Netflix");
      await typePrice(page);
    },
  },
  {
    name: "valuation-ratio",
    open: async (page: Page): Promise<void> => {
      await openValuation(page, "Netflix");
      await ratioCell(page, "price_to_earnings").click();
      await page.locator('[data-step="input-1"]').waitFor();
    },
  },
  {
    name: "valuation-none",
    open: async (page: Page): Promise<void> => {
      await openValuation(page, "Apple");
      await page.getByRole("textbox").fill("1,5");
      await page.getByRole("button", { name: /^(Use|Usar)/u }).click();
    },
  },
  {
    name: "forecast",
    open: async (page: Page): Promise<void> => {
      await openForecast(page);
      await forecastChart(page).waitFor();
    },
  },
  {
    name: "forecast-pointer",
    open: async (page: Page): Promise<void> => {
      await openForecast(page);
      const { width = 0 } = (await forecastChart(page).boundingBox()) ?? {};
      await forecastChart(page).hover({ position: { x: width - 40, y: 60 } });
    },
  },
  {
    name: "forecast-past",
    open: async (page: Page): Promise<void> => {
      await openForecast(page);
      await page
        .getByRole("radio", { name: /^(All|Todos)$/u })
        .last()
        .click();
      await page.getByRole("table").last().scrollIntoViewIfNeeded();
      await page.mouse.move(400, 500);
      await page.mouse.wheel(0, 600);
    },
  },
  {
    name: "forecast-source",
    open: async (page: Page): Promise<void> => {
      await openForecast(page);
      await page.getByRole("button", { name: /13,250/u }).click();
      await page.locator('[data-step="input-1"]').waitFor();
    },
  },
  {
    name: "forecast-none",
    open: async (page: Page): Promise<void> => {
      await openForecast(page, "Boeing");
      await page.getByText(/20/u).last().waitFor();
    },
  },
  {
    name: "filings",
    open: async (page: Page): Promise<void> => {
      await openFilings(page, "Netflix");
    },
  },
  {
    name: "filing",
    open: async (page: Page): Promise<void> => {
      await openFilings(page, "Apple");
      await page.locator("[data-filing]").first().click();
      await page.locator("iframe").contentFrame().locator("table").first().waitFor();
    },
  },
  {
    name: "large-text",
    open: async (page: Page): Promise<void> => {
      await enlargeText(page);
      await openCompany(page);
    },
  },
  {
    name: "large-text-source",
    open: async (page: Page): Promise<void> => {
      await enlargeText(page);
      await openReported(page);
      await check(page, "478,834");
    },
  },
  {
    name: "large-text-formula",
    open: async (page: Page): Promise<void> => {
      await enlargeText(page);
      await openRatios(page, "Boeing");
      await ratioCell(page, "gross_margin").click();
      await page.locator('[data-step="input-1"]').waitFor();
    },
  },
  {
    name: "large-text-ratios",
    open: async (page: Page): Promise<void> => {
      await enlargeText(page);
      await openRatios(page, "Boeing");
    },
  },
  {
    name: "large-text-valuation",
    open: async (page: Page): Promise<void> => {
      await enlargeText(page);
      await openValuation(page, "Netflix");
      await typePrice(page);
    },
  },
  {
    name: "large-text-forecast",
    open: async (page: Page): Promise<void> => {
      await enlargeText(page);
      await openForecast(page);
      await forecastChart(page).waitFor();
    },
  },
  { name: "compare", open: openCompare },
  {
    name: "compare-index",
    open: async (page: Page): Promise<void> => {
      await openCompare(page);
      await toggleCompanies(page, "Boeing");
      await page.getByRole("radio", { name: /= 100$/u }).click();
      await numberOf(page, "Apple", "2026").click();
      await page.getByRole("complementary").waitFor();
    },
  },
  {
    name: "compare-quarters",
    open: async (page: Page): Promise<void> => {
      await openCompare(page);
      await page.getByRole("combobox", { name: /^(Periods|Periodos)/u }).click();
      await page.getByRole("option", { name: /^(Quarters|Trimestres)$/u }).click();
      await numberOf(page, "Netflix", /./u).first().waitFor();
      await charts(page).focus();
    },
  },
  {
    name: "export-menu",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      await exportButton(page).click();
      await page.getByRole("menu").waitFor();
    },
  },
  {
    name: "exported",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      await chooseFile(page, /^(All statements|Todos los estados)/u);
      await page.getByText(/^(Exported|Se exportó): /u).waitFor();
    },
  },
  {
    name: "export-failed",
    open: async (page: Page): Promise<void> => {
      await openCompare(page);
      await answerDialog(page, "failed");
      await chooseFile(page, /Excel$/u);
      await page.getByText(/^(The app could not|La aplicación no pudo)/u).waitFor();
    },
  },
  {
    name: "large-text-compare",
    open: async (page: Page): Promise<void> => {
      await enlargeText(page);
      await openCompare(page);
    },
  },
  { name: "mexico-statement", open: (page) => openCompany(page, "Cemex") },
  {
    name: "mexico-annual",
    open: async (page: Page): Promise<void> => {
      await openCompany(page, "Cemex");
      await page.getByRole("combobox", { name: /^(Periods|Periodos)/u }).click();
      await page.getByRole("option", { name: /^(Years|Años)$/u }).click();
      await page.getByRole("grid").waitFor();
    },
  },
  {
    name: "mexico-compare",
    open: async (page: Page): Promise<void> => {
      await openCompareFirst(page);
      await numberOf(page, "Cemex", /\d/u).first().waitFor();
    },
  },
  {
    name: "mexico-source",
    open: async (page: Page): Promise<void> => {
      await openCompany(page, "Cemex");
      await page.getByRole("gridcell").filter({ hasText: /\d/u }).last().click();
      await page.getByRole("complementary").getByRole("term").first().waitFor();
    },
  },
  { name: "mexico-ratios", open: (page) => openRatios(page, "Cemex") },
  { name: "mexico-valuation", open: (page) => openValuation(page, "Cemex") },
  {
    name: "mexico-filings",
    open: async (page: Page): Promise<void> => {
      await openCompany(page, "Cemex");
      await page.getByRole("tab", { name: /Filings|Reportes/u }).click();
      await page.getByRole("table").waitFor();
    },
  },
  { name: "settings", open: openSettings },
  {
    name: "licenses",
    open: async (page: Page): Promise<void> => {
      await openSettings(page);
      await page.getByRole("button", { name: /^(Licenses|Licencias)/u }).click();
      await page.getByRole("button", { name: /^svelte /u }).waitFor();
    },
  },
  {
    name: "keys",
    open: async (page: Page): Promise<void> => {
      // In the search field, a question mark is a letter.
      await openSettings(page);
      await page.keyboard.press("?");
      await page.getByRole("dialog").waitFor();
    },
  },
];
export const WIDTHS = [1440, 1024, 640] as const;
export const THEMES = ["light", "dark"] as const;
export const LANGUAGES = ["en-US", "es-MX"] as const;
export const HEIGHT = 900;

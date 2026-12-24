import type { Page } from "@playwright/test";
import { chooseFiling, markedNumber, numberCell, openCompany } from "./company";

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

async function openSettings(page: Page): Promise<void> {
  const menu = page.getByRole("button", { name: /^Men/u });
  if (await menu.isVisible()) await menu.click();
  await page.getByRole("button", { name: /Settings|Configuración/u }).click();
}

export const SCREENS: readonly Screen[] = [
  { name: "start" },
  { name: "statement", open: openCompany },
  {
    name: "source",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      await check(page, "478,834");
    },
  },
  {
    name: "source-matched",
    open: async (page: Page): Promise<void> => {
      await openCompany(page);
      await chooseFiling(page, "2017");
      await check(page, "229,234");
    },
  },
  { name: "settings", open: openSettings },
  {
    name: "keys",
    open: async (page: Page): Promise<void> => {
      await page.keyboard.press("?");
      await page.getByRole("dialog").waitFor();
    },
  },
];
export const WIDTHS = [1440, 1024, 640] as const;
export const THEMES = ["light", "dark"] as const;
export const LANGUAGES = ["en-US", "es-MX"] as const;
export const HEIGHT = 900;

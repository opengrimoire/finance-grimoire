import type { Page } from "@playwright/test";

/** A state of the interface that is worth looking at. */
export interface Screen {
  name: string;
  /** Brings the page from the start screen to this state. */
  open?: (page: Page) => Promise<void>;
}

export const SCREENS: readonly Screen[] = [{ name: "start" }];
export const WIDTHS = [1440, 1024, 640] as const;
export const THEMES = ["light", "dark"] as const;
export const LANGUAGES = ["en-US", "es-MX"] as const;
export const HEIGHT = 900;

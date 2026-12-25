import type { Backend, Language, Preferences as Stored, Setting, Theme } from "$lib/backend";
import { systemLanguage, words } from "$lib/texts/index.svelte";

/** Part of the width that the source panel takes until the user changes it, in percent. */
export const USUAL_PANEL_SHARE = 40;

/** The choices of the user. They have an effect at once, and the core keeps them. */
class Preferences {
  theme = $state<Theme>("system");
  panelShare = $state(USUAL_PANEL_SHARE);
  /** The tables have their chart above them. */
  hasCharts = $state(true);
  /** The choices are still there the next time. */
  kept = $state(true);
  #backend: Backend | undefined;
  #saved = Promise.resolve();

  /** Reads the choices and applies them. The first start follows the language and theme of the system. */
  async load(backend: Backend): Promise<void> {
    this.#backend = backend;
    let stored: Stored | undefined;
    try {
      stored = await backend.preferences();
    } catch (error) {
      console.error(error);
    }
    this.kept = stored?.kept ?? false;
    this.theme = stored?.theme ?? "system";
    this.panelShare = stored?.panel_share ?? USUAL_PANEL_SHARE;
    this.hasCharts = stored?.chart_band ?? true;
    words.language = stored?.language ?? systemLanguage();
    this.#show();
    matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
      this.#show();
    });
  }

  async chooseTheme(theme: Theme): Promise<void> {
    this.theme = theme;
    this.#show();
    await this.#save({ name: "theme", value: theme });
  }

  async chooseLanguage(language: Language): Promise<void> {
    words.language = language;
    this.#show();
    await this.#save({ name: "language", value: language });
  }

  async choosePanelShare(share: number): Promise<void> {
    this.panelShare = Math.round(share);
    await this.#save({ name: "panel_share", value: this.panelShare });
  }

  async chooseCharts(hasCharts: boolean): Promise<void> {
    this.hasCharts = hasCharts;
    await this.#save({ name: "chart_band", value: hasCharts });
  }

  /** Puts the theme and the language on the page itself, where the styles and screen readers find them. */
  #show(): void {
    const isDark =
      this.theme === "system" ? matchMedia("(prefers-color-scheme: dark)").matches : this.theme === "dark";
    document.documentElement.dataset["theme"] = isDark ? "dark" : "light";
    document.documentElement.lang = words.language;
  }

  /** Saves one choice after another, so an older one never replaces a newer one. */
  #save(setting: Setting): Promise<void> {
    this.#saved = this.#saved.then(() => this.#store(setting));
    return this.#saved;
  }

  async #store(setting: Setting): Promise<void> {
    try {
      await this.#backend?.saveSetting(setting);
    } catch (error) {
      // The choice works until the app closes, and the settings say so.
      this.kept = false;
      console.error(error);
    }
  }
}

export const preferences = new Preferences();

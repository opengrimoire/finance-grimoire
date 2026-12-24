import { Format } from "$lib/format/format";
import { en, type Texts } from "./en";
import { es } from "./es";

/** Languages of the interface, with the rules for their numbers. */
const CATALOGS = {
  en: { texts: en, locale: "en-US" },
  es: { texts: es, locale: "es-MX" },
} as const satisfies Record<string, { texts: Texts; locale: string }>;

export type Language = keyof typeof CATALOGS;
export const LANGUAGES: readonly Language[] = ["en", "es"];

/** Returns the first language of the system that the app has, or English. */
export function systemLanguage(preferred: readonly string[] = navigator.languages): Language {
  const codes = preferred.map((tag) => tag.split("-", 1)[0]);
  return codes.flatMap((code) => LANGUAGES.filter((language) => language === code))[0] ?? "en";
}

/** The current language, with its texts and formats. A component that reads it follows a change. */
class Words {
  language = $state<Language>("en");
  readonly t: Texts = $derived(CATALOGS[this.language].texts);
  readonly format = $derived(new Format(CATALOGS[this.language].locale, this.t));
}

export const words = new Words();

import type { Filing } from "$lib/backend";
import type { Texts } from "$lib/texts/en";

/** Exhibits of a filing have types such as `EX-13` or `EX-13.1`. */
const EXHIBIT = /^EX-(\d+(?:\.\d+)?)$/u;
/** The large divisions of a report have names such as "Part II" or "PART I. Financial information". */
const PART = /^part\s+[ivx]+\b/iu;

/** Names a form of the regulator in words, or returns its code if the app does not know it. */
export function formName(form: string, t: Texts): string {
  const names: Readonly<Partial<Record<string, string>>> = t.filings.forms;
  return (Object.hasOwn(names, form) ? names[form] : undefined) ?? form;
}

/** Names a document of a filing. */
export function documentName({ name, type }: Filing["documents"][number], form: string, t: Texts): string {
  if (type === form) return t.filings.main;
  const number = EXHIBIT.exec(type)?.[1];
  return number === undefined ? name : t.filings.exhibit(number);
}

/** Tells whether a section is a large division, with other sections below it. */
export const isPart = (label: string): boolean => PART.test(label);

import type { Filing, SourceName } from "$lib/backend";
import type { Texts } from "$lib/texts/en";
import { TRAITS } from "./sources";

/** Exhibits of a filing have types such as `EX-13` or `EX-13.1`. */
const EXHIBIT = /^EX-(\d+(?:\.\d+)?)$/u;
/** The large divisions of a report have names such as "Part II" or "PART I. Financial information". */
const PART = /^part\s+[ivx]+\b/iu;

/** What says which form a filing is. The same code can be another form at another regulator. */
export interface Form {
  readonly source: SourceName;
  readonly form: string;
}

/** Names a form of a regulator in words, or returns its code if the app does not know it. */
export function formName({ source, form }: Form, t: Texts): string {
  const names: Readonly<Partial<Record<string, string>>> = t.filings.forms[source];
  return (Object.hasOwn(names, form) ? names[form] : undefined) ?? form;
}

/** Names a form in the shortest way that people know: its code, or its name if the code says nothing. */
export function shortFormName(form: Form, t: Texts): string {
  return TRAITS[form.source].namesByCode ? form.form : formName(form, t);
}

/** Names a document of a filing. */
export function documentName({ name, type }: Filing["documents"][number], form: string, t: Texts): string {
  if (type === form) return t.filings.main;
  const number = EXHIBIT.exec(type)?.[1];
  return number === undefined ? name : t.filings.exhibit(number);
}

/** Tells whether a section is a large division, with other sections below it. */
export const isPart = (label: string): boolean => PART.test(label);

import type { MethodName } from "$lib/backend";
import type { Texts } from "$lib/texts/en";
import type { Topic } from "./explainer.svelte";

type Words = Texts["explanations"];

/** Explains a measure or a ratio. New rules can bring one that this version of the app does not know. */
export function measureTopic(
  measure: string,
  isRatio: boolean,
  { explanations }: Texts,
  example?: Topic["example"],
): Topic | undefined {
  const text = (isRatio ? explanations.ratios : explanations.measures)[measure];
  return text && { text, example };
}

/** Explains a method of the forecast. */
export const methodTopic = (method: MethodName, { explanations, forecast }: Texts): Topic => ({
  text: explanations.methods[method],
  how: forecast.how[method],
});

const FORMS: Readonly<Partial<Record<string, keyof Words["words"]>>> = {
  "10-K": "annual_report",
  "10-Q": "quarterly_report",
};
const AMENDED = "/A";

/** Explains a form of the regulator. */
export function formTopic(form: string, { explanations }: Texts): Topic | undefined {
  const word = form.endsWith(AMENDED) ? "amended_report" : FORMS[form];
  return word && { text: explanations.words[word] };
}

/** Names of the parts in the forms of the regulator. Companies write their contents in English. */
const SECTIONS: readonly (readonly [RegExp, keyof Words["sections"]])[] = [
  [/\brisk factors\b/iu, "risk_factors"],
  [/\bmarket risks?\b/iu, "market_risk"],
  [/\bdiscussion and analysis\b/iu, "discussion"],
  [/\bcontrols and procedures\b/iu, "controls"],
  [/\blegal proceedings\b/iu, "legal"],
  [/^(?:item\s+\d+[.:\s\u2013\u2014-]*)?(?:consolidated |condensed )*financial statements\b/iu, "statements"],
  [/^(?:item\s+1[.:\s\u2013\u2014-]*)?business$/iu, "business"],
];

/** Explains a part of a filing, if its name is the one of the forms. */
export function sectionTopic(label: string, { explanations }: Texts): Topic | undefined {
  const section = SECTIONS.find(([name]) => name.test(label.trim()))?.[1];
  return section && { text: explanations.sections[section] };
}

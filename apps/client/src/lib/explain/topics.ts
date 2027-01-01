import type { Comparison, MethodName, SourceName } from "$lib/backend";
import type { Form } from "$lib/filing/names";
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

/** The explanation of each form of each regulator. */
const FORMS: Readonly<Record<SourceName, Readonly<Partial<Record<string, keyof Words["words"]>>>>> = {
  sec: { "10-K": "annual_report", "10-Q": "quarterly_report" },
  cnbv: {
    "1": "cnbv_quarterly_report",
    "2": "cnbv_quarterly_report",
    "3": "cnbv_quarterly_report",
    "4": "cnbv_quarterly_report",
    "4D": "cnbv_audited_report",
  },
};
const AMENDED = "/A";

/** Explains a form of the regulator. */
export function formTopic({ source, form }: Form, { explanations }: Texts): Topic | undefined {
  const word = form.endsWith(AMENDED) ? "amended_report" : FORMS[source][form];
  return word && { text: explanations.words[word] };
}

/** The explanation of each accounting standard, by its name in the rules of the measures. */
const STANDARDS: Readonly<Partial<Record<string, keyof Words["words"]>>> = {
  ifrs: "ifrs",
  "us-gaap": "us_gaap",
};

/** Explains an accounting standard, if the app knows it. */
export function standardTopic(standard: string, { explanations }: Texts): Topic | undefined {
  const word = STANDARDS[standard];
  return word && { text: explanations.words[word] };
}

/** Names an accounting standard. One that this version of the app does not know keeps the name of the rules. */
export const standardName = (standard: string, { company }: Texts): string =>
  company.standards[standard] ?? standard;

/** The explanation of each thing that the numbers of a company can be compared with. */
const COMPARISONS: Readonly<Record<Comparison, keyof Words["words"]>> = {
  second_reading: "second_reading",
  annual_reading: "annual_reading",
  own_numbers: "own_numbers",
};

/** Explains what the numbers of a company were compared with. */
export const comparisonTopic = (comparison: Comparison, { explanations }: Texts): Topic => ({
  text: explanations.words[COMPARISONS[comparison]],
});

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

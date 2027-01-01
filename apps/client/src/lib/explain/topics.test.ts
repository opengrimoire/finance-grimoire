import { describe, expect, it } from "vitest";
import { COMPARISONS, SOURCES } from "$lib/backend";
import { KNOWN_MEASURES, KNOWN_RATIOS } from "$lib/statements/standard";
import { en } from "$lib/texts/en";
import { es } from "$lib/texts/es";
import type { Explanation } from "$lib/texts/explanations/en";
import {
  comparisonTopic,
  formTopic,
  measureTopic,
  sectionTopic,
  standardName,
  standardTopic,
} from "./topics";

const LANGUAGES = { en, es };

/** Words that judge a value or tell what to do. The parts of words such as "goods" do not count. */
const JUDGING = {
  en: [
    "good",
    "bad",
    "better",
    "worse",
    "cheap",
    "expensive",
    "healthy",
    "weak",
    "strong",
    "should",
    "must",
    "recommend",
    "buy the",
    "sell the",
    "you",
    "attractive",
    "safe",
  ],
  es: [
    "bueno",
    "buena",
    "malo",
    "mala",
    "mejor",
    "peor",
    "barato",
    "barata",
    "caro",
    "cara",
    "sano",
    "sana",
    "débil",
    "fuerte",
    "debes",
    "debería",
    "conviene",
    "recomienda",
    "atractivo",
    "atractiva",
  ],
};
/** Uses of these words that do not judge a value. */
const HARMLESS = ["very safe investments", "good name", "buen nombre"];
const LONGEST = 145;

function sentencesOf({ explanations }: typeof en): (readonly [string, string])[] {
  return Object.entries(explanations).flatMap(([group, texts]) =>
    Object.entries<Explanation>(texts).flatMap(([name, { what, beware }]) => [
      [`${group}.${name}.what`, what] as const,
      [`${group}.${name}.beware`, beware] as const,
    ]),
  );
}

describe("the explanations", () => {
  it("cover every measure, ratio, method and form that the app shows", () => {
    expect(Object.keys(en.explanations.measures).sort()).toEqual(Object.keys(en.measures).sort());
    expect(Object.keys(en.explanations.ratios).sort()).toEqual([...KNOWN_RATIOS].sort());
    for (const measure of KNOWN_MEASURES) expect(measureTopic(measure, false, en), measure).toBeDefined();
    expect(Object.keys(en.explanations.methods).sort()).toEqual(Object.keys(en.forecast.names).sort());
    for (const source of SOURCES) {
      for (const form of Object.keys(en.filings.forms[source])) {
        expect(formTopic({ source, form }, en), `${source} ${form}`).toBeDefined();
      }
    }
  });

  it("explain each accounting standard that has a name, and keep the name of another one", () => {
    for (const standard of Object.keys(en.company.standards)) {
      expect(standardTopic(standard, en), standard).toBeDefined();
    }
    expect(Object.keys(es.company.standards)).toEqual(Object.keys(en.company.standards));
    expect(standardName("ifrs", es)).toBe("NIIF");
    expect(standardName("mx-nif", en)).toBe("mx-nif");
    expect(standardTopic("mx-nif", en)).toBeUndefined();
  });

  it.each(["en", "es"] as const)("are short sentences that do not judge or advise in %s", (language) => {
    const judging = new RegExp(`(?<!\\p{L})(?:${JUDGING[language].join("|")})(?!\\p{L})`, "iu");
    for (const [name, text] of sentencesOf(LANGUAGES[language])) {
      const rest = HARMLESS.reduce((all, words) => all.replace(words, ""), text);
      expect(judging.exec(rest)?.[0], `${name}: ${text}`).toBeUndefined();
      expect(text, name).toMatch(/^\p{Lu}.*[^.]\.$/u);
      expect(text.length, name).toBeLessThanOrEqual(LONGEST);
    }
  });

  it("name and explain what the numbers of a company were compared with", () => {
    for (const texts of Object.values(LANGUAGES)) {
      for (const comparison of COMPARISONS) {
        expect(texts.company.comparisons[comparison]).not.toBe("");
        expect(comparisonTopic(comparison, texts).text.what).not.toBe("");
      }
    }
    expect(comparisonTopic("own_numbers", en)).not.toEqual(comparisonTopic("second_reading", en));
    expect(comparisonTopic("annual_reading", en)).not.toEqual(comparisonTopic("second_reading", en));
  });
});

describe("the topic of a section", () => {
  it.each([
    ["Item 1A. Risk Factors", "risk_factors"],
    ["Item\u00a01.\u00a0Business", "business"],
    ["Business", "business"],
    ["Item 2 — Management’s discussion and analysis of financial condition", "discussion"],
    ["Quantitative and Qualitative Disclosures About Market Risk", "market_risk"],
    ["Item 1 \u2014 Financial statements", "statements"],
    ["Item\u00a08. Consolidated Financial Statements and Supplemental Data", "statements"],
    ["Controls and Procedures", "controls"],
    ["Legal Proceedings", "legal"],
  ] as const)("of %s is %s", (label, section) => {
    expect(sectionTopic(label, en)?.text).toBe(en.explanations.sections[section]);
  });

  it.each([
    "Notes to Consolidated Financial Statements",
    "Business Combinations",
    "Item 5. Other Information",
    "Part I. Financial Information",
  ])("does not exist for %s", (label) => {
    expect(sectionTopic(label, en)).toBeUndefined();
  });
});

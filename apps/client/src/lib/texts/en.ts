/** Every text of the interface in English. The type of this object is the contract of the other languages. */
export const en = {
  currencies: { USD: "US dollars" } as Readonly<Record<string, string>>,
  units: {
    /** The one line above a table. `scale` is a power of ten. */
    table: (scale: number, currency: string, has: { shares: boolean; perShare: boolean }): string => {
      const many = { 0: "", 3: "Thousands of ", 6: "Millions of ", 9: "Billions of " }[scale] ?? "";
      const what = currency + (has.shares ? " and shares" : "");
      return many + what + (has.perShare ? ", except per share" : "");
    },
    perShare: (currency: string): string => `${currency} per share`,
    shares: "shares",
    days: "days",
    times: "times",
  },
  large: { 6: "million", 9: "billion", 12: "trillion" },
  periods: {
    quarter: "Quarter to",
    half: "6 months to",
    nineMonths: "9 months to",
    year: "Year to",
    other: "Period to",
    moment: "At",
  },
  states: {
    meaningless: "n/m",
    notApplicable: "n/a",
  },
  /** What a screen reader says for the short sign of a state. */
  spokenStates: {
    missing: "Missing",
    meaningless: "No meaning",
    not_applicable: "Does not apply",
  },
  reasons: {
    not_reported: "The filing has no number for this line and period.",
    negative_base: "The number below the line is negative or almost zero, so the result has no meaning.",
    no_such_item: "The company does not have this kind of item.",
  },
};

/** What every language has to provide. */
export type Texts = typeof en;

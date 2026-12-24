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
  /** The same as `periods` above a column, where the room is small. */
  columnPeriods: {
    quarter: "Quarter to",
    half: "6 months to",
    nineMonths: "9 months to",
    year: "Year to",
    other: "Period to",
    moment: "At",
  },
  /** What a screen reader says for the short sign of a state. */
  spokenStates: {
    missing: "Missing",
    meaningless: "No meaning",
    not_applicable: "Does not apply",
  },
  reasons: {
    not_reported: "The filing has no number for this line and period.",
    incomplete: "Only some of the periods that this result needs have the number.",
    basis_changed:
      "The company restated its numbers between the filings that this result needs, so they do not belong together.",
    not_derivable: "This number does not add up over time, and no filing gives it for this period.",
    negative_base: "The number below the line is negative or almost zero, so the result has no meaning.",
    no_such_item: "The company does not have this kind of item.",
  },
  areas: {
    label: "Areas",
    companies: "Companies",
    compare: "Compare",
    planned: "Planned",
    portfolios: "Portfolios",
    market: "Market",
    projects: "Projects",
    economy: "Economy",
    retirement: "Retirement",
    chat: "Chat",
    plugins: "Plugins",
    settings: "Settings",
    inProgress: "Work in progress",
    menu: "Menu",
  },
  companies: {
    label: "Companies on this device",
    none: "There is no company on this device.",
  },
  statements: {
    label: "Statement",
    filing: "Filing",
    income: "Income statement",
    balance: "Balance sheet",
    cash_flow: "Cash flow",
    none: "This company has no filing on this device.",
    notInFiling: "This filing does not have this statement.",
  },
  source: {
    label: "Source",
    close: "Close",
    back: "Back to the table",
    resize: "Width of the source",
    open: "Open at the SEC",
    filed: (form: string, date: string): string => `${form}, filed ${date}`,
    places: {
      matched: "This filing does not mark its numbers. The app found this one by its line, period and value.",
      later: "The original filing does not mark this number. This is a later filing with the same number.",
      statement: "The exact place of the number is not known. This is the document that has it.",
    },
  },
  settings: {
    theme: "Theme",
    themes: { system: "System", light: "Light", dark: "Dark" },
    language: "Language",
    languages: { en: "English", es: "Español" },
    keyboard: "Keyboard",
    showKeys: "Keyboard shortcuts",
    notKept: "Your choices cannot be stored. They work until you close the app.",
  },
  keys: {
    title: "Keyboard shortcuts",
    close: "Close",
    move: "Move in a table",
    check: "Check a number",
    choose: "Choose several cells",
    copy: "Copy the chosen cells",
    escape: "Close the menu or the source panel",
    back: "Back",
    list: "Keyboard shortcuts",
    names: {
      arrows: "Arrows",
      enter: "Enter",
      shift: "Shift",
      control: "Ctrl",
      alt: "Alt",
      left: "Left",
      escape: "Esc",
    },
  },
  problems: {
    data: "The data on this device cannot be read.",
    address: "The browser did not open.",
    page: "This page cannot be read on this device. The link below opens the original.",
    retry: "Try again",
  },
  preparing: "Preparing the table",
};

/** What every language has to provide. */
export type Texts = typeof en;

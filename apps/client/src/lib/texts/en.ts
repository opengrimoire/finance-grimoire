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
    label: "Companies",
    search: "Search by name or ticker",
    /** What a screen reader says while the user types. */
    found: (count: number, first: string): string =>
      `${first}, ${count === 1 ? "1 company" : `${String(count)} companies`}`,
    notFound: "No company has this name or ticker.",
    name: "Company",
    ticker: "Ticker",
    industry: "Industry",
    last: "Last quarter",
    /** Small line above "Revenue". */
    months: "12 months",
    revenue: "Revenue",
    /** Small line above "Change". */
    year: "In a year",
    change: "Change",
    /** Names a number of the list, for example "Revenue, Apple". */
    numberOf: (what: string, company: string): string => `${what}, ${company}`,
    none: "There is no company on this device.",
    download: (size: string): string => `Download, ${size}`,
    update: (size: string): string => `Update, ${size}`,
    waiting: "Waiting",
    progress: (done: string, size: string): string => `${done} of ${size}`,
    cancel: "Cancel",
    /** Name of a button for a screen reader, because every row has the same ones. */
    actionOf: (action: string, company: string): string => `${action}, ${company}`,
    /** For the other problems, the texts of the list fit too. */
    problems: {
      connection: "The connection was lost. Another try goes on from where it stopped.",
      server: "The server does not give the files now. What has arrived stays here.",
      signature: "A file is not the one that the list of data promises, so the app refused it.",
      content: "The app cannot read the files of this company.",
      damaged:
        "A file of this company was damaged on this device, so the app removed it. Another try downloads it again.",
    },
  },
  list: {
    no_source: "This build of the app cannot download data.",
    other_app: "The app is open twice. Only the first one can get new data.",
    connection: "The app needs the internet once, to get the list of companies.",
    server: "The server does not give the list of companies now.",
    /** The day is missing when only the list of the server is out of date. */
    expired: (day: string | undefined): string =>
      `${day === undefined ? "The list of data on the server is out of date." : `The list of data has been out of date since ${day}.`} New data may be missing. The data on this device still works.`,
    older: "The server has an older list of data than this device. The app keeps the newer one.",
    signature:
      "The new list of data has no valid signature, so the app refused it. The data on this device still works.",
    revoked:
      "The key that signed this list of data was replaced. The app needs a new list before it can download data.",
    newer_app: "New data needs a newer version of the app. The data on this device still works.",
    content: "The app cannot read the new list of data. The data on this device still works.",
    disk: "The app cannot store data on this device.",
    space: "This device does not have enough free space.",
    damaged: "A file on this device was damaged, so the app removed it.",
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
    storage: "Data on this device",
    noStorage: "None",
    remove: "Delete",
    total: "Total",
    /** Names the button that deletes the data of one company. */
    removeOf: (company: string): string => `Delete the data of ${company}`,
    notRemoved: (company: string): string =>
      `The app could not delete all the data of ${company}. Another program may be using it.`,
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
    search: "Search a company",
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

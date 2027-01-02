import { explanations } from "./explanations/en";

/** Every text of the interface in English. The type of this object is the contract of the other languages. */
export const en = {
  currencies: { USD: "US dollars", MXN: "Mexican pesos" } as Readonly<Record<string, string>>,
  units: {
    /** The one line above a table. `scale` is a power of ten. A company that changed its currency has two. */
    table: (
      scale: number,
      currencies: readonly string[],
      has: { shares: boolean; perShare: boolean },
    ): string => {
      const many =
        { 0: "", 3: "Thousands of ", 6: "Millions of ", 9: "Billions of ", 12: "Trillions of " }[scale] ?? "";
      const what = new Intl.ListFormat("en-GB").format([...currencies, ...(has.shares ? ["shares"] : [])]);
      return many + what + (has.perShare ? ", except per share" : "");
    },
    perShare: (currency: string): string => `${currency} per share`,
    /** A unit of trade has several shares that are only traded together. */
    perUnit: (currency: string): string => `${currency} per unit`,
    units: "units",
    shares: "shares",
    days: "days",
    times: "times",
    index: "first period = 100",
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
  /** In a cell of a table with a period that a company does not have. */
  noPeriod: "No period",
  states: {
    meaningless: "n/m",
    notApplicable: "n/a",
  },
  /** The same as `periods` above a column, where the room is small. */
  columnPeriods: {
    quarter: "Quarter to",
    half: "6 months to",
    nineMonths: "9 months to",
    twelveMonths: "12 months to",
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
  /** What a screen reader says for the dot beside a number that filings give with other values too. */
  otherVersions: "with other versions",
  reasons: {
    not_reported: "The filing has no number for this line and period.",
    incomplete: "Only some of the periods that this result needs have the number.",
    basis_changed:
      "The company restated its numbers between the filings that this result needs, so they do not belong together.",
    currency_changed:
      "The numbers that this result needs are in different currencies, and the app does not convert money.",
    not_derivable: "This number does not add up over time, and no filing gives it for this period.",
    no_price: "The app has no price for this column.",
    negative_base: "The number to divide by is negative or almost zero, so the result has no meaning.",
    small_change: "The number to divide by almost did not change, so the result has no meaning.",
    no_such_item: "The company does not have this kind of item.",
  },
  /** The reason when a result has a formula, and an input has no number. */
  reasonOfInput: "The filings do not have every number that this result needs.",
  window: {
    name: "Finance Grimoire",
    minimize: "Minimize window",
    maximize: "Maximize window",
    restore: "Restore window",
    close: "Close window",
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
    /** On the page of a company whose files are gone. */
    notHere: "The files of this company are not on this device.",
    download: (size: string): string => `Download, ${size}`,
    update: (size: string): string => `Update, ${size}`,
    waiting: "Waiting",
    progress: (done: string, size: string): string => `${done} of ${size}`,
    cancel: "Cancel",
    /** Name of a button for a screen reader, because every row has the same ones. */
    actionOf: (action: string, company: string): string => `${action}, ${company}`,
    /** For the other problems, the texts of the list fit too. */
    problems: {
      connection:
        "The app cannot reach the server, or lost the connection. Another try goes on from where it stopped.",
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
    connection:
      "The app cannot reach the server with the list of companies. It tries again by itself every few seconds.",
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
  /** Lines of the statements and other measures. The rules of the core give the names. */
  measures: {
    revenue: "Revenue",
    cost_of_revenue: "Cost of revenue",
    gross_profit: "Gross profit",
    research_and_development: "Research and development",
    selling_general_and_administrative: "Selling, general and administrative",
    other_operating_expenses: "Other operating expenses",
    operating_income: "Operating income",
    interest_expense: "Interest expense",
    other_non_operating_income: "Other non-operating income",
    income_before_tax: "Income before tax",
    income_tax: "Income tax",
    other_income_after_tax: "Other income after tax",
    income_from_continuing_operations: "Income from continuing operations",
    income_from_discontinued_operations: "Income from discontinued operations",
    net_income: "Net income",
    income_of_minority_owners: "Income of noncontrolling interests",
    net_income_to_parent: "Net income of the parent company",
    preferred_dividends: "Preferred dividends and other adjustments",
    net_income_to_common: "Net income to common shareholders",
    ebit: "Earnings before interest and taxes (EBIT)",
    ebitda: "Earnings before interest, taxes, depreciation and amortization (EBITDA)",
    earnings_per_share: "Basic earnings per share",
    diluted_earnings_per_share: "Diluted earnings per share",
    average_shares: "Basic average shares",
    diluted_average_shares: "Diluted average shares",
    dividends_per_share: "Dividends per share",
    cash: "Cash and cash equivalents",
    short_term_investments: "Short-term investments",
    receivables: "Accounts receivable",
    inventories: "Inventories",
    other_current_assets: "Other current assets",
    current_assets: "Current assets",
    property_plant_and_equipment: "Property, plant and equipment",
    long_term_investments: "Long-term investments",
    goodwill: "Goodwill",
    intangible_assets: "Intangible assets",
    other_non_current_assets: "Other non-current assets",
    assets: "Total assets",
    payables: "Accounts payable",
    short_term_debt: "Short-term debt",
    other_current_liabilities: "Other current liabilities",
    current_liabilities: "Current liabilities",
    long_term_debt: "Long-term debt",
    other_non_current_liabilities: "Other non-current liabilities",
    liabilities: "Total liabilities",
    temporary_equity: "Temporary equity",
    equity_of_parent: "Equity of the parent company",
    equity_of_minority_owners: "Noncontrolling interests",
    total_equity: "Total equity",
    liabilities_and_equity: "Total liabilities and equity",
    total_debt: "Total debt",
    net_debt: "Net debt",
    invested_capital: "Invested capital",
    preferred_equity: "Preferred shares",
    shares_outstanding: "Shares outstanding",
    depreciation_and_amortization: "Depreciation and amortization",
    share_based_compensation: "Share-based compensation",
    other_operating_cash_flow: "Other operating cash flow",
    operating_cash_flow: "Operating cash flow",
    capital_expenditure: "Capital expenditure",
    acquisitions: "Acquisitions",
    other_investing_cash_flow: "Other investing cash flow",
    investing_cash_flow: "Investing cash flow",
    dividends_paid: "Dividends paid",
    preferred_dividends_paid: "Of these, to preferred shareholders",
    share_repurchases: "Share repurchases",
    net_borrowing: "Net borrowing",
    other_financing_cash_flow: "Other financing cash flow",
    financing_cash_flow: "Financing cash flow",
    exchange_effect: "Effect of exchange rates",
    other_change_in_cash: "Other changes in cash",
    change_in_cash: "Change in cash",
    free_cash_flow: "Free cash flow",
    market_value: "Market value",
  } as Readonly<Record<string, string>>,
  ratios: {
    current_ratio: "Current ratio",
    quick_ratio: "Quick ratio",
    cash_ratio: "Cash ratio",
    days_of_inventory: "Days of inventory",
    days_of_receivables: "Days of receivables",
    days_of_payables: "Days of payables",
    cash_conversion_cycle: "Cash conversion cycle, in days",
    asset_turnover: "Asset turnover",
    gross_margin: "Gross margin",
    operating_margin: "Operating margin",
    net_margin: "Net margin",
    return_on_assets: "Return on assets",
    return_on_equity: "Return on equity",
    return_on_invested_capital: "Return on invested capital",
    debt_to_equity: "Debt to equity",
    debt_to_assets: "Debt to assets",
    net_debt_to_ebitda: "Net debt to EBITDA",
    interest_coverage: "Interest coverage",
    operating_leverage: "Degree of operating leverage (DOL)",
    financial_leverage: "Degree of financial leverage (DFL)",
    total_leverage: "Degree of total leverage (DTL)",
    enterprise_value: "Enterprise value",
    price_to_earnings: "Price to earnings",
    price_to_sales: "Price to sales",
    price_to_book: "Price to book",
    enterprise_value_to_ebitda: "Enterprise value to EBITDA",
    free_cash_flow_yield: "Free cash flow yield",
    dividend_yield: "Dividend yield",
  } as Readonly<Record<string, string>>,
  /** Results inside a ratio that are not a line of a table. */
  ratioParts: {
    days: "Days in the period",
    cost_per_day: "Cost of revenue per day",
    revenue_per_day: "Revenue per day",
    days_of_inventory_and_receivables: "Days of inventory and receivables",
    quick_assets: "Cash, short-term investments and receivables",
    cash_and_investments: "Cash and short-term investments",
    income_after_tax: "Income after tax",
    part_after_tax: "Part of the income that is left after tax",
    ebit_after_tax: "EBIT after tax",
    equity_of_common: "Equity of the common shareholders",
    dividends_to_common: "Dividends to common shareholders",
  } as Readonly<Record<string, string>>,
  /** What a group of ratios answers, and its usual name. */
  questions: {
    liquidity: { asks: "Can it pay its bills?", name: "Liquidity" },
    activity: { asks: "How well does it use its assets?", name: "Activity" },
    profitability: { asks: "What does it keep from each sale?", name: "Profitability" },
    debt: { asks: "How much does it depend on debt?", name: "Debt" },
    leverage: { asks: "How much does profit move when sales move?", name: "Leverage" },
    value: { asks: "What does the whole company cost?", name: "Value" },
    multiples: { asks: "How many times its results does it cost?", name: "Multiples" },
    yields: { asks: "How much cash is there for its price?", name: "Yields" },
  } as Readonly<Record<string, { readonly asks: string; readonly name: string }>>,
  quarters: {
    name: (quarter: number, year: number): string => `Q${String(quarter)} ${String(year)}`,
  },
  company: {
    parts: "Parts of the company",
    tabs: {
      statements: "Statements",
      ratios: "Ratios",
      valuation: "Valuation",
      forecast: "Forecast",
      filings: "Filings",
    },
    yearEnds: (exchange: string, month: string): string => `${exchange}, year ends in ${month}`,
    /** The accounting standards, by their name in the rules of the measures. */
    standards: { ifrs: "IFRS", "us-gaap": "US GAAP" } as Readonly<Record<string, string>>,
    /** What the numbers of a company were compared with. */
    comparisons: {
      second_reading: "Compared with the SEC",
      annual_reading: "Years compared with the SEC",
      own_numbers: "Compared with itself",
    },
    periodsLabel: "Periods",
    periods: { quarters: "Quarters", years: "Years", last_twelve_months: "Last 12 months" },
    lengthLabel: "Number of years",
    years: (count: string): string => `${count} years`,
    allYears: "All years",
    formLabel: "Lines",
    forms: { standard: "Standard", reported: "As reported" },
    noPeriods: "The filings on this device have no such periods for this company.",
    /** Above the ratios of quarters. */
    ratioPeriods:
      "Days, turnover, returns, leverage, and the ratios with EBITDA or interest use the 12 months that end with the quarter",
    /** Above the ratios with a price. */
    pricedPeriods:
      "Income, cash flow and dividends cover 12 months, and past periods use the newest version of each number",
  },
  valuation: {
    /** Under the price, with its day. */
    closing: (day: string): string => `Closing price of ${day}, from the SEC`,
    /** A price that funds reported is not a closing price. */
    funds: (day: string): string => `Price that funds reported to the SEC for ${day}`,
    typed: (day: string): string => `Price that you typed for ${day}`,
    none: "The app has no price of this company.",
    another: "Type a newer price",
    newer: (ticker: string): string => `Newer price of ${ticker}`,
    unitOf: (shares: number): string => `For one unit of ${String(shares)} shares`,
    day: "Day",
    use: "Use this price",
    remove: "Remove the typed price",
    wrong: "Write a number such as 123.45.",
    notStored: "The app could not store this price.",
    notRemoved: "The app could not remove this price.",
    /** The core knows a rule that the form does not. */
    refused: "The app cannot use this price for this day.",
    /** Names the line with the days above the columns. */
    priceDay: "Day of the price",
    noPrice: "No price",
    latestPrice: "Latest price",
    typedPrice: "Typed price",
  },
  chart: {
    /** What a screen reader says for a number of a chart. */
    point: (period: string, name: string, value: string, range: string | undefined): string =>
      [`${period}, ${name}: ${value}`, ...(range === undefined ? [] : [range])].join(", "),
    range: (low: string, high: string): string => `${low} to ${high}`,
    empty: "There are no numbers.",
    /** Names a chart above a table. */
    of: (table: string, rows: string): string => `Chart of ${table}: ${rows}`,
    /** Names one of the charts that show the same rows in different units. */
    ofUnit: (table: string, rows: string, unit: string): string => `Chart of ${table} in ${unit}: ${rows}`,
    show: "Show chart",
    hide: "Hide chart",
    choose: "Click the name of a line in the table to show it in the chart.",
    without: (rows: readonly string[]): string => `Without numbers in these periods: ${rows.join(", ")}.`,
    full: (most: number): string =>
      `The chart has space for ${String(most)} lines. Click the name of one of them to remove it.`,
    /** Describes the name of a line of a table for a screen reader. */
    inChart: "In the chart",
    period: "Period",
  },
  compare: {
    /** Names the list of companies and says how many of them are chosen. */
    companies: (count: number, most: number): string => `Companies (${String(count)} of ${String(most)})`,
    full: (most: number): string =>
      `You can compare ${String(most)} companies. Remove one to add another one.`,
    table: "Table",
    measure: "Line",
    numbers: "Numbers",
    values: "Values",
    index: "First period = 100",
    /** Names a number that is an index. */
    indexOf: (measure: string): string => `${measure} (first period = 100)`,
    /** Above a column. The periods of the companies end around this month or in this year. */
    around: "Around",
    year: "Year",
    period: (over: string, name: string): string => `${over} ${name}`,
    /** What the second line of each cell is. */
    end: "End of the period",
    base: (over: string, name: string): string =>
      `100 is the number of each company in the first column, ${over.toLowerCase()} ${name}`,
    noBase:
      "These companies have no period in which all of them have a number, so the table shows the values.",
    /** Says that the companies follow different accounting standards, and which company follows which. */
    standards: (groups: readonly { standard: string; names: readonly string[] }[]): string =>
      `The accounting rules differ, so the numbers are not directly comparable. ${groups.map(({ standard, names }) => `${standard}: ${names.join(", ")}.`).join(" ")}`,
    remarks: {
      no_such_item: (names: readonly string[]): string => `Without this item: ${names.join(", ")}.`,
      no_number: (names: readonly string[]): string => `Without a number for this line: ${names.join(", ")}.`,
      no_period: (names: readonly string[]): string =>
        `Without numbers in these periods: ${names.join(", ")}.`,
      no_index: (names: readonly string[]): string =>
        `No first period = 100, because the first number is not above zero: ${names.join(", ")}.`,
    },
    broken: (names: readonly string[]): string =>
      `The app could not read the numbers of these companies: ${names.join(", ")}.`,
    choose: "Choose at least one company.",
    noCompanies: "Download a company first.",
    noPeriods: "The filings on this device have no such periods for these companies.",
  },
  forecast: {
    /** Names one number for the source panel. */
    name: "Revenue forecast",
    chart: "Revenue by quarter",
    history: "History",
    lengths: { short: "5 years", all: "All" },
    next: "Next quarters",
    quarter: "Quarter",
    value: "Forecast",
    range: "Range (80%)",
    noRange: "No range",
    noError: "No tests",
    methods: "Methods in past tests",
    method: "Method",
    average: "Average error",
    /** Heads the distance to the error of "same as last year", in points of percentage. */
    difference: "Against last year",
    points: (value: string): string => `${value} points`,
    process: "Method chosen each time",
    inUse: "used now",
    names: {
      last_year: "Same as last year",
      last_year_with_change: "Last year with its change",
      holt_winters: "Holt-Winters",
      theta: "Theta",
    },
    /** Which method the forecast uses, and why. */
    chosen: {
      best: (method: string): string =>
        `The forecast uses ${method}, the method with the lowest average error so far.`,
      last_year: "No method has a lower average error than “same as last year”, so the forecast uses it.",
      untested: "There are too few past tests to choose a method, so the forecast uses “same as last year”.",
    },
    result: (tests: number, process: string, lastYear: string): string =>
      `In ${String(tests)} past tests, the method chosen each time missed by ${process} on average, and “same as last year” missed by ${lastYear}.`,
    /** The choice of a method made the forecasts worse. */
    worse: "In this company, choosing a method did not reduce the error.",
    ranges: (count: string): string =>
      `The range is wide enough for at least 80% of the newest past errors, with ${count} errors for each quarter ahead.`,
    between: (least: number, most: number): string => `${String(least)} to ${String(most)}`,
    noRanges: "There are too few past errors for a range.",
    seePast: "The past forecasts below show each error.",
    onlyRevenue: "The methods know only past revenue.",
    tooFew: (found: number, needed: number): string =>
      `A forecast needs ${String(needed)} quarters of revenue above zero without a gap, and the newest filings have ${String(found)}.`,
    past: "Past forecasts",
    ahead: "Quarters ahead",
    all: "All",
    made: "Made on",
    actual: "First reported",
    error: "Error",
    errors: "Error of each method",
    averageRow: "Average",
    how: {
      last_year: "The forecast is the number of the same quarter one year before.",
      last_year_with_change:
        "The forecast is the number of the same quarter one year before, multiplied by 1 plus the average change. The average change compares each of the last four quarters with the same quarter one year before.",
      holt_winters:
        "The method follows the level of the revenue, its trend and its seasons, from the first quarter to the last one. The weights say how fast each of them follows a new number. They are the ones with the smallest error in the known quarters.",
      theta:
        "The method takes the season out of each quarter and smooths the rest, so newer quarters count more. Then it adds the same amount for each quarter ahead and puts the season back.",
    },
    found: "What the method found",
    parameters: {
      change: "Average change",
      level: "Weight of a new quarter in the level",
      trend: "Weight of a new change in the trend",
      season: "Weight of a new year in the seasons",
      damping: "Part of the trend that stays each quarter",
      slope: "Amount added for each quarter",
    },
    known: (day: string): string => `It uses only filings that were public on ${day}.`,
    rangeOf: (low: string, high: string, errors: number): string =>
      `Range (80%): ${low} to ${high}. Its width comes from ${String(errors)} past errors.`,
    noRangeOf: (errors: number): string =>
      errors === 0
        ? "It has no range, because no past error was known."
        : `It has no range, because at least one of the four quarters had too few past errors. This one had ${String(errors)}.`,
    used: "Revenue that the method used",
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
  filings: {
    label: "Filings",
    form: "Report",
    period: "Period to",
    filed: "Filed",
    /** Names of the forms of each regulator. A form without one shows only its code. */
    forms: {
      sec: {
        "10-K": "Annual report",
        "10-K/A": "Annual report, amended",
        "10-Q": "Quarterly report",
        "10-Q/A": "Quarterly report, amended",
      },
      cnbv: {
        "1": "First quarter report",
        "2": "Second quarter report",
        "3": "Third quarter report",
        "4": "Fourth quarter report",
        "4D": "Fourth quarter report, audited",
      },
    },
    all: "All filings",
    dates: (period: string, filed: string): string => `Period to ${period}, filed ${filed}`,
    /** What a screen reader says for the link of a filing. */
    openOf: (form: string, period: string): string => `Open at the SEC, ${form}, ${period}`,
    document: "Document",
    main: "Main document",
    exhibit: (number: string): string => `Exhibit ${number}`,
    sections: "Sections",
    start: "Start of the document",
  },
  source: {
    label: "Source",
    close: "Close",
    back: "Back to the table",
    resize: "Width of the source",
    open: "Open at the SEC",
    /** Names what finds a number in a report that is a data file. */
    file: { tag: "Tag", name: "File", fact: "Fact" },
    filed: (form: string, date: string): string => `${form}, filed ${date}`,
    /** Follows the name of the form. */
    filedOn: (date: string): string => `, filed ${date}`,
    /** How the document writes a number that is shown completely. */
    written: (digits: string, scale: 3 | 6 | 9): string =>
      `${digits} in the document, in ${{ 3: "thousands", 6: "millions", 9: "billions" }[scale]}`,
    trail: "Way to this number",
    formula: "How it is calculated",
    /** What a screen reader says for the signs of a formula. */
    signs: { "+": "plus", "\u2212": "minus", "\u00d7": "times", "\u00f7": "divided by", "=": "equals" },
    /** Names a result that is not a line of the statements. */
    together: "Several lines together",
    averageOf: (name: string): string => `${name}, average`,
    changeOf: (name: string): string => `${name}, change`,
    given: {
      split: "New shares for each old share",
      mistaken_unit: "Correction of the unit",
      days: "Days in the period",
      shares_per_unit: "Shares in one unit",
    },
    givenWhy: {
      split:
        "The company split its shares after the filing with the other number. This step makes that number count the new shares.",
      mistaken_unit: "The filing gives this number in another unit than it says, and this corrects it.",
      days: "The app counts the days of the period, with the first and the last one.",
      shares_per_unit:
        "These shares are only traded as a unit of several shares, and a price is for one unit. The annual report of the company says how many shares a unit has.",
    },
    priceOf: (ticker: string): string => `Price of ${ticker}`,
    coverShares: "Shares on the cover of the filing",
    /** Names the shares of a company counted as units of trade. */
    units: "Units",
    /** Names the value of one class of shares. */
    classOf: (name: string): string => `Class ${name} shares`,
    priceWhy: {
      fails: (reported: string): string =>
        `This is the closing price of the day, as it was then. It comes from the file of the SEC about shares that were not delivered. Each row of the file has the price of the trading day before, and this one is of ${reported}.`,
      holdings: (reports: number, reported: string): string =>
        `This is the closing price of the day, as it was then. It comes from ${reports === 1 ? "the report of one fund" : `the reports of ${String(reports)} funds`} to the SEC about the shares that they owned on ${reported}. The price is the value of the shares divided by their number${reports === 1 ? "" : ", and the app takes the middle one"}.`,
      funds: (agreeing: number, funds: number, reported: string, compared: string | null): string =>
        `Funds tell the SEC what they held on the last day of each month. Funds give the value of a holding in US dollars. This price is the value of the holding of one fund divided by its number of shares or units. ${compared === null ? `A price in another currency uses the exchange rate of the same report. ${String(agreeing)} of ${String(funds)} funds have this price or one very close to it, and this fund is the one in the middle.` : `Each fund chooses the hour of its exchange rate, so the funds are compared in ${compared}, with the rate of each report. ${String(agreeing)} of ${String(funds)} funds have the same price in ${compared} or one very close to it. Of these funds, this one has the price in the middle.`} The SEC got its report on ${reported}. It is not a closing price of an exchange.`,
      typed: "You typed this price. It is only on this device.",
    },
    versions: "Other filings give another number:",
    calculatedFrom: "Calculated from other filings",
    notes: {
      unproven:
        "The parts come from two filings, and no number shows that both use the same basis. The result can be wrong if the company changed how it counts.",
      without_line: (periods: string): string =>
        `The statement does not have this line in some periods, so it counts as zero there: ${periods}.`,
      left_out: (measures: string): string =>
        `The statement does not have these lines, because the company has none or because another line includes them: ${measures}.`,
      year_before_differs:
        "The company restated this number, but not the one of a year before. The two do not have the same basis, so do not compare them directly.",
      quarters_differ:
        "The four quarters do not add up to this number, because they come from filings with other numbers.",
      of_class: (name: string, listed: string): string =>
        `The class ${name} shares have no price, because they are not listed. This uses the price of the class ${listed} shares.`,
    },
    places: {
      matched: "This filing does not mark its numbers. The app found this one by its line, period and value.",
      later: "The original filing does not mark this number. This is a later filing with the same number.",
      statement: "The exact place of the number is not known. This is the document that has it.",
    },
  },
  export: {
    label: "Export",
    csv: "This table as CSV",
    excel: "This table as Excel",
    statements: "All statements as Excel",
    next: "Next quarters as CSV",
    past: "Past forecasts as CSV",
    forecast: "Forecast as Excel",
    saved: (file: string): string => `Exported: ${file}`,
    folder: "Open the folder",
    problems: {
      not_saved:
        "The app could not write the file. Another program may have it open, or the folder may not allow it.",
      no_folder: "The folder did not open.",
    },
    /** The archives of the regulators: the short name and the words for a sentence after "from". */
    archives: {
      sec: {
        name: "SEC EDGAR",
        about: "SEC EDGAR, the public archive of the U.S. Securities and Exchange Commission",
      },
      cnbv: {
        name: "CNBV",
        about: "the reports that companies file with the CNBV, the securities regulator of Mexico",
      },
    },
    /** Below the title of each table in a file. `archives` are the words of the ones that give its numbers. */
    from: (archives: readonly string[], day: string): string => {
      const wrote = `Finance Grimoire wrote this file on ${day}.`;
      return archives.length === 0
        ? wrote
        : `The numbers come from ${archives.join(", and from ")}. ${wrote}`;
    },
    list: "The sheet “Sources” says where each number comes from.",
    typed: "Some numbers use a price that the user typed. That price does not come from the SEC.",
    forecasts: "Finance Grimoire calculated the forecasts from the numbers of the filings.",
    /** Names the accounting standard of the numbers of a table. */
    standard: (name: string): string => `Accounting standard: ${name}.`,
    /** Names the column that says who gives the numbers of a line. */
    origin: "Source",
    /** Who gives the numbers of a line. `archives` are the short names of the regulators. */
    origins: {
      regulator: (archives: readonly string[]): string => new Intl.ListFormat("en-GB").format(archives),
      typed: (archives: readonly string[]): string =>
        archives.length === 0
          ? "A price that the user typed"
          : `${new Intl.ListFormat("en-GB").format(archives)}, with a price that the user typed`,
      forecast: (archives: readonly string[]): string =>
        archives.length === 0
          ? "Finance Grimoire"
          : `Finance Grimoire, from ${new Intl.ListFormat("en-GB").format(archives)}`,
    },
    company: "Company",
    line: "Line",
    unit: "Unit",
    currency: "Currency",
    /** The unit of a percent that is written without its sign: 0.25 is 25%. */
    partOfOne: "part of 1",
    priceOf: (day: string): string => `price of ${day}`,
    low: "Low end of the range (80%)",
    high: "High end of the range (80%)",
    published: "Reported on",
    /** Between the first and the last number of a list. */
    to: "to",
    /** Names of the sheets. A file for Excel allows 31 characters. */
    sheets: {
      income: "Income",
      balance: "Balance",
      cash_flow: "Cash flow",
      ratios: "Ratios",
      valuation: "Valuation",
      reported: "As reported",
      compare: "Compare",
      next: "Next quarters",
      past: "Past forecasts",
      sources: "Sources",
    },
    sources: {
      about:
        "Each number of the other sheets has a line here, and so has each number that it was calculated from. The numbers in square brackets are lines of this list.",
      heads: {
        number: "No.",
        sheet: "Sheet",
        cell: "Cell",
        words: "Words of the company",
        start: "First day",
        end: "Last day",
        value: "Exact value",
        kind: "Kind",
        form: "Form",
        filed: "Filed",
        tag: "Tag",
        page: "Page or data file",
        remarks: "Remarks",
      },
      /** Names the place of a number in a filing without pages. */
      fileOf: (file: string, fact: string | null): string => (fact === null ? file : `${file}, fact ${fact}`),
      kinds: {
        reported: "In a filing",
        calculated: "Calculated",
        price: "Price",
        forecast: "Forecast",
        given: "Other",
        none: "No number",
      },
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
    source: "Data source",
    noSource: "This build has no data source, so it cannot download companies.",
    /** Says which servers the app talks to. */
    contacts: (hosts: readonly string[]): string =>
      `To get data, the app contacts only ${new Intl.ListFormat("en").format(hosts)}. They see the network address of this device and which files it downloads, and nothing else about you.`,
    about: "About",
    version: (version: string): string => `Finance Grimoire ${version}`,
    advice: "Finance Grimoire gives data and explanations, not investment advice.",
    credit:
      "The numbers come from the filings that companies send to the regulators of their countries: the SEC in the United States and the CNBV in Mexico. The regulators do not take part in this app.",
    license: "The app is free software under the GNU Affero General Public License, version 3.",
    licenses: "Licenses",
    noLicenses: "The licenses cannot be read.",
  },
  keys: {
    title: "Keyboard shortcuts",
    close: "Close",
    move: "Move in a table",
    check: "Check a number",
    pick: "Add a line of the table to the chart, or remove it",
    choose: "Choose several cells",
    copy: "Copy the chosen cells",
    escape: "Close the menu or the source panel",
    tabs: "Choose a part of a company",
    search: "Search a company",
    export: "Export",
    back: "Back",
    list: "Keyboard shortcuts",
    names: {
      arrows: "Arrows",
      enter: "Enter",
      space: "Space",
      shift: "Shift",
      control: "Ctrl",
      oneToFive: "1 to 5",
      alt: "Alt",
      left: "Left",
      escape: "Esc",
    },
  },
  problems: {
    data: "The data on this device cannot be read.",
    address: "The browser did not open.",
    page: "This page cannot be read on this device. The link to the SEC opens the original.",
    retry: "Try again",
    source: "The source of this number cannot be read.",
  },
  preparing: "Preparing the table",
  explanations,
};

/** What every language has to provide. */
export type Texts = typeof en;

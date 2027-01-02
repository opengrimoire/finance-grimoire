import {
  array,
  boolean,
  type Infer,
  integer,
  nullable,
  object,
  oneOf,
  pair,
  type Schema,
  SchemaError,
  string,
  text,
  variant,
} from "./schema";

const date = text(/^\d{4}-\d{2}-\d{2}$/u, "a date");
const decimal = text(/^-?\d+(?:\.\d+)?$/u, "a number");
const id = text(/^[a-z][a-z0-9-]*$/u, "an identifier");
const moment = text(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?Z$/u, "a moment");

/** The main statements, in their usual order. */
export const STATEMENTS = ["income", "balance", "cash_flow"] as const;
export type StatementName = (typeof STATEMENTS)[number];

const period = object({ end: date, start: nullable(date) });

/** Where filings are published: the regulator of the United States and the one of Mexico. */
export const SOURCES = ["sec", "cnbv"] as const;
export type SourceName = (typeof SOURCES)[number];

const filingKey = object({
  source: oneOf(...SOURCES),
  /** Number of the filer at the SEC. A filing of another source has none. */
  cik: nullable(integer),
  accession: string,
  form: string,
  filed: date,
});

const place = object({
  kind: oneOf("inline", "matched", "later", "statement"),
  accession: string,
  document: string,
  anchor: nullable(string),
});

const source = object({
  filing: filingKey,
  namespace: string,
  tag: string,
  place,
  /** Words of the company for the number, if a line of its statements has it. */
  label: nullable(string),
  /** Power of ten that the document leaves out. */
  scale: integer,
  /** The filing gives the number with the opposite sign. */
  negated: boolean,
});

/** How a number is calculated from its inputs. */
const FORMULAS = ["difference", "sum", "product", "quotient", "change", "average"] as const;
export type FormulaName = (typeof FORMULAS)[number];

/** What a user must know about a number to judge it. */
const note = variant("name", {
  unproven: object({ name: oneOf("unproven"), filings: array(string) }),
  without_line: object({ name: oneOf("without_line"), periods: array(period) }),
  left_out: object({ name: oneOf("left_out"), measures: array(string) }),
  /** `by` is how much the restatement changed the number, if that is known. */
  year_before_differs: object({
    name: oneOf("year_before_differs"),
    filings: array(string),
    by: nullable(decimal),
  }),
  quarters_differ: object({ name: oneOf("quarters_differ") }),
  /** The number is about one class of shares. `listed` is the class whose price it uses, if it has none. */
  of_class: object({ name: oneOf("of_class"), class: string, listed: nullable(string) }),
});
export type Note = Infer<typeof note>;

/** What every number from the statements has. */
interface FromStatements {
  readonly value: string;
  readonly unit: string;
  readonly period: Period;
  readonly notes: readonly Note[];
  /** Other values that filings gave for the same number, with the oldest first. */
  readonly versions: readonly Figure[];
}

/** A number that a filing has. */
export interface Reported extends FromStatements {
  readonly state: "reported";
  readonly decimals: number | null;
  readonly source: Source;
}

/** A number calculated from others. Each input can be checked too. */
export interface Calculated extends FromStatements {
  readonly state: "calculated";
  readonly formula: FormulaName;
  /** Standardized measure that it is, if any. */
  readonly measure: string | null;
  readonly inputs: readonly Figure[];
}

/** A quarter of a fiscal year of the company. */
const quarter = object({ year: integer, quarter: integer });
export type Quarter = Infer<typeof quarter>;

/** The methods of the forecast, in the order in which every list has them. */
export const METHODS = ["last_year", "last_year_with_change", "holt_winters", "theta"] as const;
export type MethodName = (typeof METHODS)[number];

/** The numbers that a method finds in the quarters. */
const parameters = array(pair(oneOf("change", "level", "trend", "season", "damping", "slope"), decimal));
export type Parameters = Infer<typeof parameters>;

/** Where 8 of 10 real numbers should be. */
const range = object({ low: decimal, high: decimal });
export type Range = Infer<typeof range>;

/** What a method expects for a quarter. */
export interface Forecast {
  readonly state: "forecast";
  readonly value: string;
  readonly unit: string;
  /** About the time of the quarter. Its real end is not known. */
  readonly period: Period;
  readonly quarter: Quarter;
  /** Day of the newest filing that it uses. */
  readonly day: string;
  readonly method: MethodName;
  readonly parameters: Parameters;
  /** Nothing if there are too few past errors. */
  readonly range: Range | null;
  /** Past errors that the range uses. Without a range, all that there are. */
  readonly errors: number;
  /** The quarters that the method used. The oldest is first. */
  readonly inputs: readonly Figure[];
}

/** A calculation without a result. */
export interface NoResult {
  readonly state: "no_result";
  readonly period: Period;
  /** Why there is no number. */
  readonly cause: Cause;
  /** Nothing if there was not enough to calculate with. */
  readonly formula: FormulaName | null;
  readonly measure: string | null;
  readonly inputs: readonly Figure[];
}

const missing = {
  state: oneOf("missing"),
  reason: oneOf(
    "not_reported",
    "incomplete",
    "basis_changed",
    "currency_changed",
    "not_derivable",
    "no_price",
  ),
};
const meaningless = { state: oneOf("meaningless"), reason: oneOf("negative_base", "small_change") };
const notApplicable = { state: oneOf("not_applicable"), reason: oneOf("no_such_item") };

/** Why there is no number. */
const cause = variant("state", {
  missing: object(missing),
  meaningless: object(meaningless),
  not_applicable: object(notApplicable),
});
export type Cause = Infer<typeof cause>;

/** Where the price of a day comes from. */
const priceOrigin = variant("name", {
  /** A file about shares that were not delivered, with the price of the day before each row. */
  fails: object({ name: oneOf("fails"), address: string, reported: date }),
  /** Reports of funds about what they own at the end of a quarter. The price is the middle one. */
  holdings: object({ name: oneOf("holdings"), address: string, reported: date, reports: integer }),
  /**
   * Reports of funds about what they held at the end of a month. The price is the one of the fund in the middle
   * of those that agree, and `reported` is the day of its report. It is not a closing price of an exchange.
   * `compared_in` is the currency in which the funds agree, if it is not the currency of the price.
   */
  funds: object({
    name: oneOf("funds"),
    address: string,
    reported: date,
    agreeing: integer,
    funds: integer,
    compared_in: nullable(string),
  }),
  typed: object({ name: oneOf("typed") }),
});
export type PriceOrigin = Infer<typeof priceOrigin>;

const simpleFigure = variant("state", {
  price: object({
    state: oneOf("price"),
    value: decimal,
    unit: string,
    period,
    ticker: string,
    origin: priceOrigin,
  }),
  given: object({
    state: oneOf("given"),
    value: decimal,
    unit: string,
    period,
    origin: oneOf("split", "mistaken_unit", "days", "shares_per_unit"),
    /** Page that proves it, if it needs one. */
    address: nullable(string),
  }),
  missing: object({ ...missing, period }),
  meaningless: object({ ...meaningless, period }),
  not_applicable: object({ ...notApplicable, period }),
});

/** A number that can be shown, with its source, or the reason why it is missing. */
export type Figure = Infer<typeof simpleFigure> | Reported | Calculated | Forecast | NoResult;

/** The inputs have the same type, so the reader is found only when it is needed. */
const figures: Schema<readonly Figure[]> = (value, path) => array(figure)(value, path);

type Nested = Reported | Calculated | Forecast | NoResult;

/** Makes the reader of a figure that has other figures. The reader of its lists decides how they are written. */
const nestedOf = (figures: Schema<readonly Figure[]>): Schema<Nested> =>
  variant("state", {
    reported: object({
      state: oneOf("reported"),
      value: decimal,
      unit: string,
      period,
      decimals: nullable(integer),
      source,
      notes: array(note),
      versions: figures,
    }),
    calculated: object({
      state: oneOf("calculated"),
      value: decimal,
      unit: string,
      period,
      formula: oneOf(...FORMULAS),
      measure: nullable(string),
      inputs: figures,
      notes: array(note),
      versions: figures,
    }),
    forecast: object({
      state: oneOf("forecast"),
      value: decimal,
      unit: string,
      period,
      quarter,
      day: date,
      method: oneOf(...METHODS),
      parameters,
      range: nullable(range),
      errors: integer,
      inputs: figures,
    }),
    no_result: object({
      state: oneOf("no_result"),
      period,
      cause,
      formula: nullable(oneOf(...FORMULAS)),
      measure: nullable(string),
      inputs: figures,
    }),
  });

const nestedFigure = nestedOf(figures);

/** States of figures that have other figures. */
const NESTED: ReadonlySet<unknown> = new Set(["reported", "calculated", "forecast", "no_result"]);

const figure: Schema<Figure> = (value, path) =>
  isNested(value) ? nestedFigure(value, path) : simpleFigure(value, path);

const untouched: Schema<unknown> = (value) => value;
const severalFigures = object({ figures: array(untouched), wanted: array(integer) });

/**
 * Reads figures that share their inputs. Each different figure comes once, and names the figures inside it by
 * their position in the list before it. The same figure is the same object in the answer.
 */
const several: Schema<readonly Figure[]> = (value, path) => {
  const { figures: all, wanted } = severalFigures(value, path);
  const done: Figure[] = [];
  const at: Schema<Figure> = (position, where) => {
    const found = done[integer(position, where)];
    if (!found) throw new SchemaError(where, "the position of an earlier figure");
    return found;
  };
  const inside = nestedOf(array(at));
  for (const [index, one] of all.entries()) {
    const where = `${path}.figures[${String(index)}]`;
    done.push(isNested(one) ? inside(one, where) : simpleFigure(one, where));
  }
  return array(at)(wanted, `${path}.wanted`);
};

function isNested(value: unknown): boolean {
  return typeof value === "object" && value !== null && "state" in value && NESTED.has(value.state);
}

/** What a table shows of a number. Its source is asked for when the user checks it. */
const shown = variant("state", {
  reported: object({ state: oneOf("reported"), value: decimal, unit: string, restated: boolean }),
  calculated: object({ state: oneOf("calculated"), value: decimal, unit: string, restated: boolean }),
  given: object({ state: oneOf("given"), value: decimal, unit: string }),
  forecast: object({ state: oneOf("forecast"), value: decimal, unit: string }),
  missing: object(missing),
  meaningless: object(meaningless),
  not_applicable: object(notApplicable),
});

/** Which part of a fiscal year a column covers. */
const span = variant("kind", {
  quarter: object({ kind: oneOf("quarter"), quarter: integer }),
  last_twelve_months: object({ kind: oneOf("last_twelve_months"), quarter: integer }),
  year: object({ kind: oneOf("year") }),
});
export type Span = Infer<typeof span>;

/** Kinds of columns that a statement can have. */
export const PERIODS = ["quarters", "years", "last_twelve_months"] as const;
export type PeriodsName = (typeof PERIODS)[number];

const heading = object({
  year: integer,
  span,
  period,
  /** Day on which the first report of the period became public, if that report is here. */
  published: nullable(date),
});

const standardStatement = object({
  /** The oldest period is first. */
  columns: array(heading),
  rows: array(object({ measure: string, cells: array(shown) })),
});

const summary = object({
  /** The newest quarter. */
  last: heading,
  /** Accounting standard of the newest filing, for example `ifrs`. */
  standard: string,
  /** Revenue of the newest twelve months. */
  revenue: figure,
  /** The part by which it changed in a year. */
  change: nullable(figure),
});

const worth = object({
  /** Symbols of the listed shares, in their usual order. */
  tickers: array(string),
  /** Day of the newest prices of the SEC. A typed price must be of a later one. */
  sec_day: nullable(date),
  /** One for each symbol, or none without any price. */
  prices: array(figure),
  /** Shares in one unit of trade of each symbol, in the order of the symbols. A price is for one unit. */
  shares_per_unit: array(integer),
  /** Currency of a price that the user types. */
  currency: string,
  /** Value of all shares, if there is a price. */
  value: nullable(figure),
});

const valuation = object({
  statement: standardStatement,
  /** Day of the price of each column. A column without a price has none. */
  days: array(nullable(date)),
  /** The newest 12 months with the price that counts now, if the company has 12 months. */
  now: nullable(
    object({
      heading,
      day: nullable(date),
      /** The user typed the price. */
      typed: boolean,
      cells: array(shown),
    }),
  ),
});

const ready = object({
  state: oneOf("ready"),
  /** Day of the newest filing that the forecast uses. */
  day: date,
  unit: string,
  /** The method that missed by the least so far. */
  method: oneOf(...METHODS),
  parameters,
  /** The quarters that the method used. The oldest is first. */
  quarters: array(pair(quarter, decimal)),
  /** The next quarters. */
  ahead: array(object({ quarter, value: decimal, range: nullable(range), errors: integer })),
  /** Average error of each method in the tests, as a part of the real number. */
  scores: array(object({ method: oneOf(...METHODS), error: nullable(decimal) })),
  /** Average error of the whole process, with the choice of the method. */
  error: nullable(decimal),
  /** Every forecast of the past whose real number is known. */
  tests: array(
    object({
      day: date,
      quarter,
      /** Quarters ahead, from 1. */
      step: integer,
      method: oneOf(...METHODS),
      forecast: decimal,
      /** The number as it first became public. */
      actual: decimal,
      published: date,
      error: decimal,
      /** The same error for each method, in the order of `METHODS`. */
      errors: array(decimal),
      range: nullable(range),
      known_errors: integer,
    }),
  ),
});

/** The forecast of the revenue, or why there is none. */
const outlook = variant("state", {
  ready,
  none: object({
    state: oneOf("none"),
    reason: oneOf("too_few_quarters"),
    found: integer,
    needed: integer,
  }),
});

/** Leads from a number in a table to its source. */
export interface FigureKey {
  readonly year: number;
  readonly span: Span;
  readonly measure: string;
}

/** A number of a table without its source, but with the way to it. */
export type KeyedNumber = Infer<typeof shown> & { readonly key: FigureKey };

/** Everything that the interface can show as a number. A number alone is not enough. */
export type Showable = Figure | KeyedNumber;

/** Tells why there is no number. */
export function causeOf(figure: Exclude<Showable, { readonly value: string }>): Cause {
  return figure.state === "no_result" ? figure.cause : figure;
}

const reportedStatement = object({
  filing: filingKey,
  title: string,
  periods: array(period),
  rows: array(object({ label: string, depth: integer, total: boolean, figures: array(figure) })),
});

const filing = object({
  source: oneOf(...SOURCES),
  /** Number of the filer at the SEC. A filing of another source has none. */
  cik: nullable(integer),
  accession: string,
  form: string,
  filed: date,
  period: date,
  documents: array(object({ name: string, type: string, url: string, sha256: string, size: integer })),
});

const section = object({
  /** Name in the table of contents, in the words of the company. */
  label: string,
  /** Name of the place in the page where the section starts. */
  place: string,
});

/** Why the app could not get new data. */
const PROBLEMS = [
  "no_source",
  "other_app",
  "connection",
  "server",
  "expired",
  "older",
  "signature",
  "newer_app",
  "content",
  "disk",
  "space",
  "revoked",
  "damaged",
] as const;
export type Problem = (typeof PROBLEMS)[number];

const listState = object({
  /** The list on this device, if there is one. */
  list: nullable(object({ version: integer, expires: moment, expired: boolean, revoked: boolean })),
  /** What happened at the last try to get a new list. */
  problem: nullable(oneOf(...PROBLEMS)),
});

/** What happens with a company now. A failed download goes on from where it stopped. */
const step = variant("name", {
  idle: object({ name: oneOf("idle") }),
  waiting: object({ name: oneOf("waiting") }),
  downloading: object({ name: oneOf("downloading") }),
  failed: object({ name: oneOf("failed"), problem: oneOf(...PROBLEMS) }),
});

/** What the numbers of a company can be compared with: a second reading of its reports, one of only its annual reports, or only each other. */
export const COMPARISONS = ["second_reading", "annual_reading", "own_numbers"] as const;
export type Comparison = (typeof COMPARISONS)[number];

/** Names and facts that the rules of the app have for a company. */
const profile = object({
  name: string,
  /** Country of its exchange, with the two letters of ISO 3166. */
  country: string,
  tickers: array(string),
  exchange: string,
  /** Month in which its fiscal year ends, from 1 to 12. */
  fiscal_year_end_month: integer,
  industry: object({ en: string, es: string }),
  /** What its numbers were compared with before they were published. */
  comparison: oneOf(...COMPARISONS),
});

/** A company of the list or of this device. */
const companyStatus = object({
  id,
  /** Nothing for a company that this version of the app does not know yet. */
  profile: nullable(profile),
  /** It can be opened. */
  ready: boolean,
  /** Bytes that a download brings. It is zero when this device has everything. */
  size: integer,
  /** Bytes of them that are already here. */
  done: integer,
  /** Bytes that its files take on this device. */
  used: integer,
  /** Changes when the same question can get another answer: with the files of the company and with the rules. */
  revision: string,
  step,
});

export const THEMES = ["system", "light", "dark"] as const;
export type Theme = (typeof THEMES)[number];
/** Languages of the interface. */
export const LANGUAGES = ["en", "es"] as const;
export type Language = (typeof LANGUAGES)[number];

const preferences = object({
  theme: oneOf(...THEMES),
  language: nullable(oneOf(...LANGUAGES)),
  /** Part of the width that the source panel takes, in percent. */
  panel_share: nullable(integer),
  /** Whether the tables have their chart above them. */
  chart_band: nullable(boolean),
  /** The choices are still there the next time. */
  kept: boolean,
});

const about = object({
  version: string,
  /** Nothing for a build that cannot download anything. */
  source: nullable(
    object({
      address: string,
      /** Hosts that the app asks for data. */
      hosts: array(string),
    }),
  ),
});

/** Where a place is inside a page. */
const position = object({
  /** Part of the page, from 1. */
  part: integer,
  /** The page does not have the place, so the part is the first one. */
  lost: boolean,
});

/** One choice of the user. */
export type Setting =
  | { readonly name: "theme"; readonly value: Theme }
  | { readonly name: "language"; readonly value: Language }
  | { readonly name: "panel_share"; readonly value: number }
  | { readonly name: "chart_band"; readonly value: boolean };

/** Readers for the answer of each command. */
export const ANSWERS = {
  refresh_list: listState,
  companies: array(companyStatus),
  filings: array(filing),
  reported_statement: nullable(reportedStatement),
  recent_companies: array(id),
  page_part: position,
  page_sections: array(section),
  summary: nullable(summary),
  statement: standardStatement,
  ratios: standardStatement,
  valuation,
  figure: nullable(figure),
  figure_now: nullable(figure),
  figures: several,
  figures_now: several,
  outlook_figures: several,
  worth,
  forecast: outlook,
  forecast_figure: nullable(figure),
  revenue_on: nullable(figure),
  preferences,
  about,
  save_export: nullable(string),
};

export type CompanyStatus = Infer<typeof companyStatus>;
export type ListState = Infer<typeof listState>;
export type About = Infer<typeof about>;
export type Preferences = Infer<typeof preferences>;
export type Period = Infer<typeof period>;
export type Place = Infer<typeof place>;
export type Source = Infer<typeof source>;
export type StandardStatement = Infer<typeof standardStatement>;
export type Heading = Infer<typeof heading>;
export type Summary = Infer<typeof summary>;
export type Worth = Infer<typeof worth>;
export type Valuation = Infer<typeof valuation>;
export type Outlook = Infer<typeof outlook>;
export type ReadyOutlook = Infer<typeof ready>;
export type PastForecast = ReadyOutlook["tests"][number];
export type ReportedStatement = Infer<typeof reportedStatement>;
export type Section = Infer<typeof section>;
export type Filing = Infer<typeof filing>;

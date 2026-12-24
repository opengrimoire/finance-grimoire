import {
  array,
  boolean,
  type Infer,
  integer,
  nullable,
  object,
  oneOf,
  type Schema,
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

const filingKey = object({ cik: integer, accession: string, form: string, filed: date });

const place = object({
  kind: oneOf("inline", "matched", "later", "statement"),
  accession: string,
  document: string,
  anchor: nullable(string),
});

const source = object({ filing: filingKey, namespace: string, tag: string, place });

/** How a number is calculated from its inputs. */
const FORMULAS = ["difference", "sum", "product", "quotient"] as const;
export type FormulaName = (typeof FORMULAS)[number];

/** A number calculated from others. Each input can be checked too. */
export interface Calculated {
  readonly state: "calculated";
  readonly value: string;
  readonly unit: string;
  readonly period: Period;
  readonly formula: FormulaName;
  /** Standardized measure that it is, if any. */
  readonly measure: string | null;
  readonly inputs: readonly Figure[];
}

const simpleFigure = variant("state", {
  reported: object({
    state: oneOf("reported"),
    value: decimal,
    unit: string,
    period,
    decimals: nullable(integer),
    source,
  }),
  given: object({
    state: oneOf("given"),
    value: decimal,
    unit: string,
    period,
    origin: oneOf("split", "mistaken_unit"),
    address: string,
  }),
  missing: object({
    state: oneOf("missing"),
    period,
    reason: oneOf("not_reported", "incomplete", "basis_changed", "not_derivable"),
  }),
  meaningless: object({ state: oneOf("meaningless"), period, reason: oneOf("negative_base") }),
  not_applicable: object({ state: oneOf("not_applicable"), period, reason: oneOf("no_such_item") }),
});

/** A number that can be shown, with its source, or the reason why it is missing. */
export type Figure = Infer<typeof simpleFigure> | Calculated;

const calculated: Schema<Calculated> = object({
  state: oneOf("calculated"),
  value: decimal,
  unit: string,
  period,
  formula: oneOf(...FORMULAS),
  measure: nullable(string),
  // The inputs have the same type, so the reader is found only when it is needed.
  inputs: (value, path) => array(figure)(value, path),
});

const figure: Schema<Figure> = (value, path) =>
  isCalculated(value) ? calculated(value, path) : simpleFigure(value, path);

function isCalculated(value: unknown): boolean {
  return typeof value === "object" && value !== null && "state" in value && value.state === "calculated";
}

const reportedStatement = object({
  filing: filingKey,
  title: string,
  periods: array(period),
  rows: array(object({ label: string, depth: integer, total: boolean, figures: array(figure) })),
});

const filing = object({
  cik: integer,
  accession: string,
  form: string,
  filed: date,
  period: date,
  documents: array(object({ name: string, type: string, url: string, sha256: string, size: integer })),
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

/** A company of the list or of this device. */
const companyStatus = object({
  id,
  /** It can be opened. */
  ready: boolean,
  /** Bytes that a download brings. It is zero when this device has everything. */
  size: integer,
  /** Bytes of them that are already here. */
  done: integer,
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
  /** The choices are still there the next time. */
  kept: boolean,
});

/** One choice of the user. */
export type Setting =
  | { readonly name: "theme"; readonly value: Theme }
  | { readonly name: "language"; readonly value: Language }
  | { readonly name: "panel_share"; readonly value: number };

/** Readers for the answer of each command. */
export const ANSWERS = {
  refresh_list: listState,
  companies: array(companyStatus),
  filings: array(filing),
  reported_statements: array(reportedStatement),
  preferences,
};

export type CompanyStatus = Infer<typeof companyStatus>;
export type ListState = Infer<typeof listState>;
export type Preferences = Infer<typeof preferences>;
export type Period = Infer<typeof period>;
export type Place = Infer<typeof place>;
export type Source = Infer<typeof source>;
export type ReportedStatement = Infer<typeof reportedStatement>;
export type Filing = Infer<typeof filing>;

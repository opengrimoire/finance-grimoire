import {
  array,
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

/** A number calculated from others. Each input can be checked too. */
export interface Calculated {
  readonly state: "calculated";
  readonly value: string;
  readonly unit: string;
  readonly period: Period;
  readonly formula: "difference" | "sum";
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
  missing: object({ state: oneOf("missing"), period, reason: oneOf("not_reported") }),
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
  formula: oneOf("difference", "sum"),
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
  rows: array(object({ label: string, depth: integer, figures: array(figure) })),
});

const filing = object({
  cik: integer,
  accession: string,
  form: string,
  filed: date,
  period: date,
  documents: array(object({ name: string, type: string, url: string, sha256: string, size: integer })),
});

/** Readers for the answer of each command. */
export const ANSWERS = {
  companies: array(id),
  filings: array(filing),
  reported_statements: array(reportedStatement),
};

export type Period = Infer<typeof period>;
export type Place = Infer<typeof place>;
export type Source = Infer<typeof source>;
export type ReportedStatement = Infer<typeof reportedStatement>;
export type Filing = Infer<typeof filing>;

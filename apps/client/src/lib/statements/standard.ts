import {
  type Heading,
  type KeyedNumber,
  PERIODS,
  type PeriodsName,
  type StandardStatement,
  type StatementName,
  STATEMENTS,
  type Valuation,
} from "$lib/backend";
import { type Format, sizeOf } from "$lib/format/format";
import type { ChartColumn } from "$lib/chart/chart";
import { type Column, figuresOf, type Row } from "$lib/table/table";
import type { Texts } from "$lib/texts/en";
import type { TableContent } from "./reported";

/** A table with the same lines for every company. */
export type TableName = StatementName | "ratios" | "valuation";

/** Returns the name of a table. */
export const tableLabel = (table: TableName, { company, statements }: Texts): string =>
  table === "ratios" || table === "valuation" ? company.tabs[table] : statements[table];

/** Says which lines of a table do not cover the period of their column. */
export function periodsNote(table: TableName, periods: PeriodsName, { company }: Texts): string | undefined {
  if (table === "valuation") return company.pricedPeriods;
  return table === "ratios" && periods === "quarters" ? company.ratioPeriods : undefined;
}

interface Line {
  readonly measure: string;
  readonly depth: number;
  readonly total?: boolean;
  readonly question?: boolean;
}

const line = (measure: string): Line => ({ measure, depth: 0 });
const total = (measure: string): Line => ({ measure, depth: 0, total: true });
const parts = (...measures: readonly string[]): Line[] => measures.map((measure) => ({ measure, depth: 1 }));
/** A question, and the lines that answer it. Its key is also the key of its texts. */
const group = (question: string, ...measures: readonly string[]): Line[] => [
  { measure: question, depth: 0, question: true },
  ...measures.map(line),
];

/** Order and form of the lines. The rules of the core say what each line means. */
const LAYOUT: Readonly<Record<TableName, readonly Line[]>> = {
  income: [
    line("revenue"),
    ...parts("cost_of_revenue"),
    total("gross_profit"),
    ...parts("research_and_development", "selling_general_and_administrative", "other_operating_expenses"),
    total("operating_income"),
    ...parts("interest_expense", "other_non_operating_income"),
    total("income_before_tax"),
    ...parts("income_tax", "other_income_after_tax"),
    total("income_from_continuing_operations"),
    ...parts("income_from_discontinued_operations"),
    total("net_income"),
    ...parts("income_of_minority_owners"),
    total("net_income_to_parent"),
    ...parts("preferred_dividends"),
    total("net_income_to_common"),
    line("ebit"),
    line("ebitda"),
    line("earnings_per_share"),
    line("diluted_earnings_per_share"),
    line("dividends_per_share"),
    line("average_shares"),
    line("diluted_average_shares"),
  ],
  balance: [
    ...parts("cash", "short_term_investments", "receivables", "inventories", "other_current_assets"),
    total("current_assets"),
    ...parts("property_plant_and_equipment", "long_term_investments", "goodwill", "intangible_assets"),
    ...parts("other_non_current_assets"),
    total("assets"),
    ...parts("payables", "short_term_debt", "other_current_liabilities"),
    total("current_liabilities"),
    ...parts("long_term_debt", "other_non_current_liabilities"),
    total("liabilities"),
    line("temporary_equity"),
    ...parts("equity_of_parent", "equity_of_minority_owners"),
    total("total_equity"),
    total("liabilities_and_equity"),
    line("total_debt"),
    line("net_debt"),
    line("invested_capital"),
    line("preferred_equity"),
    line("shares_outstanding"),
  ],
  cash_flow: [
    line("net_income"),
    ...parts("depreciation_and_amortization", "share_based_compensation", "other_operating_cash_flow"),
    total("operating_cash_flow"),
    ...parts("capital_expenditure", "acquisitions", "other_investing_cash_flow"),
    total("investing_cash_flow"),
    ...parts("dividends_paid"),
    { measure: "preferred_dividends_paid", depth: 2 },
    ...parts("share_repurchases", "net_borrowing", "other_financing_cash_flow"),
    total("financing_cash_flow"),
    ...parts("exchange_effect", "other_change_in_cash"),
    total("change_in_cash"),
    line("free_cash_flow"),
  ],
  ratios: [
    ...group("liquidity", "current_ratio", "quick_ratio", "cash_ratio"),
    ...group("activity", "days_of_inventory", "days_of_receivables", "days_of_payables"),
    line("cash_conversion_cycle"),
    line("asset_turnover"),
    ...group("profitability", "gross_margin", "operating_margin", "net_margin"),
    line("return_on_assets"),
    line("return_on_equity"),
    line("return_on_invested_capital"),
    ...group("debt", "debt_to_equity", "debt_to_assets", "net_debt_to_ebitda", "interest_coverage"),
    ...group("leverage", "operating_leverage", "financial_leverage", "total_leverage"),
  ],
  valuation: [
    ...group("value", "market_value", "enterprise_value"),
    ...group("multiples", "price_to_earnings", "price_to_sales", "price_to_book"),
    line("enterprise_value_to_ebitda"),
    ...group("yields", "free_cash_flow_yield", "dividend_yield"),
  ],
};

export const measuresOf = (...tables: readonly TableName[]): ReadonlySet<string> =>
  new Set(
    tables.flatMap((table) =>
      LAYOUT[table].flatMap(({ measure, question }) => (question === true ? [] : [measure])),
    ),
  );

/** Measures and ratios that this version of the app can put in order. */
export const KNOWN_MEASURES = measuresOf(...STATEMENTS);
export const KNOWN_RATIOS = measuresOf("ratios", "valuation");

/** Every ratio with a price is over 12 months, so the quarters and the 12 months have the same numbers. */
const PRICED_PERIODS = ["quarters", "years"] as const;

/** Returns the kinds of periods that a table has. */
export const periodsOf = (table: TableName): readonly [PeriodsName, ...PeriodsName[]] =>
  table === "valuation" ? PRICED_PERIODS : PERIODS;

/** Key of the column with the price that counts now. */
export const NOW = "now";

const QUARTERS = 4;

/** Names a period of a company. */
export const columnKey = ({ year, span }: Heading): string =>
  `${String(year)} ${span.kind} ${"quarter" in span ? String(span.quarter) : ""}`.trim();

/** Counts the quarters from the year zero to the end of a period. */
const placeOf = ({ year, span }: Heading): number =>
  year * QUARTERS + ("quarter" in span ? span.quarter : QUARTERS);

/** Returns the label of a measure, a ratio or a named part of one. New rules can bring a measure that this version of the app does not know. */
export function measureLabel(measure: string, texts: Texts): string {
  const words = measure.replaceAll("_", " ");
  const { measures, ratios, ratioParts } = texts;
  return (
    measures[measure] ??
    ratios[measure] ??
    ratioParts[measure] ??
    words.charAt(0).toUpperCase() + words.slice(1)
  );
}

function columnOf(
  heading: Heading,
  table: TableName,
  { quarters, columnPeriods }: Texts,
  format: Format,
): Column {
  const { year, span, period } = heading;
  const key = columnKey(heading);
  const day = format.date(period.end);
  if (span.kind === "year") return { key, over: day, name: String(year) };
  // What a company has at the end of twelve months is what it has at the end of the quarter.
  if (span.kind === "last_twelve_months" && table !== "balance")
    return { key, over: columnPeriods.twelveMonths, name: day };
  return { key, over: day, name: quarters.name(span.quarter, year) };
}

type Cells = StandardStatement["rows"][number]["cells"];

/** What a table with prices has besides its numbers. */
type Prices = Pick<Valuation, "days" | "now">;

/** The column of a price has the day of the price above, because that day is not the end of the period. */
function pricedColumn(column: Column, day: string | null | undefined, texts: Texts, format: Format): Column {
  // The name of a quarter or a year already says when it ends, more or less.
  return { ...column, over: day ? format.date(day) : texts.valuation.noPrice };
}

/**
 * Prepares a statement or the ratios, with the lines that are the same for every company.
 *
 * @param years - How many years to show, counted back from the newest period, or none for all.
 * @param prices - The day of the price of each column, and the last column with the price of now.
 */
export function standardTable(
  content: StandardStatement,
  table: TableName,
  years: number | undefined,
  texts: Texts,
  format: Format,
  prices?: Prices,
): TableContent<KeyedNumber> {
  const newest = Math.max(...content.columns.map(placeOf));
  const first = years === undefined ? -Infinity : newest - years * QUARTERS + 1;
  const shown = content.columns.flatMap((heading, index) =>
    placeOf(heading) >= first ? [{ heading, index }] : [],
  );
  const columns = shown.map(({ heading, index }) => {
    const column = columnOf(heading, table, texts, format);
    return prices ? pricedColumn(column, prices.days[index], texts, format) : column;
  });
  // Without any price, a column for the newest one says nothing.
  const now = prices?.now?.day ? prices.now : undefined;
  if (now) {
    const name = now.typed ? texts.valuation.typedPrice : texts.valuation.latestPrice;
    columns.push(pricedColumn({ key: NOW, name }, now.day, texts, format));
  }

  const found = new Map(
    content.rows.map(({ measure, cells }, row) => {
      const keyed = (cell: Cells[number] | undefined, { year, span }: Heading): KeyedNumber[] =>
        cell ? [{ ...cell, key: { year, span, measure } }] : [];
      const figures = shown.flatMap(({ heading, index }) => keyed(cells[index], heading));
      return [measure, now ? [...figures, ...keyed(now.cells[row], now.heading)] : figures];
    }),
  );
  const others = [...found.keys()]
    .filter((measure) => !KNOWN_MEASURES.has(measure) && !KNOWN_RATIOS.has(measure))
    .map(line);
  const rows = [...LAYOUT[table], ...others].flatMap((one): Row<KeyedNumber>[] => {
    const { measure, depth, total: isTotal } = one;
    if (one.question === true) {
      const question = texts.questions[measure];
      return question
        ? [{ key: measure, label: question.asks, note: question.name, depth, figures: [] }]
        : [];
    }
    const figures = found.get(measure);
    return figures
      ? [{ key: measure, label: measureLabel(measure, texts), depth, total: isTotal, figures }]
      : [];
  });
  return { columns, rows, scale: sizeOf(rows.flatMap(figuresOf)) };
}

/** Places the columns of a table on the axis of a chart. A year stands below its first quarter. */
export function timeline(
  columns: readonly Column[],
  headingOf: (column: string) => Heading | undefined,
  { columnPeriods }: Texts,
): ChartColumn[] {
  let last = 0;
  return columns.map(({ key, over, name }) => {
    const heading = key === NOW ? undefined : headingOf(key);
    // The price that counts now comes after the newest period.
    last = heading ? placeOf(heading) : last + 1;
    const isTick = heading && (heading.span.kind === "year" || heading.span.quarter === 1);
    const names = over === columnPeriods.twelveMonths ? [over, name] : [`${name},`, over ?? ""];
    return {
      key,
      at: last,
      tick: isTick ? String(heading.year) : undefined,
      name: over === undefined ? name : names.join(" "),
    };
  });
}

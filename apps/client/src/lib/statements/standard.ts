import type { Heading, KeyedNumber, StandardStatement, StatementName } from "$lib/backend";
import { type Format, sizeOf } from "$lib/format/format";
import type { Column, Row } from "$lib/table/table";
import type { Texts } from "$lib/texts/en";
import type { TableContent } from "./reported";

interface Line {
  readonly measure: string;
  readonly depth: number;
  readonly total?: boolean;
}

const line = (measure: string): Line => ({ measure, depth: 0 });
const total = (measure: string): Line => ({ measure, depth: 0, total: true });
const parts = (...measures: readonly string[]): Line[] => measures.map((measure) => ({ measure, depth: 1 }));

/** Order and form of the lines. The rules of the core say what each line means. */
const LAYOUT: Readonly<Record<StatementName, readonly Line[]>> = {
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
    line("shares_outstanding"),
  ],
  cash_flow: [
    line("net_income"),
    ...parts("depreciation_and_amortization", "share_based_compensation", "other_operating_cash_flow"),
    total("operating_cash_flow"),
    ...parts("capital_expenditure", "acquisitions", "other_investing_cash_flow"),
    total("investing_cash_flow"),
    ...parts("dividends_paid", "share_repurchases", "net_borrowing", "other_financing_cash_flow"),
    total("financing_cash_flow"),
    ...parts("exchange_effect", "other_change_in_cash"),
    total("change_in_cash"),
    line("free_cash_flow"),
  ],
};

/** Measures that this version of the app can put in order. */
export const KNOWN_MEASURES: ReadonlySet<string> = new Set(
  Object.values(LAYOUT)
    .flat()
    .map(({ measure }) => measure),
);

const QUARTERS = 4;

/** Names a period of a company. */
export const columnKey = ({ year, span }: Heading): string =>
  `${String(year)} ${span.kind} ${"quarter" in span ? String(span.quarter) : ""}`.trim();

/** Counts the quarters from the year zero to the end of a period. */
const placeOf = ({ year, span }: Heading): number =>
  year * QUARTERS + ("quarter" in span ? span.quarter : QUARTERS);

/** Returns the label of a measure. New rules can bring a measure that this version of the app does not know. */
export function measureLabel(measure: string, texts: Texts): string {
  const words = measure.replaceAll("_", " ");
  return texts.measures[measure] ?? words.charAt(0).toUpperCase() + words.slice(1);
}

function columnOf(
  heading: Heading,
  statement: StatementName,
  { quarters, columnPeriods }: Texts,
  format: Format,
): Column {
  const { year, span, period } = heading;
  const key = columnKey(heading);
  const day = format.date(period.end);
  if (span.kind === "year") return { key, over: day, name: String(year) };
  // What a company has at the end of twelve months is what it has at the end of the quarter.
  if (span.kind === "last_twelve_months" && statement !== "balance")
    return { key, over: columnPeriods.twelveMonths, name: day };
  return { key, over: day, name: quarters.name(span.quarter, year) };
}

/**
 * Prepares a statement with the lines that are the same for every company.
 *
 * @param years - How many years to show, counted back from the newest period, or none for all.
 */
export function standardTable(
  content: StandardStatement,
  statement: StatementName,
  years: number | undefined,
  texts: Texts,
  format: Format,
): TableContent<KeyedNumber> {
  const newest = Math.max(...content.columns.map(placeOf));
  const first = years === undefined ? -Infinity : newest - years * QUARTERS + 1;
  const isShown = content.columns.map((heading) => placeOf(heading) >= first);
  const columns = content.columns.filter((_heading, index) => isShown[index]);

  const found = new Map(
    content.rows.map(({ measure, cells }) => [
      measure,
      cells
        .filter((_cell, index) => isShown[index])
        .flatMap((cell, index): KeyedNumber[] => {
          const heading = columns[index];
          return heading ? [{ ...cell, key: { year: heading.year, span: heading.span, measure } }] : [];
        }),
    ]),
  );
  const known = LAYOUT[statement];
  const others = [...found.keys()].filter((measure) => !KNOWN_MEASURES.has(measure)).map(line);
  const rows = [...known, ...others].flatMap(({ measure, depth, total: isTotal }): Row<KeyedNumber>[] => {
    const figures = found.get(measure);
    return figures
      ? [{ key: measure, label: measureLabel(measure, texts), depth, total: isTotal, figures }]
      : [];
  });
  return {
    columns: columns.map((heading) => columnOf(heading, statement, texts, format)),
    rows,
    scale: sizeOf(rows.flatMap((row) => row.figures)),
  };
}

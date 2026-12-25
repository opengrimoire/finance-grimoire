import type { PeriodsName, StatementName } from "$lib/backend";
import type { Picked } from "$lib/chart/band";
import type { TableName } from "$lib/statements/standard";

/** Parts of the page of a company, in the order of their tabs. */
export const TABS = ["statements", "ratios", "valuation", "forecast", "filings"] as const;
export type TabName = (typeof TABS)[number];

/** Numbers of years that a table can show. */
export const LENGTHS = ["3", "5", "10", "all"] as const;
export type LengthName = (typeof LENGTHS)[number];

/** Whether the lines are the same for every company or those of a filing. */
export const FORMS = ["standard", "reported"] as const;
export type FormName = (typeof FORMS)[number];

/** The rows in each chart until the user changes them. Every company has most of them. */
const FIRST_PICKED: Readonly<Record<TableName, Picked>> = {
  income: ["revenue", "net_income"],
  balance: ["assets", "total_equity"],
  cash_flow: ["operating_cash_flow", "free_cash_flow"],
  ratios: ["net_margin", "return_on_assets"],
  valuation: ["price_to_earnings"],
};

/** What the user looks at. It stays the same from one company to the next. */
export class Choices {
  tab = $state<TabName>("statements");
  form = $state<FormName>("standard");
  statement = $state<StatementName>("income");
  /** The rows in the chart of each table. */
  picked = $state.raw<Readonly<Record<TableName, Picked>>>(FIRST_PICKED);
  periods = $state<PeriodsName>("quarters");
  length = $state<LengthName>("10");
  /** Number of years to show, or none for all. */
  readonly years = $derived(this.length === "all" ? undefined : Number(this.length));
}

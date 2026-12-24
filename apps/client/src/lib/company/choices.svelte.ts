import type { PeriodsName, StatementName } from "$lib/backend";

/** Parts of the page of a company, in the order of their tabs. */
export const TABS = ["statements", "ratios", "valuation", "forecast", "filings"] as const;
export type TabName = (typeof TABS)[number];

/** Numbers of years that a table can show. */
export const LENGTHS = ["3", "5", "10", "all"] as const;
export type LengthName = (typeof LENGTHS)[number];

/** Whether the lines are the same for every company or those of a filing. */
export const FORMS = ["standard", "reported"] as const;
export type FormName = (typeof FORMS)[number];

/** What the user looks at. It stays the same from one company to the next. */
export class Choices {
  tab = $state<TabName>("statements");
  form = $state<FormName>("standard");
  statement = $state<StatementName>("income");
  periods = $state<PeriodsName>("quarters");
  length = $state<LengthName>("10");
  /** Number of years to show, or none for all. */
  readonly years = $derived(this.length === "all" ? undefined : Number(this.length));
}

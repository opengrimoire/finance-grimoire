import type { PeriodsName } from "$lib/backend";
import type { Picked } from "$lib/chart/band";
import type { LengthName } from "$lib/company/choices.svelte";
import { periodsOf, type TableName } from "$lib/statements/standard";

/** The measure of each table until the user changes it. */
const FIRST_MEASURES: Readonly<Record<TableName, string>> = {
  income: "revenue",
  balance: "assets",
  cash_flow: "operating_cash_flow",
  ratios: "net_margin",
  valuation: "price_to_earnings",
};

/** What the user compares. It stays while the user is in another part of the app. */
export class Comparison {
  /** The companies, or nothing until the user chooses them. The place in the list gives a company its color. */
  picked = $state.raw<Picked>();
  table = $state<TableName>("income");
  /** The measure that the user chose last in each table. */
  measures = $state.raw(FIRST_MEASURES);
  periods = $state<PeriodsName>("years");
  length = $state<LengthName>("10");
  /** Whether the first period counts as 100. */
  isIndexed = $state(false);
  readonly measure = $derived(this.measures[this.table]);
  /** The periods that the table has. Another table can have more kinds. */
  readonly shownPeriods = $derived.by((): PeriodsName => {
    const options = periodsOf(this.table);
    return options.find((name) => name === this.periods) ?? options[0];
  });
  /** Number of years to show, or none for all. */
  readonly years = $derived(this.length === "all" ? undefined : Number(this.length));

  chooseMeasure(measure: string): void {
    this.measures = { ...this.measures, [this.table]: measure };
  }
}

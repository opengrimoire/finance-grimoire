<script lang="ts">
  import type {
    Backend,
    Heading,
    KeyedNumber,
    PeriodsName,
    StandardStatement,
    Valuation,
    Worth,
  } from "$lib/backend";
  import { preferences } from "$lib/app/preferences.svelte";
  import { slotOf, toggled } from "$lib/chart/band";
  import ChartBand from "$lib/chart/ChartBand.svelte";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import type { Checked, SourcePanel } from "$lib/source/panel.svelte";
  import {
    columnKey,
    measureLabel,
    NOW,
    standardTable,
    type TableName,
    timeline,
  } from "$lib/statements/standard";
  import DataTable from "$lib/table/DataTable.svelte";
  import type { Cell } from "$lib/table/table";
  import { words } from "$lib/texts/index.svelte";
  import type { Choices } from "./choices.svelte";
  import { Latest } from "./latest.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    choices: Choices;
    company: string;
    /** Bytes of the company on this device. New files change it. */
    used: number;
    name: TableName;
    periods: PeriodsName;
    /** The price that counts now. A new one changes the ratios with a price. */
    worth?: Worth | undefined;
    /** The button to try again goes away, so the focus moves to the place of the new content. */
    onretry: () => void;
  }

  const { backend, panel, choices, company, used, name, periods, worth, onretry }: Props = $props();

  /** A table with the choices that it answers, because the choices can be ahead of it. */
  interface Answer {
    readonly id: string;
    readonly name: TableName;
    readonly periods: PeriodsName;
    readonly content: StandardStatement;
    readonly prices?: Valuation;
  }

  let table = $state<ReturnType<typeof DataTable>>();
  const latest = new Latest(
    // New files do not change the question, but its answer.
    () => ({ company, name, periods, used, worth }),
    async (asked): Promise<Answer> => {
      const id = `${asked.name} ${asked.periods}`;
      if (asked.name === "valuation") {
        const prices = await backend.valuation(asked.company, asked.periods);
        return { id, name: asked.name, periods: asked.periods, content: prices.statement, prices };
      }
      const content =
        asked.name === "ratios"
          ? await backend.ratios(asked.company, asked.periods)
          : await backend.statement(asked.company, asked.name, asked.periods);
      return { id, name: asked.name, periods: asked.periods, content };
    },
    (next) => {
      // A number of another part of the page is still there.
      if (latest.answer && panel.cellIn(latest.answer.id)) panel.renew(next?.id);
    },
  );
  const answer = $derived(latest.answer);
  const content = $derived(
    answer && standardTable(answer.content, answer.name, choices.years, words.t, words.format, answer.prices),
  );

  /** The last row that had no space in the chart, with its table. */
  let refused = $state<{ table: TableName; row: string }>();
  const picked = $derived(answer ? choices.picked[answer.name] : []);

  function pick(from: TableName, row: string): void {
    const next = toggled(choices.picked[from], row);
    refused = next ? undefined : { table: from, row };
    if (next) choices.picked = { ...choices.picked, [from]: next };
  }

  function retry(): void {
    onretry();
    latest.retry();
  }

  const headingOf = ({ content: { columns }, prices }: Answer, column: string): Heading | undefined =>
    column === NOW ? prices?.now?.heading : columns.find((heading) => columnKey(heading) === column);

  /** Names a table for a screen reader. */
  const labelOf = (table: TableName): string =>
    table === "ratios" || table === "valuation" ? words.t.company.tabs[table] : words.t.statements[table];

  /** Says which lines do not cover the period of their column. */
  function noteOf({ id, name: table }: Answer): string | undefined {
    if (table === "valuation") return words.t.company.pricedPeriods;
    return id === "ratios quarters" ? words.t.company.ratioPeriods : undefined;
  }

  function check(from: Answer, cell: Cell, shown: KeyedNumber, plot?: HTMLElement): Checked | undefined {
    const heading = headingOf(from, cell.column);
    if (!heading) return undefined;
    return {
      company,
      table: from.id,
      cell,
      label: measureLabel(shown.key.measure, words.t),
      period: heading.period,
      shown,
      figure: async () => {
        const figure = await (cell.column === NOW
          ? backend.figureNow(company, shown.key.measure)
          : backend.figure(company, shown.key));
        if (!figure)
          throw new Error(`The company ${company} has no number for ${cell.row} in ${cell.column}`);
        return figure;
      },
      focus: () => {
        if (plot?.isConnected) plot.focus({ preventScroll: true });
        else table?.focus();
      },
    };
  }
</script>

{#if latest.isBroken}
  <Notice>
    {words.t.problems.data}
    {#snippet action()}
      <Button onclick={retry}>{words.t.problems.retry}</Button>
    {/snippet}
  </Notice>
{:else if !answer || !content}
  <TableShape label={words.t.preparing} />
{:else if content.columns.length === 0}
  <p>{words.t.company.noPeriods}</p>
{:else}
  {const from = $derived(answer)}
  {#key from.id}
    {#if preferences.hasCharts}
      <ChartBand
        label={labelOf(from.name)}
        columns={timeline(content.columns, (key: string) => headingOf(from, key), words.t)}
        rows={content.rows}
        {picked}
        hasBars={from.periods !== "last_twelve_months"}
        isFull={refused?.table === from.name}
        marked={panel.cellIn(from.id)}
        oncheck={(cell: Cell, shown: KeyedNumber, plot: HTMLElement) => {
          const next = check(from, cell, shown, plot);
          if (next) panel.toggle(next);
        }}
        onmove={(cell: Cell, shown: KeyedNumber, plot: HTMLElement) => {
          const next = check(from, cell, shown, plot);
          if (next) panel.follow(next);
        }}
      />
    {/if}
    <div class="flex min-h-64 grow basis-0 flex-col">
      <DataTable
        bind:this={table}
        label={labelOf(from.name)}
        overLabel={from.prices && words.t.valuation.priceDay}
        note={noteOf(from)}
        {...content}
        marked={panel.cellIn(from.id)}
        slotOf={preferences.hasCharts ? (row: string) => slotOf(picked, row) : undefined}
        onpick={preferences.hasCharts
          ? (row: string) => {
              pick(from.name, row);
            }
          : undefined}
        oncheck={(cell: Cell, shown: KeyedNumber) => {
          const next = check(from, cell, shown);
          if (next) panel.toggle(next);
        }}
        onmove={(cell: Cell, shown: KeyedNumber) => {
          const next = check(from, cell, shown);
          if (next) panel.follow(next);
        }}
      />
    </div>
  {/key}
{/if}

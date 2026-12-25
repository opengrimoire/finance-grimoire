<script lang="ts">
  import type {
    Backend,
    Figure,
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
  import { type Exporter, tableOffers } from "$lib/export/exporter.svelte";
  import { standardExport, standardTitle } from "$lib/export/standard";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import type { Checked, SourcePanel } from "$lib/source/panel.svelte";
  import {
    columnKey,
    measureLabel,
    NOW,
    periodsNote,
    standardTable,
    tableLabel,
    type TableName,
    timeline,
  } from "$lib/statements/standard";
  import { exampleOf } from "$lib/explain/example";
  import type { Topic } from "$lib/explain/explainer.svelte";
  import { measureTopic } from "$lib/explain/topics";
  import DataTable from "$lib/table/DataTable.svelte";
  import type { TableContent } from "$lib/statements/reported";
  import type { Cell } from "$lib/table/table";
  import { words } from "$lib/texts/index.svelte";
  import type { Choices } from "./choices.svelte";
  import { Latest } from "./latest.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    choices: Choices;
    exporter: Exporter;
    company: string;
    /** The version of the data of the company. Another one needs new answers. */
    revision: string;
    name: TableName;
    periods: PeriodsName;
    /** The price that counts now. A new one changes the ratios with a price. */
    worth?: Worth | undefined;
    /** The button to try again goes away, so the focus moves to the place of the new content. */
    onretry: () => void;
  }

  const { backend, panel, choices, exporter, company, revision, name, periods, worth, onretry }: Props =
    $props();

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
    () => ({ company, name, periods, revision, worth }),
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

  // The file has what the page shows, also while the next table is prepared.
  $effect(() => {
    if (latest.isBroken || !answer || !content || content.columns.length === 0) return undefined;
    const { name: from, periods: shown, content: statement, prices } = answer;
    const { owner } = exporter;
    const { years } = choices;
    const source = { company, owner, table: from, periods: shown, content: statement, prices, years };
    return exporter.offer(
      tableOffers(standardTitle(source, words), () => standardExport(backend, source, words)),
    );
  });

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

  const numberOf = (shown: KeyedNumber, column: string): Promise<Figure | null> =>
    column === NOW ? backend.figureNow(company, shown.key.measure) : backend.figure(company, shown.key);

  /** Explains a line, with the newest number of the table that shows its calculation. */
  function explain(
    from: Answer,
    { columns, rows }: TableContent<KeyedNumber>,
    line: string,
  ): Topic | undefined {
    const isRatio = from.name === "ratios" || from.name === "valuation";
    return measureTopic(line, isRatio, words.t, async () => {
      const figures = rows.find(({ key }) => key === line)?.figures ?? [];
      const numbers = figures.flatMap((shown, index) => {
        const column = columns[index]?.key;
        return shown && "value" in shown && column !== undefined ? [() => numberOf(shown, column)] : [];
      });
      const figure = await exampleOf(numbers.toReversed(), isRatio);
      return figure && { label: measureLabel(line, words.t), figure };
    });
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
        const figure = await numberOf(shown, cell.column);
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
        label={tableLabel(from.name, words.t)}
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
        label={tableLabel(from.name, words.t)}
        overLabel={from.prices && words.t.valuation.priceDay}
        note={periodsNote(from.name, from.periods, words.t)}
        {...content}
        marked={panel.cellIn(from.id)}
        slotOf={preferences.hasCharts ? (row: string) => slotOf(picked, row) : undefined}
        explain={(line: string) => explain(from, content, line)}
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

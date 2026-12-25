<script lang="ts">
  import type { Topic } from "$lib/explain/explainer.svelte";
  import Term from "$lib/explain/Term.svelte";
  import { methodTopic } from "$lib/explain/topics";
  import type { Backend, Figure, Quarter, Showable } from "$lib/backend";
  import Chart from "$lib/chart/Chart.svelte";
  import type { ChartCell } from "$lib/chart/chart";
  import type { Exporter } from "$lib/export/exporter.svelte";
  import { type ForecastTables, forecastExport } from "$lib/export/forecast";
  import CheckButton from "$lib/figure/CheckButton.svelte";
  import { sizeOf } from "$lib/format/format";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import Segmented from "$lib/parts/Segmented.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import type { Checked, SourcePanel } from "$lib/source/panel.svelte";
  import { measureLabel } from "$lib/statements/standard";
  import type { Cell } from "$lib/table/table";
  import { words } from "$lib/texts/index.svelte";
  import { chartOf, FORECAST_MEASURE, keyOf, numberOf, type PastNumber, verdictOf } from "./forecast";
  import { Latest } from "./latest.svelte";
  import PastForecasts from "./PastForecasts.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    exporter: Exporter;
    company: string;
    /** The version of the data of the company. Another one needs new answers. */
    revision: string;
  }

  const { backend, panel, exporter, company, revision }: Props = $props();

  /** Name of all numbers of this page for the source panel. */
  const TABLE = "forecast";
  /** Column of the known quarters and the next ones. The past forecasts have their own columns. */
  const NOW = "now";

  /** Known quarters of the short chart: five years, in which the next quarters are easy to read. */
  const SHORT = 20;
  const LENGTHS = ["short", "all"] as const;
  type Length = (typeof LENGTHS)[number];

  let length = $state<Length>("short");
  let content = $state<HTMLElement>();

  const t = $derived(words.t.forecast);
  const latest = new Latest(
    () => ({ company, revision }),
    (asked) => backend.forecast(asked.company),
    () => {
      panel.renew(TABLE);
    },
  );
  const answer = $derived(latest.answer);
  const ready = $derived(answer?.state === "ready" ? answer : undefined);
  $effect(() => {
    if (latest.isBroken || !ready) return undefined;
    const outlook = ready;
    const { owner } = exporter;
    const read = (): Promise<ForecastTables> => forecastExport(backend, company, owner, outlook, words);
    const titleOf = (part: string): string => [owner, t.name, part].join(", ");
    const { export: names } = words.t;
    return exporter.offer([
      {
        label: names.next,
        format: "csv",
        title: titleOf(t.next),
        tables: async () => [(await read()).next],
      },
      {
        label: names.past,
        format: "csv",
        title: titleOf(t.past),
        tables: async () => [(await read()).past],
      },
      {
        label: names.forecast,
        format: "excel",
        title: [owner, t.name].join(", "),
        tables: async () => {
          const { next, past } = await read();
          return [next, past];
        },
      },
    ]);
  });
  const revenue = $derived(measureLabel(FORECAST_MEASURE, words.t));
  const chart = $derived(
    ready &&
      chartOf(
        length === "all" ? ready : { ...ready, quarters: ready.quarters.slice(-SHORT) },
        revenue,
        (quarter) => words.format.quarter(quarter),
      ),
  );
  const shown = $derived(chart?.series.points.flatMap((point) => (point ? [point.figure] : [])) ?? []);
  const scale = $derived(sizeOf(shown));
  const marked = $derived(panel.cellIn(TABLE));
  const markedPoint = $derived.by((): ChartCell | undefined => {
    const column = chart?.columns.findIndex(({ key }) => key === marked?.row) ?? -1;
    return marked?.column === NOW && column >= 0 ? { column, series: 0 } : undefined;
  });
  /** Average error of "same as last year", which every other error is compared with. */
  const lastYear = $derived(ready?.scores.find(({ method }) => method === "last_year")?.error ?? null);
  const verdict = $derived(ready && verdictOf(ready, lastYear));
  /** The sentences below the chart: which method, how wrong it was, and where the range comes from. */
  const result = $derived.by((): string[] => {
    if (!ready || !verdict) return [];
    const { choice, isWorse } = verdict;
    const { method, error, tests, ahead } = ready;
    const counts = ahead.map(({ errors }) => errors);
    const [least, most] = [Math.min(...counts), Math.max(...counts)];
    return [
      choice === "best" ? t.chosen.best(t.names[method]) : t.chosen[choice],
      ...(error === null || lastYear === null
        ? []
        : [t.result(tests.length, percent(error), percent(lastYear))]),
      ...(isWorse ? [t.worse] : []),
      ...(ahead.some(({ range }) => range === null)
        ? [t.noRanges, ...(tests.length > 0 ? [t.seePast] : [])]
        : [t.ranges(least === most ? String(least) : t.between(least, most))]),
      t.onlyRevenue,
    ];
  });

  const percent = (value: string): string => words.format.amount(value, "percent", { scale: 0 });

  /** Writes the distance between two errors in points of percentage, with its sign. */
  function pointsFrom(error: string, base: string): string {
    const points = (Number(error) - Number(base)) * 100;
    return t.points((points >= 0.05 ? "+" : "") + words.format.number(points.toFixed(1), 1));
  }

  /** A forecast or a number of a filing may be gone from the core, for example after new data. */
  async function found(ask: Promise<Figure | null>): Promise<Figure> {
    const figure = await ask;
    if (figure === null) throw new Error("The core does not have this number any more.");
    return figure;
  }

  function checkedOf(
    cell: Cell,
    label: string,
    quarter: Quarter,
    figure: Showable,
    ask: () => Promise<Figure | null>,
    from: HTMLElement,
  ): Checked {
    return {
      company,
      table: TABLE,
      cell,
      label,
      period: quarter,
      shown: figure,
      figure: () => found(ask()),
      focus: () => {
        (from.isConnected ? from : content)?.focus({ preventScroll: true });
      },
    };
  }

  /** Finds the source of a point of the chart: a filing, or the explanation of a forecast. */
  function checkedPoint(column: number, from: HTMLElement): Checked | undefined {
    const quarter = chart?.quarters[column];
    const point = chart?.series.points[column];
    if (!ready || !quarter || !point) return undefined;
    const { day } = ready;
    const cell = { row: keyOf(quarter), column: NOW };
    if (point.figure.state === "forecast") {
      const ask = (): Promise<Figure | null> => backend.forecastFigure(company, quarter, day);
      return checkedOf(cell, t.name, quarter, point.figure, ask, from);
    }
    const key = numberOf(quarter, "0", ready.unit, "reported").key;
    return checkedOf(cell, revenue, quarter, point.figure, () => backend.figure(company, key), from);
  }

  function checkedPast({ cell, test, kind }: PastNumber, from: HTMLElement): Checked | undefined {
    if (!ready) return undefined;
    const { quarter, day, published } = test;
    return kind === "forecast"
      ? checkedOf(
          cell,
          t.name,
          quarter,
          numberOf(quarter, test.forecast, ready.unit, "forecast"),
          () => backend.forecastFigure(company, quarter, day),
          from,
        )
      : checkedOf(
          cell,
          revenue,
          quarter,
          numberOf(quarter, test.actual, ready.unit, "reported"),
          () => backend.revenueOn(company, quarter, published),
          from,
        );
  }

  function check(next: Checked | undefined): void {
    if (next) panel.toggle(next);
  }

  function follow(next: Checked | undefined): void {
    if (next) panel.follow(next);
  }
</script>

{#snippet head(name: string, classes: string, topic?: Topic)}
  <th scope="col" class={["px-2 pb-1 align-bottom font-normal text-text-2", classes]}>
    {#if topic}<Term label={name} {topic} />{:else}{name}{/if}
  </th>
{/snippet}

<div bind:this={content} tabindex="-1" class="@container flex grow flex-col gap-6 pb-6 outline-none">
  {#if latest.isBroken}
    <Notice>
      {words.t.problems.data}
      {#snippet action()}
        <Button
          onclick={() => {
            content?.focus();
            latest.retry();
          }}
        >
          {words.t.problems.retry}
        </Button>
      {/snippet}
    </Notice>
  {:else if !answer}
    <TableShape label={words.t.preparing} />
  {:else if answer.state === "none"}
    <p class="max-w-prose">{t.tooFew(answer.found, answer.needed)}</p>
  {:else if ready && chart}
    <div class="grid gap-x-8 gap-y-6 @4xl:grid-cols-[minmax(0,1fr)_auto]">
      <div class="flex min-w-0 flex-col gap-3">
        <div class="flex flex-wrap items-end justify-between gap-x-6 gap-y-2">
          <h2 class="text-section font-semibold">{t.chart}</h2>
          {#if ready.quarters.length > SHORT}
            <Segmented
              label={t.history}
              options={LENGTHS.map((value) => ({ value, label: t.lengths[value] }))}
              value={length}
              onselect={(value: Length) => {
                length = value;
              }}
            />
          {/if}
        </div>
        <Chart
          label={t.chart}
          columns={chart.columns}
          series={[chart.series]}
          unit={ready.unit}
          named={false}
          marked={markedPoint}
          oncheck={({ column }: ChartCell, plot: HTMLElement) => {
            check(checkedPoint(column, plot));
          }}
          onmove={({ column }: ChartCell, plot: HTMLElement) => {
            follow(checkedPoint(column, plot));
          }}
        />
        <p class="max-w-prose tabular-nums">{result.join(" ")}</p>
      </div>
      <div class="flex flex-wrap content-start gap-x-8 gap-y-6 @4xl:w-108 @4xl:flex-col @4xl:flex-nowrap">
        <section aria-labelledby="next-quarters" class="grow @4xl:grow-0">
          <h2 id="next-quarters" class="text-section font-semibold">{t.next}</h2>
          <p class="pb-2 text-note text-text-2">{words.format.scaledUnit(ready.unit, scale)}</p>
          <table aria-labelledby="next-quarters" class="w-full tabular-nums">
            <thead>
              <tr class="border-b border-rule-strong">
                {@render head(t.quarter, "pl-0 text-left")}
                {@render head(t.value, "text-right")}
                {@render head(t.range, "pr-0 text-right", { text: words.t.explanations.words.range })}
              </tr>
            </thead>
            <tbody>
              {#each ready.ahead as { quarter, value, range }, index (keyOf(quarter))}
                {const column = $derived(chart.columns.length - ready.ahead.length + index)}
                <tr class="h-row border-b border-rule whitespace-nowrap">
                  <th scope="row" class="text-left font-normal">{words.format.quarter(quarter)}</th>
                  <td class="text-right">
                    <CheckButton
                      label={t.name}
                      figure={numberOf(quarter, value, ready.unit, "forecast")}
                      style={{ scale }}
                      marked={markedPoint?.column === column}
                      oncheck={(button: HTMLButtonElement) => {
                        check(checkedPoint(column, button));
                      }}
                    />
                  </td>
                  <td class="pl-2 text-right">
                    {#if range}
                      {words.t.chart.range(
                        words.format.amount(range.low, ready.unit, { scale }),
                        words.format.amount(range.high, ready.unit, { scale }),
                      )}
                    {:else}
                      <span class="text-text-3">{t.noRange}</span>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
        <section aria-labelledby="methods" class="grow @4xl:grow-0">
          <h2 id="methods" class="pb-2 text-section font-semibold">{t.methods}</h2>
          <table aria-labelledby="methods" class="w-full tabular-nums">
            <thead>
              <tr class="border-b border-rule-strong">
                {@render head(t.method, "pl-0 text-left")}
                {@render head(t.average, "text-right", { text: words.t.explanations.words.error })}
                {@render head(t.difference, "pr-0 text-right")}
              </tr>
            </thead>
            <tbody>
              {#each ready.scores as { method, error } (method)}
                <tr class="h-row border-b border-rule">
                  <th scope="row" class="pr-2 text-left font-normal">
                    <Term label={t.names[method]} topic={methodTopic(method, words.t)} />
                    {#if method === ready.method}<span class="text-note text-text-2">{t.inUse}</span>{/if}
                  </th>
                  {@render errorOf(error, method === "last_year")}
                </tr>
              {/each}
            </tbody>
            <tfoot>
              <tr class="h-row border-t border-rule-strong font-semibold">
                <th scope="row" class="pr-2 text-left">{t.process}</th>
                {@render errorOf(ready.error, false)}
              </tr>
            </tfoot>
          </table>
        </section>
      </div>
    </div>
    {#if ready.tests.length > 0}
      <PastForecasts
        tests={ready.tests}
        steps={ready.ahead.length}
        unit={ready.unit}
        {scale}
        {marked}
        oncheck={(number: PastNumber, button: HTMLElement) => {
          check(checkedPast(number, button));
        }}
        onmove={(number: PastNumber, button: HTMLElement) => {
          follow(checkedPast(number, button));
        }}
        onchange={() => {
          panel.clear();
        }}
      />
    {/if}
  {/if}
</div>

<!-- Without a past test there is no error. "Same as last year" has no distance to itself. -->
{#snippet errorOf(error: string | null, isBase: boolean)}
  <td class="px-2 text-right">
    {#if error === null}<span class="text-text-3">{t.noError}</span>{:else}{percent(error)}{/if}
  </td>
  <td class="pl-2 text-right whitespace-nowrap">
    {#if error !== null && lastYear !== null && !isBase}{pointsFrom(error, lastYear)}{/if}
  </td>
{/snippet}

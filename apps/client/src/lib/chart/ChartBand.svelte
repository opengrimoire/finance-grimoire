<script lang="ts" generics="F extends Showable">
  import type { Showable } from "$lib/backend";
  import type { Cell, Row } from "$lib/table/table";
  import { words } from "$lib/texts/index.svelte";
  import { bandOf, MOST_PICKED, type Picked } from "./band";
  import Chart from "./Chart.svelte";
  import type { ChartCell, ChartColumn, ChartSeries } from "./chart";

  interface Props {
    /** Name of the table below. */
    label: string;
    columns: readonly ChartColumn[];
    rows: readonly Row<F>[];
    picked: Picked;
    /** The periods suit bars. */
    hasBars: boolean;
    /** The user tried to add a row, but there is no space for it. */
    isFull?: boolean;
    /** What to say about the rows without any number, if the usual sentence is not enough. */
    remarks?: readonly string[] | undefined;
    marked: Cell | undefined;
    oncheck: (cell: Cell, figure: F, plot: HTMLElement) => void;
    onmove: (cell: Cell, figure: F, plot: HTMLElement) => void;
  }

  const {
    label,
    columns,
    rows,
    picked,
    hasBars,
    isFull = false,
    remarks,
    marked,
    oncheck,
    onmove,
  }: Props = $props();

  const t = $derived(words.t.chart);
  const band = $derived(bandOf(rows, picked, hasBars));
  /** What to say about the rows that have no number. */
  const sentences = $derived(remarks ?? (band.empty.length > 0 ? [t.without(band.empty)] : []));
  /** Charts below each other have their periods at the same place. */
  const names = $derived(
    band.charts.length > 1
      ? band.charts.flatMap(({ kind, series }) => (kind === "line" ? series.map(({ name }) => name) : []))
      : [],
  );

  function markedIn(series: readonly ChartSeries[]): ChartCell | undefined {
    const row = series.findIndex(({ key }) => key === marked?.row);
    const column = columns.findIndex(({ key }) => key === marked?.column);
    // A row with two currencies is in two charts, and only one of them has this number.
    if (series[row]?.points[column] === undefined) return undefined;
    return { column, series: row };
  }

  /** The rows of each chart, as its name says them. */
  const rowNames = $derived(band.charts.map(({ series }) => series.map(({ name }) => name).join(", ")));

  /** Names a chart. Charts with the same rows differ only in their unit, so their names say it. */
  function nameOf(position: number, unit: string): string {
    const own = rowNames[position] ?? "";
    const isRepeated = rowNames.filter((other) => other === own).length > 1;
    return isRepeated ? t.ofUnit(label, own, words.format.unit(unit)) : t.of(label, own);
  }

  /** Finds the number of the table that a point of a chart shows. */
  function pass(
    act: (cell: Cell, figure: F, plot: HTMLElement) => void,
    { key }: ChartSeries,
    position: number,
    plot: HTMLElement,
  ): void {
    const column = columns[position];
    const figure = rows.find((row) => row.key === key)?.figures[position];
    if (column && figure) act({ row: key, column: column.key }, figure, plot);
  }
</script>

<div class="flex shrink-0 flex-col gap-2 pb-4">
  {#each band.charts as { unit, kind, series }, position (unit)}
    <Chart
      label={nameOf(position, unit)}
      {columns}
      {series}
      {unit}
      {kind}
      size="band"
      neighbors={names}
      marked={markedIn(series)}
      oncheck={(cell: ChartCell, plot: HTMLElement) => {
        const one = series[cell.series];
        if (one) pass(oncheck, one, cell.column, plot);
      }}
      onmove={(cell: ChartCell, plot: HTMLElement) => {
        const one = series[cell.series];
        if (one) pass(onmove, one, cell.column, plot);
      }}
    />
  {/each}
  {#if band.charts.length === 0 && band.empty.length === 0}
    <p class="text-text-2">{t.choose}</p>
  {/if}
  {#each sentences as sentence (sentence)}
    <p class="text-note text-text-2">{sentence}</p>
  {/each}
  <p role="status" class={["text-note text-text-2", !isFull && "sr-only"]}>
    {isFull ? t.full(MOST_PICKED) : ""}
  </p>
</div>

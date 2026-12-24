<script lang="ts">
  import type { Figure } from "$lib/backend";
  import DataTable from "$lib/table/DataTable.svelte";
  import type { Cell, Column, Row } from "$lib/table/table";

  const PERIODS = 40;
  const LINES = 60;
  /** Hard labels: a long one, and one in Spanish. */
  const LABELS = [
    "Accumulated other comprehensive income (loss), net of tax, attributable to noncontrolling interests",
    "Efectivo y equivalentes de efectivo",
  ];

  let marked = $state<Cell>();
  let last = $state("nothing");

  const columns: Column[] = Array.from({ length: PERIODS }, (_, index) => ({
    key: `q${String(index)}`,
    over: `Q${String((index % 4) + 1)} ${String(2017 + Math.floor(index / 4))}`,
    name: `${String((index % 28) + 1)} Mar ${String(2017 + Math.floor(index / 4))}`,
  }));

  /** Makes a number that looks real, the same one each time. */
  function figureAt(row: number, column: number): Figure {
    const period = { start: null, end: "2026-09-26" };
    if (row === 5 && column % 7 === 0) return { state: "missing", period, reason: "not_reported" };
    if (row === 6 && column % 9 === 0) return { state: "meaningless", period, reason: "negative_base" };
    const amount = ((row * 7919 + column * 104729) % 99991) * (row % 5 === 4 ? -1 : 1);
    const isPerShare = row === LINES - 1;
    return {
      state: "calculated",
      value: isPerShare ? String(amount / 10_000) : `${String(amount)}000000`,
      unit: isPerShare ? "USD/shares" : "USD",
      period,
      formula: "sum",
      measure: null,
      inputs: [],
    };
  }

  const rows: Row[] = Array.from({ length: LINES }, (_, row) => {
    const isHeading = row % 20 === 0;
    return {
      key: `r${String(row)}`,
      label: isHeading ? `Group ${String(row / 20 + 1)}` : (LABELS[row - 7] ?? `Line ${String(row)}`),
      depth: isHeading || row % 10 === 9 ? 0 : 1,
      total: row % 10 === 9,
      figures: isHeading ? [] : columns.map((_column, column) => figureAt(row, column)),
    };
  });
</script>

<main class="flex h-screen flex-col gap-4 bg-surface p-6 text-body text-text">
  <h1 class="text-title font-semibold">Table</h1>
  <p data-testid="last">{last}</p>
  <DataTable
    label="Balance sheet"
    {columns}
    {rows}
    scale={6}
    {marked}
    oncheck={(cell: Cell, figure: Figure) => {
      marked = cell;
      last = `check ${cell.row} ${cell.column} ${figure.state}`;
    }}
    onmove={(cell: Cell) => (last = `move ${cell.row} ${cell.column}`)}
  />
</main>

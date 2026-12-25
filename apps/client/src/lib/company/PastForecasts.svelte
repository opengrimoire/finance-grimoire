<script lang="ts">
  import { METHODS, type PastForecast } from "$lib/backend";
  import CheckButton from "$lib/figure/CheckButton.svelte";
  import Segmented from "$lib/parts/Segmented.svelte";
  import { moveInGrid } from "$lib/table/grid";
  import type { Cell } from "$lib/table/table";
  import { words } from "$lib/texts/index.svelte";
  import { averagesOf, keyOf, numberOf, pastOf, type PastNumber } from "./forecast";

  interface Props {
    tests: readonly PastForecast[];
    /** Quarters ahead that the forecast has. */
    steps: number;
    unit: string;
    scale: number;
    /** The number that is being checked. */
    marked: Cell | undefined;
    oncheck: (number: PastNumber, button: HTMLElement) => void;
    /** The keyboard went to another number. */
    onmove: (number: PastNumber, button: HTMLElement) => void;
    /** Other forecasts show now, so the marked one can be gone. */
    onchange: () => void;
  }

  const { tests, steps, unit, scale, marked, oncheck, onmove, onchange }: Props = $props();

  const KINDS = ["forecast", "actual"] as const;
  /** Choice of all distances. The other choices are numbers. */
  const ALL = "all";

  let ahead = $state("1");
  let table = $state<HTMLElement>();
  /** The number that the Tab key reaches. */
  let stop = $state({ row: 0, column: 0 });

  const t = $derived(words.t.forecast);
  const step = $derived(ahead === ALL ? undefined : Number(ahead));
  const rows = $derived(pastOf(tests, step));
  const averages = $derived(averagesOf(rows));

  const percent = (value: string): string => words.format.amount(value, "percent", { scale: 0 });
  const average = (value: number): string => percent(value.toFixed(6));

  function numberAt(row: number, column: number): PastNumber | undefined {
    const test = rows[row];
    const kind = KINDS[column];
    if (!test || !kind) return undefined;
    return { cell: { row: keyOf(test.quarter), column: `${kind}-${String(test.step)}` }, test, kind };
  }

  const isMarked = (number: PastNumber): boolean =>
    marked?.row === number.cell.row && marked.column === number.cell.column;

  /** The keys go from one number to the next, as in the other tables. */
  function onkeydown(event: KeyboardEvent): void {
    if (event.altKey || event.metaKey || event.shiftKey) return;
    const rowHeight = table?.querySelector("tbody tr")?.getBoundingClientRect().height ?? 1;
    // The grid counts the names of the rows as column 0. Here they take no focus.
    const to = moveInGrid(
      event.key,
      event.ctrlKey,
      { row: stop.row, column: stop.column + 1 },
      {
        headings: rows.map(() => false),
        columns: KINDS.length,
        page: Math.max(1, Math.floor(innerHeight / 2 / rowHeight)),
      },
    );
    if (!to) return;
    event.preventDefault();
    const next = { row: to.row, column: Math.max(0, to.column - 1) };
    if (next.row === stop.row && next.column === stop.column) return;
    const number = numberAt(next.row, next.column);
    const button = table?.querySelector<HTMLElement>(
      `[data-at="${String(next.row)}-${String(next.column)}"]`,
    );
    if (!number || !button) return;
    stop = next;
    button.focus();
    onmove(number, button);
  }
</script>

{#snippet head(name: string, classes?: string)}
  <th scope="col" class={["px-2 pb-1 align-bottom font-normal text-text-2", classes]}>{name}</th>
{/snippet}

<section aria-labelledby="past-forecasts" class="flex flex-col gap-3">
  <div class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
    <div>
      <h2 id="past-forecasts" class="text-section font-semibold">{t.past}</h2>
      <p class="text-note text-text-2">{words.format.scaledUnit(unit, scale)}</p>
    </div>
    <div class="flex items-center gap-2">
      <span aria-hidden="true" class="text-text-2">{t.ahead}</span>
      <Segmented
        label={t.ahead}
        options={[
          ...Array.from({ length: steps }, (_, index) => String(index + 1)).map((value) => ({
            value,
            label: value,
          })),
          { value: ALL, label: t.all },
        ]}
        value={ahead}
        onselect={(value) => {
          onchange();
          stop = { row: 0, column: 0 };
          ahead = value;
        }}
      />
    </div>
  </div>
  <div class="relative -mx-2 overflow-x-auto">
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <table bind:this={table} aria-labelledby="past-forecasts" class="w-full tabular-nums" {onkeydown}>
      <thead>
        <tr class="text-note text-text-2">
          <td colspan={step === undefined ? 7 : 6}></td>
          <th
            scope="colgroup"
            colspan={METHODS.length}
            class="border-b border-rule px-2 text-left font-normal"
          >
            {t.errors}
          </th>
        </tr>
        <tr class="border-b border-rule-strong">
          {@render head(t.quarter, "sticky left-0 bg-surface text-left")}
          {#if step === undefined}{@render head(t.ahead, "text-right")}{/if}
          {@render head(t.made, "text-left whitespace-nowrap")}
          {@render head(t.method, "text-left whitespace-nowrap")}
          {@render head(t.value, "text-right whitespace-nowrap")}
          {@render head(t.actual, "text-right whitespace-nowrap")}
          {@render head(t.error, "text-right whitespace-nowrap")}
          {#each METHODS as method (method)}{@render head(t.names[method], "min-w-28 text-right")}{/each}
        </tr>
      </thead>
      <tbody>
        {#each rows as test, row (`${keyOf(test.quarter)}-${String(test.step)}`)}
          {const name = $derived(words.format.quarter(test.quarter))}
          <tr class="group h-row border-b border-rule whitespace-nowrap hover:bg-hover">
            <th scope="row" class="sticky left-0 bg-surface px-2 text-left font-normal group-hover:bg-hover">
              {name}
            </th>
            {#if step === undefined}<td class="px-2 text-right">{test.step}</td>{/if}
            <td class="px-2">{words.format.date(test.day)}</td>
            <td class="px-2">{t.names[test.method]}</td>
            {#each KINDS as kind, column (kind)}
              {const number = $derived(numberAt(row, column))}
              <td class="text-right">
                {#if number}
                  <CheckButton
                    label={kind === "forecast" ? t.value : t.actual}
                    figure={numberOf(
                      test.quarter,
                      kind === "forecast" ? test.forecast : test.actual,
                      unit,
                      kind === "forecast" ? "forecast" : "reported",
                    )}
                    style={{ scale }}
                    marked={isMarked(number)}
                    data-at="{row}-{column}"
                    tabindex={stop.row === row && stop.column === column ? 0 : -1}
                    oncheck={(button: HTMLButtonElement) => {
                      stop = { row, column };
                      oncheck(number, button);
                    }}
                  />
                {/if}
              </td>
            {/each}
            <td class="px-2 text-right">{percent(test.error)}</td>
            {#each test.errors as error, index (index)}
              <td class="px-2 text-right text-text-2">{percent(error)}</td>
            {/each}
          </tr>
        {/each}
      </tbody>
      {#if averages}
        <tfoot>
          <tr class="h-row border-t border-rule-strong font-semibold">
            <th scope="row" colspan={step === undefined ? 6 : 5} class="px-2 text-left">{t.averageRow}</th>
            <td class="px-2 text-right">{average(averages.process)}</td>
            {#each averages.methods as error, index (index)}
              <td class="px-2 text-right">{average(error)}</td>
            {/each}
          </tr>
        </tfoot>
      {/if}
    </table>
  </div>
</section>

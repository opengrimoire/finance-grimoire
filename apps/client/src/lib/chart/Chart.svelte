<script lang="ts">
  import { scaleLinear } from "d3-scale";
  import { area, line } from "d3-shape";
  import Amount from "$lib/figure/Amount.svelte";
  import { shift } from "$lib/format/decimal";
  import { powerOf } from "$lib/format/format";
  import { words } from "$lib/texts/index.svelte";
  import {
    axisOf,
    BACKGROUNDS,
    type ChartCell,
    type ChartColumn,
    type ChartSeries,
    closest,
    type Drawn,
    drawn,
    FILLS,
    moveInChart,
    STROKES,
    ticksThatFit,
  } from "./chart";

  interface Props {
    /** What the chart shows, for a screen reader. */
    label: string;
    columns: readonly ChartColumn[];
    /** Series of the same unit. */
    series: readonly ChartSeries[];
    unit: string;
    /** Power of ten that the amounts are divided by. The page says it above the chart. */
    scale: number;
    /** The number that is being checked. */
    marked?: ChartCell | undefined;
    oncheck: (cell: ChartCell, plot: HTMLElement) => void;
    /** The keyboard went to another number. */
    onmove?: (cell: ChartCell, plot: HTMLElement) => void;
  }

  const { label, columns, series, unit, scale, marked, oncheck, onmove }: Props = $props();

  const id = $props.id();
  /** Space around the lines for the dots, in pixels. */
  const EDGE = { x: 16, y: 8 };
  /** Space between two texts below the axis, in pixels. */
  const BETWEEN = 12;

  let plot = $state<HTMLElement>();
  let width = $state(0);
  let height = $state(0);
  let tickWidth = $state(0);
  /** The number under the pointer. */
  let pointed = $state.raw<ChartCell>();
  /** Where the keyboard is. It stays while the focus is somewhere else. */
  let chosen = $state.raw<{ column: string; series: string }>();
  let hasKeyboard = $state(false);

  const t = $derived(words.t.chart);
  /** Power of ten between a value and what the axis writes. */
  const power = $derived(powerOf(unit, scale));
  const lines = $derived(series.map((one) => drawn(one, power)));
  const axis = $derived(axisOf(lines.flat().flatMap((one) => (one ? [one.value, one.low, one.high] : []))));
  const y = $derived(
    scaleLinear()
      .domain([axis.least, axis.most])
      .range([height - EDGE.y, EDGE.y]),
  );
  const x = $derived.by(() => {
    const places = columns.map(({ at }) => at);
    const [least, most] = [Math.min(...places), Math.max(...places)];
    // One column alone stands in the middle.
    const domain = least === most ? [least - 1, most + 1] : [least, most];
    return scaleLinear()
      .domain(domain)
      .range([EDGE.x, width - EDGE.x]);
  });
  const xs = $derived(columns.map(({ at }) => x(at)));
  const xOf = (column: number): number => xs[column] ?? 0;

  const named = $derived(
    columns.flatMap(({ tick }, column) => (tick === undefined ? [] : [{ tick, column }])),
  );
  const longest = $derived(named.reduce((one, { tick }) => (tick.length > one.length ? tick : one), ""));
  const below = $derived(
    ticksThatFit(
      named.map(({ column }) => xOf(column)),
      tickWidth + BETWEEN,
    ).flatMap((index) => named[index] ?? []),
  );

  const has = ({ column, series: row }: ChartCell): boolean => lines[row]?.[column] !== undefined;
  const size = $derived({ columns: columns.length, series: series.length });
  /** The keyboard starts at the newest number. */
  const start = $derived.by((): ChartCell => {
    const row = Math.max(
      0,
      lines.findIndex((one) => one.some(Boolean)),
    );
    return { column: Math.max(0, lines[row]?.findLastIndex(Boolean) ?? 0), series: row };
  });
  const place = $derived.by((): ChartCell => {
    const cell = {
      column: columns.findIndex(({ key }) => key === chosen?.column),
      series: series.findIndex(({ key }) => key === chosen?.series),
    };
    return has(cell) ? cell : start;
  });
  const active = $derived(pointed ?? (hasKeyboard && has(place) ? place : undefined));

  /** The numbers of the period under the pointer, from the largest one. */
  const noted = $derived.by(() => {
    if (!active) return [];
    const { column } = active;
    return series
      .flatMap((one, row) => {
        const point = one.points[column];
        const value = lines[row]?.[column]?.value;
        return point && value !== undefined ? [{ ...one, row, point, value }] : [];
      })
      .sort((a, b) => b.value - a.value);
  });
  const spoken = $derived.by(() => {
    const point = series[place.series]?.points[place.column];
    const column = columns[place.column];
    const one = series[place.series];
    if (!point || !column || !one) return t.empty;
    const { low, high } = point.range ?? {};
    const value = write(point.figure);
    const range = low === undefined || high === undefined ? undefined : t.range(amount(low), amount(high));
    return t.point(column.name, one.name, value, range);
  });

  const write = (figure: Parameters<typeof words.format.figure>[0]): string =>
    words.format.figure(figure, { scale });
  const amount = (value: string): string => words.format.amount(value, unit, { scale });

  /** Splits a series into what is known and what is expected. The dashed part starts at the last known number. */
  function pathsOf(row: number): { known: string; expected: string; range: string } {
    const all = lines[row] ?? [];
    const from = series[row]?.expectedFrom ?? all.length;
    const isDrawn = (one: Drawn | undefined): boolean => one !== undefined;
    const path = line<Drawn | undefined>()
      .defined(isDrawn)
      .x((one) => xOf(one?.column ?? 0))
      .y((one) => y(one?.value ?? 0));
    const band = area<Drawn | undefined>()
      .defined(isDrawn)
      .x((one) => xOf(one?.column ?? 0))
      .y0((one) => y(one?.low ?? 0))
      .y1((one) => y(one?.high ?? 0));
    const ahead = from < all.length ? all.slice(Math.max(0, from - 1)) : [];
    const hasRange = ahead.some((one) => one !== undefined && one.low !== one.high);
    return {
      known: path(all.slice(0, from)) ?? "",
      expected: path(ahead) ?? "",
      range: hasRange ? (band(ahead) ?? "") : "",
    };
  }

  /** Dots: the end of the known line, each expected number, and each number without a neighbor. */
  function dotsOf(row: number): { at: Drawn; isExpected: boolean }[] {
    const all = lines[row] ?? [];
    const from = series[row]?.expectedFrom ?? all.length;
    const last = all.slice(0, from).findLastIndex(Boolean);
    return all.flatMap((at, column) => {
      if (!at) return [];
      const isAlone = !all[column - 1] && !all[column + 1];
      return column >= from || column === last || isAlone ? [{ at, isExpected: column >= from }] : [];
    });
  }

  function cellAt(event: MouseEvent): ChartCell | undefined {
    const box = plot?.getBoundingClientRect();
    if (!box) return undefined;
    const column = closest(
      xs.map((one, index) => (lines.some((all) => all[index]) ? one : undefined)),
      event.clientX - box.left,
    );
    if (column === undefined) return undefined;
    const row = closest(
      lines.map((all) => {
        const value = all[column]?.value;
        return value === undefined ? undefined : y(value);
      }),
      event.clientY - box.top,
    );
    return row === undefined ? undefined : { column, series: row };
  }

  /** Remembers a place by its names, because other periods can come. */
  function choose(cell: ChartCell): void {
    const [column, one] = [columns[cell.column], series[cell.series]];
    if (column && one) chosen = { column: column.key, series: one.key };
  }

  // The number can be checked in another place, and the keyboard then goes on from it.
  $effect(() => {
    if (marked) choose(marked);
  });

  function onclick(event: MouseEvent & { currentTarget: HTMLElement }): void {
    const cell = cellAt(event);
    if (!cell) return;
    choose(cell);
    oncheck(cell, event.currentTarget);
  }

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLElement }): void {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      if (has(place)) oncheck(place, event.currentTarget);
      return;
    }
    const next = moveInChart(event.key, place, has, size);
    if (!next) return;
    event.preventDefault();
    hasKeyboard = true;
    pointed = undefined;
    if (next === place) return;
    choose(next);
    onmove?.(next, event.currentTarget);
  }
</script>

<div class="relative">
  <div class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-1">
    <div aria-hidden="true" class="relative text-right text-note text-text-2 tabular-nums">
      {#each axis.ticks as tick (tick)}
        {const text = $derived(
          words.format.amount(shift(tick.toFixed(axis.decimals), -power), unit, {
            scale,
            decimals: axis.decimals,
          }),
        )}
        <!-- The first one gives the column its width, and the second one stands beside its line. -->
        <span class="invisible block h-0">{text}</span>
        <span class="absolute right-0 -translate-y-1/2" style:top="{y(tick)}px">{text}</span>
      {/each}
    </div>
    <div
      bind:this={plot}
      bind:clientWidth={width}
      bind:clientHeight={height}
      role="slider"
      tabindex="0"
      aria-label={label}
      aria-valuemin={1}
      aria-valuemax={columns.length}
      aria-valuenow={place.column + 1}
      aria-valuetext={spoken}
      class={["relative h-60 touch-pan-y", pointed && "cursor-pointer"]}
      onpointermove={(event) => (pointed = cellAt(event))}
      onpointerleave={() => (pointed = undefined)}
      {onclick}
      {onkeydown}
      onfocus={(event) => (hasKeyboard = event.currentTarget.matches(":focus-visible"))}
      onblur={() => (hasKeyboard = false)}
    >
      {#if width > 0}
        <svg {width} {height} aria-hidden="true" class="absolute inset-0 fill-none">
          <defs>
            {#each series as one (one.key)}
              <pattern
                id="{id}-{one.key}"
                width="6"
                height="6"
                patternUnits="userSpaceOnUse"
                patternTransform="rotate(45)"
              >
                <line x1="0" x2="0" y1="0" y2="6" stroke-width="1" class={STROKES[one.slot]} />
              </pattern>
            {/each}
          </defs>
          {#each axis.ticks as tick (tick)}
            <line x1="0" x2={width} y1={y(tick)} y2={y(tick)} class="stroke-rule" />
          {/each}
          {#if active}
            <line
              x1={xOf(active.column)}
              x2={xOf(active.column)}
              y1="0"
              y2={height}
              class="stroke-rule-strong"
            />
          {/if}
          {#each series as one, row (one.key)}
            {const paths = $derived(pathsOf(row))}
            <path d={paths.range} fill="url(#{id}-{one.key})" class={["opacity-60", STROKES[one.slot]]} />
            <g stroke-width="2" stroke-linejoin="round" stroke-linecap="round" class={STROKES[one.slot]}>
              <path d={paths.known} />
              <path d={paths.expected} stroke-dasharray="4 5" />
            </g>
            {#each dotsOf(row) as { at, isExpected } (at.column)}
              <circle
                cx={xOf(at.column)}
                cy={y(at.value)}
                r="4"
                stroke-width="2"
                class={isExpected ? ["fill-surface", STROKES[one.slot]] : ["stroke-surface", FILLS[one.slot]]}
              />
            {/each}
          {/each}
          {#each noted as one (one.key)}
            <circle
              cx={xOf(active?.column ?? 0)}
              cy={y(one.value)}
              r="5"
              stroke-width="2"
              class={["stroke-surface", FILLS[one.slot]]}
            />
          {/each}
          {#if marked && has(marked)}
            <circle
              cx={xOf(marked.column)}
              cy={y(lines[marked.series]?.[marked.column]?.value ?? 0)}
              r="6"
              stroke-width="2"
              class="fill-marker stroke-rule-strong"
            />
          {/if}
        </svg>
      {/if}
      {#if active && noted.length > 0}
        {const isLeft = $derived(xOf(active.column) > width / 2)}
        <div
          aria-hidden="true"
          class="floating pointer-events-none absolute top-1 z-10 px-3 py-2 whitespace-nowrap tabular-nums"
          style:left={isLeft ? undefined : `${String(xOf(active.column) + BETWEEN)}px`}
          style:right={isLeft ? `${String(width - xOf(active.column) + BETWEEN)}px` : undefined}
        >
          <p class="text-note text-text-2">{columns[active.column]?.name}</p>
          {#each noted as one (one.key)}
            <p class="flex items-center gap-2">
              <span class={["h-0.5 w-3", BACKGROUNDS[one.slot]]}></span>
              <span class="font-semibold">
                <Amount figure={one.point.figure} style={{ scale }} />
              </span>
              <span class="text-text-2">{one.name}</span>
            </p>
            {#if one.point.range}
              <p class="pl-5 text-note text-text-2">
                {t.range(amount(one.point.range.low), amount(one.point.range.high))}
              </p>
            {/if}
          {/each}
        </div>
      {/if}
    </div>
    <div class="col-start-2 relative h-5 text-note text-text-2 tabular-nums" aria-hidden="true">
      <span bind:clientWidth={tickWidth} class="invisible absolute">{longest}</span>
      {#each below as { tick, column } (column)}
        <span class="absolute top-1 -translate-x-1/2" style:left="{xOf(column)}px">{tick}</span>
      {/each}
    </div>
  </div>
  <!-- The same numbers for a screen reader. -->
  <table class="sr-only">
    <caption>{label}</caption>
    <thead>
      <tr>
        <th scope="col">{t.period}</th>
        {#each series as one (one.key)}<th scope="col">{one.name}</th>{/each}
      </tr>
    </thead>
    <tbody>
      {#each columns as column, index (column.key)}
        <tr>
          <th scope="row">{column.name}</th>
          {#each series as one (one.key)}
            {const point = $derived(one.points[index])}
            <td>
              {#if point}{write(point.figure)}{/if}
              {#if point?.range}({t.range(amount(point.range.low), amount(point.range.high))}){/if}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

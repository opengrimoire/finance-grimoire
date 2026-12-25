<script lang="ts">
  import { scaleLinear } from "d3-scale";
  import { area, line } from "d3-shape";
  import type { Showable } from "$lib/backend";
  import { shift } from "$lib/format/decimal";
  import { chartScale, powerOf, rowStyle } from "$lib/format/format";
  import { words } from "$lib/texts/index.svelte";
  import {
    areApart,
    axisOf,
    barPath,
    barWidthOf,
    type ChartCell,
    type ChartColumn,
    type ChartSeries,
    closest,
    daysTo,
    type Drawn,
    drawn,
    FILLS,
    moveInChart,
    shapeOf,
    STROKES,
    type Slot,
    ticksThatFit,
  } from "./chart";
  import Mark from "./Mark.svelte";

  interface Props {
    /** What the chart shows, for a screen reader. */
    label: string;
    columns: readonly ChartColumn[];
    /** Series of the same unit. */
    series: readonly ChartSeries[];
    unit: string;
    /** Bars start at zero and show one series. */
    kind?: "line" | "bar";
    /** Height of the chart: a band above a table, or the main thing of a page. */
    size?: "band" | "page";
    /** Whether the chart names its series. A page that names the only one above does not need it. */
    named?: boolean;
    /** Names of all charts with the same periods, so that every one keeps the same space at its right. */
    neighbors?: readonly string[];
    /** The number that is being checked. */
    marked?: ChartCell | undefined;
    oncheck: (cell: ChartCell, plot: HTMLElement) => void;
    /** The keyboard went to another number. */
    onmove?: (cell: ChartCell, plot: HTMLElement) => void;
  }

  const {
    label,
    columns,
    series,
    unit,
    kind = "line",
    size = "page",
    named = true,
    neighbors = [],
    marked,
    oncheck,
    onmove,
  }: Props = $props();

  const id = $props.id();
  /** Space around the lines for the dots, in pixels. */
  const EDGE = { x: 16, y: 8 };
  /** Space between two texts below the axis, in pixels. */
  const BETWEEN = 12;
  /** Height of a name at the end of a line, in pixels. */
  const NAME_HEIGHT = 16;
  /** The names at the end of the lines take at most this part of the width. */
  const MOST_FOR_NAMES = 0.25;

  let plot = $state<HTMLElement>();
  let width = $state(0);
  let height = $state(0);
  let tickWidth = $state(0);
  let nameWidth = $state(0);
  /** The number under the pointer. */
  let pointed = $state.raw<ChartCell>();
  /** Where the keyboard is. It stays while the focus is somewhere else. */
  let chosen = $state.raw<{ column: string; series: string }>();
  let hasKeyboard = $state(false);

  const t = $derived(words.t.chart);
  /** Power of ten that money and shares are divided by. */
  const scale = $derived(
    chartScale(series.flatMap(({ points }) => points.flatMap((one) => (one ? [one.figure] : [])))),
  );
  /** Power of ten between a value and what the axis writes. */
  const power = $derived(powerOf(unit, scale));
  const lines = $derived(series.map((one) => drawn(one, power)));
  const axis = $derived(
    axisOf(
      lines.flat().flatMap((one) => (one ? [one.value, one.low, one.high] : [])),
      kind === "bar",
    ),
  );
  const styles = $derived(
    series.map(({ points }) =>
      rowStyle(
        points.flatMap((one) => (one ? [one.figure] : [])),
        scale,
      ),
    ),
  );
  const y = $derived(
    scaleLinear()
      .domain([axis.least, axis.most])
      .range([height - EDGE.y, EDGE.y]),
  );
  /** The names have space at the right of the lines. */
  const isWide = $derived(named && kind === "line" && nameWidth <= width * MOST_FOR_NAMES);
  /** The last number of each line, if every line has one in the same period. */
  const ends = $derived.by((): number[] | undefined => {
    const last = lines.map((all) => all.findLast(Boolean));
    const values = last.flatMap((one) => (one && one.column === last[0]?.column ? [one.value] : []));
    return values.length === series.length ? values : undefined;
  });
  /** Where the longest line ends. The names stand below each other after it. */
  const farthest = $derived(
    Math.max(...lines.map((all, row) => xOf({ column: all.findLastIndex(Boolean), series: row }))),
  );
  const isNamedAtEnd = $derived(isWide && ends !== undefined && areApart(ends.map(y), NAME_HEIGHT));
  const unitText = $derived(words.format.scaledUnit(unit, scale));
  const hasLegend = $derived(named && !isNamedAtEnd);
  const right = $derived(isNamedAtEnd || (isWide && neighbors.length > 0) ? EDGE.x + nameWidth : EDGE.x);
  /** Places of the points that have their own day. */
  const days = $derived(series.map(({ points }) => points.map((one) => one?.day && daysTo(one.day))));
  const x = $derived.by(() => {
    const own = days.flat().filter((day) => typeof day === "number");
    const places = [...columns.map(({ at }) => at), ...own];
    const [least, most] = [Math.min(...places), Math.max(...places)];
    // One column alone stands in the middle.
    const domain = least === most ? [least - 1, most + 1] : [least, most];
    return scaleLinear()
      .domain(domain)
      .range([EDGE.x, width - right]);
  });
  const xs = $derived(columns.map(({ at }) => x(at)));
  const xOf = ({ column, series: row }: ChartCell): number => {
    const day = days[row]?.[column];
    return typeof day === "number" ? x(day) : (xs[column] ?? 0);
  };
  const barWidth = $derived(barWidthOf(xs));

  const years = $derived(
    columns.flatMap(({ tick }, column) => (tick === undefined ? [] : [{ tick, column }])),
  );
  const longest = $derived(years.reduce((one, { tick }) => (tick.length > one.length ? tick : one), ""));
  const below = $derived(
    ticksThatFit(
      years.map(({ column }) => xs[column] ?? 0),
      tickWidth + BETWEEN,
    ).flatMap((index) => years[index] ?? []),
  );

  const has = ({ column, series: row }: ChartCell): boolean => lines[row]?.[column] !== undefined;
  const extent = $derived({ columns: columns.length, series: series.length });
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
    const period = point?.day === undefined ? columns[place.column]?.name : words.format.date(point.day);
    const one = series[place.series];
    if (!point || period === undefined || !one) return t.empty;
    const { low, high } = point.range ?? {};
    const value = write(point.figure, place.series);
    const range = low === undefined || high === undefined ? undefined : t.range(amount(low), amount(high));
    return t.point(period, one.name, value, range);
  });

  const write = (figure: Showable, row: number): string =>
    words.format.brief(figure, styles[row] ?? { scale });
  const amount = (value: string): string => words.format.briefAmount(value, unit, { scale });

  /** Splits a series into what is known and what is expected. The dashed part starts at the last known number. */
  function pathsOf(row: number): { known: string; expected: string; range: string } {
    const all = lines[row] ?? [];
    const from = series[row]?.expectedFrom ?? all.length;
    const at = (one: Drawn | undefined): number => xOf({ column: one?.column ?? 0, series: row });
    const isDrawn = (one: Drawn | undefined): boolean => one !== undefined;
    const path = line<Drawn | undefined>()
      .defined(isDrawn)
      .x(at)
      .y((one) => y(one?.value ?? 0));
    const band = area<Drawn | undefined>()
      .defined(isDrawn)
      .x(at)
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
    const first = all.findIndex(Boolean);
    const last = all.slice(0, from).findLastIndex(Boolean);
    return all.flatMap((at, column) => {
      if (!at) return [];
      const isAlone = !all[column - 1] && !all[column + 1];
      // Without a name at the end, the shape of the line also stands at its start.
      const isStart = hasLegend && series.length > 1 && column === first;
      return column >= from || column === last || isStart || isAlone
        ? [{ at, isExpected: column >= from }]
        : [];
    });
  }

  function cellAt(event: MouseEvent): ChartCell | undefined {
    const box = plot?.getBoundingClientRect();
    if (!box) return undefined;
    const across = event.clientX - box.left;
    const nearest = lines.map((all, series) =>
      closest(
        all.map((one, column) => one && xOf({ column, series })),
        across,
      ),
    );
    const best = closest(
      nearest.map((column, series) => (column === undefined ? undefined : xOf({ column, series }))),
      across,
    );
    const column = best === undefined ? undefined : nearest[best];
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
    const next = moveInChart(event.key, place, has, extent);
    if (!next) return;
    event.preventDefault();
    hasKeyboard = true;
    pointed = undefined;
    if (next === place) return;
    choose(next);
    onmove?.(next, event.currentTarget);
  }
</script>

{#snippet dot(slot: Slot, at: number, value: number, isExpected: boolean, isLarge: boolean)}
  <!-- The ring stands outside of the shape. An expected number is hollow. -->
  <path
    d={shapeOf(slot)}
    transform="translate({at} {y(value)}){isLarge ? ' scale(1.25)' : ''}"
    stroke-width={isExpected ? 2 : 4}
    paint-order="stroke"
    class={isExpected ? ["fill-surface", STROKES[slot]] : ["stroke-surface", FILLS[slot]]}
  />
{/snippet}

<div class="relative">
  <!-- The space stays when the names go to the end of the lines. -->
  <div
    aria-hidden="true"
    class={["flex flex-wrap items-center gap-x-4 text-note", (hasLegend || unitText !== "") && "min-h-5"]}
  >
    {#if hasLegend}
      {#each series as one (one.key)}
        <span class="flex items-center gap-1"><Mark slot={one.slot} />{one.name}</span>
      {/each}
    {/if}
    <span class="text-text-2">{unitText}</span>
  </div>
  <span
    bind:clientWidth={nameWidth}
    aria-hidden="true"
    class="invisible absolute text-note whitespace-nowrap"
  >
    {#each [...neighbors, ...series.map(({ name }) => name)] as name, index (index)}
      <span class="block h-0">{name}</span>
    {/each}
  </span>
  <div class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-1">
    <div aria-hidden="true" class="relative min-w-12 text-right text-note text-text-2 tabular-nums">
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
      class={["relative touch-pan-y", size === "band" ? "h-40" : "h-60", pointed && "cursor-pointer"]}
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
            <line
              x1="0"
              x2={width - right + EDGE.x}
              y1={y(tick)}
              y2={y(tick)}
              class={tick === 0 && (kind === "bar" || axis.least < 0) ? "stroke-rule-strong" : "stroke-rule"}
            />
          {/each}
          {#if active}
            <line x1={xOf(active)} x2={xOf(active)} y1="0" y2={height} class="stroke-rule-strong" />
          {/if}
          {#each series as one, row (one.key)}
            {#if kind === "bar"}
              {#each lines[row] ?? [] as number, column (column)}
                {#if number}
                  <path
                    d={barPath(xOf({ column, series: row }), barWidth, y(0), y(number.value))}
                    class={[FILLS[one.slot], active?.column === column && "stroke-text"]}
                  />
                {/if}
              {/each}
            {:else}
              {const paths = $derived(pathsOf(row))}
              <path d={paths.range} fill="url(#{id}-{one.key})" class={["opacity-60", STROKES[one.slot]]} />
              <g stroke-width="2" stroke-linejoin="round" stroke-linecap="round" class={STROKES[one.slot]}>
                <path d={paths.known} />
                <path d={paths.expected} stroke-dasharray="4 5" />
              </g>
              {#each dotsOf(row) as { at, isExpected } (at.column)}
                {@render dot(one.slot, xOf({ column: at.column, series: row }), at.value, isExpected, false)}
              {/each}
            {/if}
          {/each}
          {#if kind === "line"}
            {#each noted as one (one.key)}
              {@render dot(
                one.slot,
                xOf({ column: active?.column ?? 0, series: one.row }),
                one.value,
                false,
                true,
              )}
            {/each}
          {/if}
          {#if marked && has(marked)}
            <circle
              cx={xOf(marked)}
              cy={y(lines[marked.series]?.[marked.column]?.value ?? 0)}
              r="6"
              stroke-width="2"
              class="fill-marker stroke-rule-strong"
            />
          {/if}
        </svg>
      {/if}
      {#if isNamedAtEnd}
        {#each series as one, row (one.key)}
          {const end = $derived(lines[row]?.findLast(Boolean))}
          {#if end}
            <span
              aria-hidden="true"
              class="pointer-events-none absolute -translate-y-1/2 text-note whitespace-nowrap"
              style:left="{farthest + BETWEEN}px"
              style:top="{y(end.value)}px"
            >
              {one.name}
            </span>
          {/if}
        {/each}
      {/if}
      {#if active && noted.length > 0}
        {const isLeft = $derived(xOf(active) > width / 2)}
        <div
          aria-hidden="true"
          class="floating pointer-events-none absolute top-1 z-10 px-3 py-2 whitespace-nowrap tabular-nums"
          style:left={isLeft ? undefined : `${String(xOf(active) + BETWEEN)}px`}
          style:right={isLeft ? `${String(width - xOf(active) + BETWEEN)}px` : undefined}
        >
          <p class="text-note text-text-2">{columns[active.column]?.name}</p>
          {#each noted as one (one.key)}
            <p class="flex items-center gap-2">
              <Mark slot={one.slot} />
              <span class="font-semibold">{write(one.point.figure, one.row)}</span>
              <span class="text-text-2">{one.name}</span>
              {#if one.point.day !== undefined}
                <span class="ml-auto pl-2 text-note text-text-2">{words.format.date(one.point.day)}</span>
              {/if}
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
      <span bind:clientWidth={tickWidth} class="invisible absolute whitespace-nowrap">{longest}</span>
      {#each below as { tick, column } (column)}
        <span class="absolute top-1 whitespace-nowrap -translate-x-1/2" style:left="{xs[column] ?? 0}px">
          {tick}
        </span>
      {/each}
    </div>
  </div>
  {#if size === "page"}
    <!-- The same numbers for a screen reader. A band has the visible table below it. -->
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
            {#each series as one, row (one.key)}
              {const point = $derived(one.points[index])}
              <td>
                {#if point}{write(point.figure, row)}{/if}
                {#if point?.range}({t.range(amount(point.range.low), amount(point.range.high))}){/if}
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</div>

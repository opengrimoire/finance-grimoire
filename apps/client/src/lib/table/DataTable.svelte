<script lang="ts" generics="F extends Showable">
  import { explained, type Topic } from "$lib/explain/explainer.svelte";
  import { tick } from "svelte";
  import type { Showable } from "$lib/backend";
  import Amount from "$lib/figure/Amount.svelte";
  import Mark from "$lib/chart/Mark.svelte";
  import type { Slot } from "$lib/chart/chart";
  import { currencyOf, rowStyle } from "$lib/format/format";
  import { words } from "$lib/texts/index.svelte";
  import { labelWidthFor } from "./fit";
  import { isInRange, moveInGrid, type Position, rangeOf, toTabSeparated } from "./grid";
  import { type Cell, type Column, currenciesOf, figuresOf, type Row } from "./table";

  interface Props {
    /** Name of the table for a screen reader. */
    label: string;
    /** Oldest period first. The table opens at the newest one. */
    columns: readonly Column[];
    rows: readonly Row<F>[];
    /** What the line above the names of the columns is, if they do not say it. */
    overLabel?: string | undefined;
    /** What to know about all the numbers. */
    note?: string | undefined;
    /** Power of ten that money and shares are divided by. */
    scale: number;
    /** The number that is being checked. */
    marked?: Cell | undefined;
    /** The user wants to check a number, or to know why there is none. */
    oncheck: (cell: Cell, figure: F) => void;
    /** The keyboard moved to another number. */
    onmove?: ((cell: Cell, figure: F) => void) | undefined;
    /** The color of a row that is in the chart. */
    slotOf?: ((row: string) => Slot | undefined) | undefined;
    /** The user wants to add a row to the chart, or to remove it. */
    onpick?: ((row: string) => void) | undefined;
    /** Explains what a row is. */
    explain?: ((row: string) => Topic | undefined) | undefined;
  }

  const {
    label,
    columns,
    rows,
    overLabel,
    note,
    scale,
    marked,
    oncheck,
    onmove,
    slotOf,
    onpick,
    explain,
  }: Props = $props();

  const id = $props.id();
  let scroller = $state<HTMLElement>();
  /** Covers the lower edge while there are more lines. */
  let fade = $state<HTMLElement>();
  let table = $state<HTMLTableElement>();
  let block = $state<HTMLElement>();
  let labelWidth = $state(0);
  /** All periods have the same width, or their own until it is measured. */
  let columnWidth = $state<number>();
  /** A question can be longer than the labels, but not wider than what is visible. */
  let questionWidth = $state<number>();
  let headHeight = $state(0);
  let before = $state(false);
  let after = $state(false);
  let below = $state(false);
  /** The user left the table at its newest period. A change of size can move it, but does not change this. */
  let staysAtEnd = true;
  /** Widths of the table and of its area, for which the table is already in its place. */
  let settled = { content: 0, area: 0 };
  /** Space that the scroll bars take. An engine with floating scroll bars has none. */
  let bars = $state.raw({ right: 0, bottom: 0 });

  /** The cell that has the focus, or gets it with the Tab key. A label has no column. */
  let active = $state.raw<{ row: string; column?: string | undefined }>();
  /** Where a range starts. The active cell is its other end. */
  let anchor = $state.raw<Position>();

  const figures = $derived(rows.flatMap(figuresOf));
  const unit = $derived(words.format.tableUnit(figures, scale));
  /** The line above the table. */
  const above = $derived([unit, note].filter(Boolean).join(". "));
  /** The currencies of each column, for a company that changed the currency of its filings. */
  const currencies = $derived(currenciesOf(rows, columns.length));
  /** Whether the columns say their currency. They do not when all have the same ones, as in a comparison. */
  const hasCurrencyLine = $derived(new Set(currencies?.flatMap((codes) => codes.join() || [])).size > 1);
  const styles = $derived(rows.map((row) => rowStyle(figuresOf(row), scale)));
  const headings = $derived(rows.map((row) => row.figures.length === 0));

  /** Place of the active cell. It is the newest number of the first line until the user chooses one. */
  const at = $derived.by((): Position => {
    const first = Math.max(0, headings.indexOf(false));
    const row = rows.findIndex(({ key }) => key === active?.row);
    if (row === -1) return { row: first, column: headings[first] === false ? columns.length : 0 };
    if (active?.column === undefined || headings[row] === true) return { row, column: 0 };
    const column = columns.findIndex(({ key }) => key === active?.column);
    return { row, column: column === -1 ? columns.length : column + 1 };
  });
  const range = $derived(
    anchor && (anchor.row !== at.row || anchor.column !== at.column) ? rangeOf(anchor, at) : undefined,
  );

  /** Puts the keyboard back on the active cell, for example after a panel closed. */
  export function focus(): void {
    elementAt(at)?.focus({ preventScroll: true });
    reveal(at);
  }

  const elementAt = ({ row, column }: Position): HTMLElement | undefined =>
    table?.tBodies[0]?.rows[row]?.cells[column];

  function positionOf(target: EventTarget | null): Position | undefined {
    const cell =
      target instanceof Element ? target.closest<HTMLTableCellElement>("tbody th, tbody td") : null;
    const row = cell?.closest("tr")?.sectionRowIndex;
    return cell && row !== undefined ? { row, column: cell.cellIndex } : undefined;
  }

  function numberAt({ row, column }: Position): { cell: Cell; figure: F } | undefined {
    const [line, period] = [rows[row], columns[column - 1]];
    const figure = line?.figures[column - 1];
    return line && period && figure ? { cell: { row: line.key, column: period.key }, figure } : undefined;
  }

  /** Scrolls only as far as needed. The header and the labels cover a part of the scroll area. */
  function reveal(position: Position): void {
    const cell = elementAt(position)?.getBoundingClientRect();
    const area = scroller?.getBoundingClientRect();
    if (!cell || !area || !scroller) return;
    const top = area.top + headHeight;
    // The last line before the edge is half hidden by the fade.
    const bottom = area.top + scroller.clientHeight - (fade?.offsetHeight ?? 0);
    if (cell.top < top) scroller.scrollTop -= top - cell.top;
    else if (cell.bottom > bottom) scroller.scrollTop += cell.bottom - bottom;
    if (position.column === 0) return;
    const left = area.left + labelWidth;
    const right = area.left + scroller.clientWidth;
    if (cell.left < left) scroller.scrollLeft -= left - cell.left;
    else if (cell.right > right) scroller.scrollLeft += cell.right - right;
  }

  function go(to: Position, extend: boolean): void {
    if (!extend) anchor = undefined;
    else anchor ??= at;
    active = { row: rows[to.row]?.key ?? "", column: columns[to.column - 1]?.key };
    elementAt(to)?.focus({ preventScroll: true });
    reveal(to);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.altKey || event.metaKey) return;
    if (event.key === "Enter" && !event.ctrlKey) {
      const found = numberAt(at);
      if (!found) return;
      event.preventDefault();
      oncheck(found.cell, found.figure);
      return;
    }
    if (event.key === " " && !event.ctrlKey && !event.shiftKey && at.column === 0 && onpick) {
      event.preventDefault();
      pick(at.row);
      return;
    }
    if (event.ctrlKey && event.key.toLowerCase() === "a") {
      event.preventDefault();
      const last = { row: rows.length - 1, column: columns.length };
      if (!headings.includes(false)) return;
      go({ ...last, row: headings.lastIndexOf(false) }, false);
      anchor = { row: 0, column: 0 };
      return;
    }
    const rowHeight = elementAt(at)?.offsetHeight ?? 1;
    const page = Math.max(1, Math.floor(((scroller?.clientHeight ?? 0) - headHeight) / rowHeight) - 1);
    const to = moveInGrid(event.key, event.ctrlKey, at, { headings, columns: columns.length, page });
    if (!to) return;
    event.preventDefault();
    if (to.row === at.row && to.column === at.column) return;
    go(to, event.shiftKey);
    const found = numberAt(to);
    if (found && !event.shiftKey) onmove?.(found.cell, found.figure);
  }

  function onmousedown(event: MouseEvent): void {
    // The browser would select text up to here. Shift selects cells instead.
    if (event.shiftKey && positionOf(event.target)) event.preventDefault();
  }

  function onclick(event: MouseEvent): void {
    const to = positionOf(event.target);
    if (!to) return;
    // The user selected a part of the text with the pointer.
    if (!event.shiftKey && getSelection()?.isCollapsed === false) return;
    const column = headings[to.row] === true ? 0 : to.column;
    go({ row: to.row, column }, event.shiftKey);
    const found = event.shiftKey ? undefined : numberAt({ row: to.row, column });
    if (found) oncheck(found.cell, found.figure);
    else if (column === 0 && !event.shiftKey) pick(to.row);
  }

  /** A question has no numbers for the chart. */
  function pick(row: number): void {
    const line = rows[row];
    if (line && headings[row] === false) onpick?.(line.key);
  }

  /** Without a selection of text, a browser may send the event to the page and not to the focused cell. */
  function oncopy(event: ClipboardEvent): void {
    if (table?.contains(document.activeElement) !== true || event.defaultPrevented) return;
    if (getSelection()?.isCollapsed === false || !event.clipboardData) return;
    event.preventDefault();
    event.clipboardData.setData("text/plain", copied());
  }

  /** The chosen cells as a spreadsheet reads them. With the labels, the periods come too. */
  function copied(): string {
    const { top, bottom, left, right } = range ?? rangeOf(at, at);
    const lines = rows.slice(top, bottom + 1).map((row, index) => {
      const style = styles[top + index] ?? { scale };
      const numbers = columns.map((_, column) => {
        const figure = row.figures[column];
        return figure ? words.format.plain(figure, style) : "";
      });
      return [row.label, ...numbers].slice(left, right + 1);
    });
    if (left > 0 || right === 0) return toTabSeparated(lines);
    const periods = columns.map(({ over, name }, column) =>
      [over, name, hasCurrencyLine && currencies?.[column]?.join(", ")].filter(Boolean).join(" "),
    );
    return toTabSeparated([[unit, ...periods].slice(0, right + 1), ...lines]);
  }

  function measure(): void {
    if (!scroller) return;
    before = scroller.scrollLeft > 1;
    after = scroller.scrollLeft + scroller.clientWidth < scroller.scrollWidth - 1;
    below = scroller.scrollTop + scroller.clientHeight < scroller.scrollHeight - 1;
    bars = {
      right: scroller.offsetWidth - scroller.clientWidth,
      bottom: scroller.offsetHeight - scroller.clientHeight,
    };
  }

  function onscroll(): void {
    measure();
    // The engine also scrolls when the size changes, before the table can take its place again.
    if (scroller?.scrollWidth === settled.content && scroller.clientWidth === settled.area)
      staysAtEnd = !after;
  }

  /** Puts the table at its newest period, unless the user chose another place. */
  function settle(): void {
    if (!scroller) return;
    if (staysAtEnd) scroller.scrollLeft = scroller.scrollWidth;
    settled = { content: scroller.scrollWidth, area: scroller.clientWidth };
    measure();
  }

  /** Gives the periods one width and the labels the rest, so that no period is cut. */
  function fit(): void {
    const heads = table?.tHead?.rows[0]?.cells;
    if (!scroller || !block || !heads) return;
    const widths = [...heads].slice(1).map((head) => Math.ceil(head.getBoundingClientRect().width));
    const width = Math.max(0, ...widths);
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
    const bar = scroller.offsetWidth - scroller.clientWidth;
    columnWidth = width;
    const area = block.clientWidth - bar;
    labelWidth = labelWidthFor(area, width, widths.length, rem);
    questionWidth = Math.min(area, labelWidth + width * widths.length);
  }

  function revealMarked(): void {
    const row = rows.findIndex(({ key }) => key === marked?.row);
    const column = columns.findIndex(({ key }) => key === marked?.column);
    if (row !== -1 && column !== -1) reveal({ row, column: column + 1 });
  }

  // The newest period is at the right, so the table opens there and stays there when its space changes.
  const periods = $derived(columns.map(({ key }) => key).join("\n"));
  $effect(() => {
    const element = scroller;
    if (!element || !table || periods === "") return;
    fit();
    // The new widths apply before the browser paints.
    staysAtEnd = true;
    void tick().then(settle);
    const observer = new ResizeObserver(() => {
      fit();
      void tick().then(() => {
        settle();
        revealMarked();
      });
    });
    observer.observe(element);
    observer.observe(table);
    return () => {
      observer.disconnect();
    };
  });

  /** Draws the border of a range at the cells of its edge. */
  function edges(position: Position): string | undefined {
    if (!range || !isInRange(position, range)) return undefined;
    const line = (x: number, y: number): string =>
      `inset ${String(x)}px ${String(y)}px 0 var(--color-accent)`;
    const sides = [
      position.row === range.top && line(0, 1),
      position.row === range.bottom && line(0, -1),
      position.column === range.left && line(1, 0),
      position.column === range.right && line(-1, 0),
    ].filter((side) => side !== false);
    return sides.length === 0 ? undefined : sides.join(", ");
  }
</script>

<svelte:document {oncopy} />

<!-- The text of the labels is in line with the title above. Only the band under the pointer is wider. -->
<div bind:this={block} class="-ml-2 flex min-h-0 min-w-0 flex-col">
  {#if slotOf}
    <p id="{id}-chart" hidden>{words.t.chart.inChart}</p>
  {/if}
  {#if above !== ""}
    <p id="{id}-above" class="max-w-3xl pb-2 pl-2 text-note text-pretty text-text-2">{above}</p>
  {/if}
  <!-- The layers of the table stay inside it, so that they are never above a panel. -->
  <div class="relative isolate flex min-h-0 w-fit max-w-full flex-col">
    <div
      bind:this={scroller}
      class="relative min-h-0 snap-x snap-mandatory overflow-auto overscroll-x-contain pb-4"
      style:scroll-padding-left="{labelWidth}px"
      {onscroll}
    >
      <table
        bind:this={table}
        role="grid"
        aria-label={label}
        aria-describedby={above === "" ? undefined : `${id}-above`}
        aria-multiselectable="true"
        style:--labels={labelWidth === 0 ? undefined : `${String(labelWidth)}px`}
        style:--question={questionWidth === undefined ? undefined : `${String(questionWidth)}px`}
        class="w-max border-separate border-spacing-0 text-body tabular-nums"
        {onkeydown}
        {onmousedown}
        {onclick}
      >
        <thead bind:offsetHeight={headHeight}>
          <tr>
            <td
              class="sticky top-0 left-0 z-40 border-b border-rule-strong bg-surface pl-2 align-top text-note text-text-2"
            >
              {overLabel}
            </td>
            {#each columns as column, order (column.key)}
              <th
                scope="col"
                style:min-width={columnWidth === undefined ? undefined : `${String(columnWidth)}px`}
                class="sticky top-0 z-30 min-w-22 snap-start border-b border-rule-strong bg-surface px-2 pb-1 text-right align-bottom font-normal whitespace-nowrap text-text-2"
              >
                {#if column.over !== undefined}<span class="block text-note">{column.over}</span>{/if}
                {column.name}{#if hasCurrencyLine}
                  <span class="block text-note">{currencies?.[order]?.join(", ") || "\u00a0"}</span>
                {/if}
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each rows as row, index (row.key)}
            {const slot = $derived(slotOf?.(row.key))}
            {const topic = $derived(explain?.(row.key))}
            {const edge = $derived(row.total === true && "border-t border-rule")}
            <tr class="group">
              <th
                scope="row"
                tabindex={at.row === index && at.column === 0 ? 0 : -1}
                aria-selected={range && isInRange({ row: index, column: 0 }, range) ? true : undefined}
                aria-describedby={slot === undefined ? undefined : `${id}-chart`}
                style:padding-left="{row.depth + 0.5}rem"
                style:box-shadow={edges({ row: index, column: 0 })}
                class={[
                  "sticky left-0 h-row w-(--labels) max-w-(--labels) min-w-(--labels) bg-surface py-1 pr-4 text-left -outline-offset-2 group-hover:bg-hover",
                  row.days ? "align-top" : "align-bottom",
                  row.total === true ? "font-semibold" : "font-normal",
                  headings[index] === true && row.note === undefined && "text-text-2",
                  // A question stands above the shade of the edge.
                  row.note === undefined ? "z-10" : "z-20",
                  row.note !== undefined && index > 0 && "pt-4",
                  onpick &&
                    row.note === undefined && [
                      "cursor-pointer",
                      topic ? "hover:text-accent" : "hover:underline",
                    ],
                  range && isInRange({ row: index, column: 0 }, range) && "bg-hover",
                  edge,
                ]}
              >
                {#if row.note === undefined}
                  <span class={topic && "term"} {@attach explained(topic, !onpick)}>{row.label}</span>
                  {#if slot !== undefined}
                    <span class="ml-1 inline-block align-middle"><Mark {slot} /></span>
                  {/if}
                {:else}
                  <span class="block w-max max-w-[calc(var(--question)-1rem)]">
                    <span class="font-semibold">{row.label}</span>
                    <span class="ml-1 text-text-2">{row.note}</span>
                  </span>
                {/if}
              </th>
              {#if headings[index] === true}
                <td colspan={columns.length} class={["group-hover:bg-hover", edge]}></td>
              {:else}
                {#each row.figures as figure, order (columns[order]?.key)}
                  {const position = $derived({ row: index, column: order + 1 })}
                  {const isMarked = $derived(
                    marked?.row === row.key && marked.column === columns[order]?.key,
                  )}
                  {const isChosen = $derived(range !== undefined && isInRange(position, range))}
                  <td
                    tabindex={at.row === index && at.column === order + 1 ? 0 : -1}
                    aria-current={isMarked ? "true" : undefined}
                    aria-selected={isChosen ? true : undefined}
                    style:box-shadow={isMarked ? "inset 0 -2px 0 var(--color-rule-strong)" : edges(position)}
                    class={[
                      "h-row px-2 py-1 text-right whitespace-nowrap -outline-offset-2",
                      row.days ? "align-top" : "align-bottom",
                      figure && "cursor-pointer",
                      isMarked
                        ? "bg-marker"
                        : [
                            "group-hover:bg-hover",
                            figure && "decoration-1 underline-offset-3 hover:underline",
                            isChosen && "bg-hover",
                          ],
                      row.total === true && "font-semibold",
                      edge,
                    ]}
                  >
                    {#if figure}
                      <Amount {figure} style={styles[index] ?? { scale }} marked={isMarked} />
                      {const currency = $derived("value" in figure ? currencyOf(figure.unit) : undefined)}
                      {#if currency !== undefined && (currencies?.[order]?.length ?? 0) > 1}
                        <span class={["ml-1 text-note", !isMarked && "text-text-2"]}>{currency}</span>
                      {/if}
                      {const day = $derived(row.days?.[order])}
                      {#if day !== undefined}
                        <span class={["block text-note", !isMarked && "text-text-2"]}>
                          {words.format.date(day)}
                        </span>
                      {/if}
                    {:else}
                      <span class="text-note text-text-3">{words.t.noPeriod}</span>
                    {/if}
                  </td>
                {/each}
              {/if}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if before}
      <div
        class="pointer-events-none absolute top-0 z-10 w-2 bg-linear-to-r from-surface to-transparent"
        style:left="{labelWidth}px"
        style:bottom="{bars.bottom}px"
      ></div>
    {/if}
    {#if after}
      <div
        class="pointer-events-none absolute top-0 z-10 w-2 bg-linear-to-l from-surface to-transparent"
        style:right="{bars.right}px"
        style:bottom="{bars.bottom}px"
      ></div>
    {/if}
    {#if below}
      <div
        bind:this={fade}
        class="pointer-events-none absolute left-0 z-50 h-6 bg-linear-to-t from-surface to-transparent"
        style:right="{bars.right}px"
        style:bottom="{bars.bottom}px"
      ></div>
    {/if}
  </div>
</div>

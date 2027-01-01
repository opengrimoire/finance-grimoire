<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import type { Figure } from "$lib/backend";
  import type { Companies } from "$lib/data/companies.svelte";
  import type { DataList } from "$lib/data/list.svelte";
  import ListNotice from "$lib/data/ListNotice.svelte";
  import { noticeOf } from "$lib/data/notice";
  import { currencyOf } from "$lib/format/format";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import TextField from "$lib/parts/TextField.svelte";
  import type { Checked, SourcePanel } from "$lib/source/panel.svelte";
  import { words } from "$lib/texts/index.svelte";
  import CompanyRow from "./CompanyRow.svelte";
  import { findCompanies, inOrder, nameOf } from "./search";

  type Column = "revenue" | "change";

  interface Props {
    companies: Companies;
    list: DataList;
    panel: SourcePanel;
    onopen: (company: string) => void;
  }

  const { companies, list, panel, onopen }: Props = $props();

  /** Names this table for the source panel. */
  const TABLE = "companies";
  /** Revenue is in billions, with one decimal. */
  const STYLE = { scale: 9, decimals: 1 };

  let query = $state("");
  let field = $state<HTMLInputElement>();
  let hasFieldFocus = $state(false);
  let table = $state<HTMLElement>();

  const t = $derived(words.t.companies);
  const ordered = $derived(companies.all && inOrder(companies.all, companies.recent));
  const found = $derived(ordered && findCompanies(ordered, query));
  const isFiltered = $derived(query.trim() !== "");
  /** Enter in the field opens it. Without a query, it is the last company that the user opened. */
  const first = $derived(
    found?.[0] && (isFiltered || companies.recent.includes(found[0].id)) ? found[0] : undefined,
  );
  const figures = $derived(
    [...companies.briefs.values()].flatMap((brief) =>
      brief === "broken" || brief.summary === null ? [] : [brief.summary.revenue],
    ),
  );
  const unit = $derived(words.format.tableUnit(figures, STYLE.scale));
  const hasCurrencies = $derived(
    new Set(figures.flatMap((figure) => ("value" in figure ? [currencyOf(figure.unit)] : []))).size > 1,
  );
  const marked = $derived(panel.cellIn(TABLE));
  /** The device has nothing yet, and the answer of the server is on its way. */
  const isWaiting = $derived(companies.all?.length === 0 && list.state === undefined);
  const hasNotice = $derived(list.state !== undefined && noticeOf(list.state) !== undefined);

  /** Puts the keyboard in the search field, with its text chosen. */
  export function search(): void {
    field?.focus();
    field?.select();
  }

  function open(id: string): void {
    const company = companies.all?.find((one) => one.id === id);
    if (company?.ready === true) onopen(id);
    else if (company?.step.name === "idle" || company?.step.name === "failed") companies.download(id);
  }

  function check(id: string, column: Column, figure: Figure, button: HTMLElement): Checked {
    const company = companies.all?.find((one) => one.id === id);
    return {
      company: id,
      table: TABLE,
      cell: { row: id, column },
      label: t.numberOf(t[column], company ? nameOf(company) : id),
      period: figure.period,
      shown: figure,
      figure,
      focus: () => {
        // A search or new files can take the number away.
        (button.isConnected ? button : field)?.focus({ preventScroll: true });
      },
    };
  }

  function onfieldkey(event: KeyboardEvent): void {
    if (event.key === "Enter" && first !== undefined && !event.isComposing) {
      event.preventDefault();
      open(first.id);
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      table?.querySelector<HTMLElement>("[data-column=name]")?.focus();
    } else if (event.key === "Escape" && query !== "" && panel.checked === undefined) {
      event.preventDefault();
      query = "";
    }
  }

  /** The arrow keys move between the names and the numbers. The Tab key reaches the actions too. */
  function ontablekey(event: KeyboardEvent): void {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || !table) return;
    const here =
      event.target instanceof HTMLElement ? event.target.closest<HTMLElement>("[data-column]") : null;
    if (!here) return;
    const rows = [...table.querySelectorAll<HTMLElement>("[data-company]")].map((row) => [
      ...row.querySelectorAll<HTMLElement>("[data-column]"),
    ]);
    const row = rows.findIndex((cells) => cells.includes(here));
    const column = rows[row]?.indexOf(here) ?? 0;
    const sameColumn = (cells: readonly HTMLElement[] | undefined): HTMLElement | undefined =>
      cells?.find((cell) => cell.dataset["column"] === here.dataset["column"]) ?? cells?.[0];
    const targets: Readonly<Record<string, HTMLElement | undefined>> = {
      ArrowUp: row === 0 ? field : sameColumn(rows[row - 1]),
      ArrowDown: sameColumn(rows[row + 1]),
      ArrowLeft: rows[row]?.[column - 1],
      ArrowRight: rows[row]?.[column + 1],
      Home: sameColumn(rows[0]),
      End: sameColumn(rows.at(-1)),
    };
    if (!Object.hasOwn(targets, event.key)) return;
    event.preventDefault();
    const next = targets[event.key];
    next?.focus();
    if (next) follow(next);
  }

  /** The open panel shows the number that the keyboard is on. */
  function follow(button: HTMLElement): void {
    const id = button.closest<HTMLElement>("[data-company]")?.dataset["company"];
    const brief = id === undefined ? undefined : companies.briefs.get(id);
    const column = button.dataset["column"];
    if (id === undefined || brief === undefined || brief === "broken" || brief.summary === null) return;
    const figure = column === "revenue" ? brief.summary.revenue : brief.summary.change;
    if ((column === "revenue" || column === "change") && figure)
      panel.follow(check(id, column, figure, button));
  }

  // New files change a number, or take it away.
  $effect(() => {
    const checked = panel.checked;
    if (checked?.table !== TABLE) return;
    const brief = companies.briefs.get(checked.cell.row);
    const summary = brief === undefined || brief === "broken" ? null : brief.summary;
    if (checked.shown === summary?.revenue || checked.shown === summary?.change) return;
    untrack(() => {
      panel.close();
    });
  });

  onMount(() => {
    companies.askAgain();
  });

  function retry(): void {
    void companies.follow().then(tick).then(search);
  }
</script>

{#snippet head(name: string, kind: string, over?: string)}
  <div role="columnheader" class={["flex flex-col justify-end border-b border-rule-strong px-2 pb-1", kind]}>
    {#if over !== undefined}<span class="text-note">{over}</span>{/if}
    {name}
  </div>
{/snippet}

<div class="@container h-full overflow-auto px-6 py-4">
  <ListNotice {list} />
  {#if companies.isBroken}
    <Notice>
      {words.t.problems.data}
      {#snippet action()}
        <Button onclick={retry}>{words.t.problems.retry}</Button>
      {/snippet}
    </Notice>
  {:else if companies.all === undefined || isWaiting}
    <TableShape label={words.t.preparing} columns={3} />
  {:else if companies.all.length === 0}
    {#if !hasNotice}<p>{t.none}</p>{/if}
  {:else}
    <div class="max-w-80">
      <TextField
        label={t.search}
        labelHidden
        placeholder={t.search}
        type="search"
        bind:value={query}
        attach={(input: HTMLInputElement) => {
          field = input;
          input.focus({ preventScroll: true });
        }}
        onkeydown={onfieldkey}
        onfocus={() => (hasFieldFocus = true)}
        onblur={() => (hasFieldFocus = false)}
      />
    </div>
    <p class="sr-only" aria-live="polite">
      {#if isFiltered && first}{t.found(found?.length ?? 0, nameOf(first))}{/if}
    </p>
    {#if found?.length === 0}
      <p class="mt-6" role="status">{t.notFound}</p>
    {:else}
      <!-- The text is in line with the field. Only the band under the pointer is wider. -->
      <div class="-mx-2 mt-4 max-w-[66rem]">
        <p class="min-h-4 px-2 pb-2 text-note text-text-2">{unit}</p>
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <div
          bind:this={table}
          role="table"
          aria-label={t.label}
          class="companies grid"
          onkeydown={ontablekey}
        >
          <div role="row" class="col-span-full grid grid-cols-subgrid text-text-2">
            {@render head(t.name, "")}
            {@render head(t.ticker, "@max-lg:hidden")}
            {@render head(t.industry, "@max-4xl:hidden")}
            {@render head(t.last, "text-right @max-lg:hidden")}
            {@render head(t.revenue, "text-right", t.months)}
            {@render head(t.change, "text-right", t.year)}
          </div>
          {#each found as company (company.id)}
            <CompanyRow
              {company}
              {companies}
              brief={companies.briefs.get(company.id)}
              style={STYLE}
              {hasCurrencies}
              isFirst={hasFieldFocus && company === first}
              marked={marked?.row === company.id ? marked.column : undefined}
              onopen={() => {
                onopen(company.id);
              }}
              oncheck={(column: Column, figure: Figure, button: HTMLElement) => {
                panel.toggle(check(company.id, column, figure, button));
              }}
            />
          {/each}
        </div>
      </div>
    {/if}
  {/if}
</div>

<style>
  .companies {
    grid-template-columns:
      minmax(8rem, 12rem) 7rem minmax(0, 1fr)
      [numbers] 7.5rem 6.5rem 6.5rem auto;
  }

  /* The industry needs about 18rem to stay in one line. */
  @container (width < 56rem) {
    .companies {
      grid-template-columns: minmax(0, 1fr) 7rem [numbers] 7.5rem 6.5rem 6.5rem auto;
    }
  }

  @container (width < 48rem) {
    .companies {
      grid-template-columns: minmax(0, 1fr) 7rem [numbers] 7.5rem 6.5rem 6.5rem;
    }
  }

  @container (width < 32rem) {
    .companies {
      grid-template-columns: minmax(0, 1fr) [numbers] 6.5rem 6.5rem;
    }
  }
</style>

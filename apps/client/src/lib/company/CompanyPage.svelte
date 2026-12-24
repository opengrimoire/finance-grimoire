<script lang="ts">
  import {
    type Backend,
    type Figure,
    type Filing,
    type ReportedStatement,
    type StatementName,
    STATEMENTS,
  } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import Select from "$lib/parts/Select.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import type { Checked, SourcePanel } from "$lib/source/panel.svelte";
  import { reportedTable } from "$lib/statements/reported";
  import DataTable from "$lib/table/DataTable.svelte";
  import type { Cell } from "$lib/table/table";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    company: string;
    /** Its name, or its short name until the app knows it. */
    name: string;
  }

  const { backend, panel, company, name }: Props = $props();

  let statement = $state<StatementName>("income");
  /** Filing that the user chose, or none for the newest one. */
  let chosen = $state<string>();
  /** Newest filing that has the statement. */
  let newest = $state<string>();
  /** The lists stay on the page while another statement is prepared, so the keyboard stays on them. */
  let filings = $state.raw<readonly Filing[]>([]);
  let content = $state<HTMLElement>();
  let table = $state<ReturnType<typeof DataTable>>();

  const t = $derived(words.t.statements);
  const accession = $derived(chosen ?? newest);
  let statements = $derived(load(company, statement));

  async function load(id: string, statement: StatementName): Promise<readonly ReportedStatement[]> {
    const [listed, all] = await Promise.all([backend.filings(id), backend.reportedStatements(id, statement)]);
    filings = listed;
    newest = all[0]?.filing.accession;
    return all;
  }

  function retry(): void {
    // The button goes away, so the focus moves to the place of the new content.
    content?.focus();
    statements = load(company, statement);
  }

  function check(shown: ReportedStatement, id: string, cell: Cell, figure: Figure): Checked {
    return {
      company,
      table: id,
      cell,
      figure,
      label: shown.rows[Number(cell.row)]?.label ?? "",
      focus: () => table?.focus(),
    };
  }
</script>

<div class="flex h-full flex-col gap-4 px-6 pt-4">
  <h1 class="text-name font-semibold">{name}</h1>
  <div class="flex flex-wrap gap-4">
    <Select
      label={t.label}
      options={STATEMENTS.map((value) => ({ value, label: t[value] }))}
      value={statement}
      onselect={(value) => {
        panel.clear();
        statement = value;
      }}
    />
    {#if accession !== undefined}
      <Select
        label={t.filing}
        options={filings.map((filing) => ({
          value: filing.accession,
          label: `${filing.form}, ${words.format.date(filing.period)}`,
        }))}
        value={accession}
        onselect={(value) => {
          panel.clear();
          chosen = value;
        }}
      />
    {/if}
  </div>
  <div bind:this={content} tabindex="-1" class="flex min-h-0 flex-1 flex-col outline-none">
    {#await statements}
      <TableShape label={words.t.preparing} />
    {:then all}
      {const shown = $derived(all.find(({ filing }) => filing.accession === accession))}
      {#if shown}
        {const id = $derived(`${shown.filing.accession} ${statement}`)}
        {#key id}
          <DataTable
            bind:this={table}
            label={t[statement]}
            {...reportedTable(shown, words.t, words.format)}
            marked={panel.cellIn(id)}
            oncheck={(cell: Cell, figure: Figure) => {
              panel.toggle(check(shown, id, cell, figure));
            }}
            onmove={(cell: Cell, figure: Figure) => {
              panel.follow(check(shown, id, cell, figure));
            }}
          />
        {/key}
      {:else}
        <p>{accession === undefined ? t.none : t.notInFiling}</p>
      {/if}
    {:catch}
      <Notice>
        {words.t.problems.data}
        {#snippet action()}
          <Button onclick={retry}>{words.t.problems.retry}</Button>
        {/snippet}
      </Notice>
    {/await}
  </div>
</div>

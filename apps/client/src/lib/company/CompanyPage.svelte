<script lang="ts">
  import {
    type Backend,
    type Figure,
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
  }

  const { backend, panel, company }: Props = $props();

  let name = $state<StatementName>("income");
  /** Filing that the user chose, or the newest one. */
  let accession = $state<string>();
  let table = $state<ReturnType<typeof DataTable>>();

  const t = $derived(words.t.statements);
  let statements = $derived(backend.reportedStatements(company, name));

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

<div class="flex h-full flex-col gap-4 px-6 pt-4 pb-4">
  <h1 class="text-name font-semibold">{company.toUpperCase()}</h1>
  {#await statements}
    <TableShape label={words.t.preparing} />
  {:then all}
    {const shown = $derived(all.find(({ filing }) => filing.accession === accession) ?? all[0])}
    {#if shown}
      {const id = $derived(`${shown.filing.accession} ${name}`)}
      {const content = $derived(reportedTable(shown, words.t, words.format))}
      <div class="flex flex-wrap gap-4">
        <Select
          label={t.label}
          options={STATEMENTS.map((value) => ({ value, label: t[value] }))}
          value={name}
          onselect={(value) => {
            panel.clear();
            name = value;
          }}
        />
        <Select
          label={t.filing}
          options={all.map(({ filing, periods }) => ({
            value: filing.accession,
            label: `${filing.form}, ${words.format.date(periods[0]?.end ?? filing.filed)}`,
          }))}
          value={shown.filing.accession}
          onselect={(value) => {
            panel.clear();
            accession = value;
          }}
        />
      </div>
      {#key id}
        <DataTable
          bind:this={table}
          label={t[name]}
          {...content}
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
      <p>{t.none}</p>
    {/if}
  {:catch}
    <Notice>
      {words.t.problems.data}
      {#snippet action()}
        <Button onclick={() => (statements = backend.reportedStatements(company, name))}>
          {words.t.problems.retry}
        </Button>
      {/snippet}
    </Notice>
  {/await}
</div>

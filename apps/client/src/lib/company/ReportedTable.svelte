<script lang="ts">
  import type { Backend, Figure, Filing, ReportedStatement, StatementName } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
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
    statement: StatementName;
    /** Filing that the user chose, or none for the newest one. */
    chosen: string | undefined;
    /** Filings of the company. The table fills the list. */
    filings: readonly Filing[];
    /** Newest filing that has the statement. The table finds it. */
    newest: string | undefined;
    /** The button to try again goes away, so the focus moves to the place of the new content. */
    onretry: () => void;
  }

  let {
    backend,
    panel,
    company,
    statement,
    chosen,
    filings = $bindable(),
    newest = $bindable(),
    onretry,
  }: Props = $props();

  let table = $state<ReturnType<typeof DataTable>>();

  const t = $derived(words.t.statements);
  const accession = $derived(chosen ?? newest);
  let statements = $derived(load(company, statement));

  async function load(id: string, name: StatementName): Promise<readonly ReportedStatement[]> {
    const [listed, all] = await Promise.all([backend.filings(id), backend.reportedStatements(id, name)]);
    filings = listed;
    newest = all[0]?.filing.accession;
    return all;
  }

  function retry(): void {
    onretry();
    statements = load(company, statement);
  }

  function check(shown: ReportedStatement, id: string, cell: Cell, figure: Figure): Checked {
    return {
      company,
      table: id,
      cell,
      label: shown.rows[Number(cell.row)]?.label ?? "",
      period: figure.period,
      shown: figure,
      figure,
      focus: () => table?.focus(),
    };
  }
</script>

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

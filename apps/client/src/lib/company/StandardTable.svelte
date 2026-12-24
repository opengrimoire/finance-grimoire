<script lang="ts">
  import type {
    Backend,
    Heading,
    KeyedNumber,
    PeriodsName,
    StandardStatement,
    StatementName,
  } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import type { Checked, SourcePanel } from "$lib/source/panel.svelte";
  import { columnKey, measureLabel, standardTable } from "$lib/statements/standard";
  import DataTable from "$lib/table/DataTable.svelte";
  import type { Cell } from "$lib/table/table";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    company: string;
    /** Bytes of the company on this device. New files change it. */
    used: number;
    statement: StatementName;
    periods: PeriodsName;
    /** How many years to show, or none for all. */
    years: number | undefined;
    /** The button to try again goes away, so the focus moves to the place of the new content. */
    onretry: () => void;
  }

  const { backend, panel, company, used, statement, periods, years, onretry }: Props = $props();

  /** A statement with the choices that it answers, because the choices can be ahead of it. */
  interface Answer {
    readonly id: string;
    readonly statement: StatementName;
    readonly content: StandardStatement;
  }

  let table = $state<ReturnType<typeof DataTable>>();
  /** The last table stays on the page until the next one is ready. */
  let answer = $state.raw<Answer>();
  let isBroken = $state(false);
  let tries = $state(0);

  const content = $derived(
    answer && standardTable(answer.content, answer.statement, years, words.t, words.format),
  );

  /** New files and another try do not change the question, but its answer. */
  const question = $derived({ company, statement, periods, used, tries });

  $effect(() => {
    const { company: asked, statement: name, periods: kind } = question;
    const id = `${name} ${kind}`;
    let isOld = false;
    backend.statement(asked, name, kind).then(
      (next) => {
        if (isOld) return;
        // The files behind the number are new ones.
        if (panel.cellIn(id)) panel.close();
        answer = { id, statement: name, content: next };
        isBroken = false;
      },
      (error: unknown) => {
        console.error(error);
        if (!isOld) isBroken = true;
      },
    );
    return () => {
      isOld = true;
    };
  });

  function retry(): void {
    onretry();
    tries += 1;
  }

  const headingOf = ({ content: { columns } }: Answer, column: string): Heading | undefined =>
    columns.find((heading) => columnKey(heading) === column);

  function check(from: Answer, cell: Cell, shown: KeyedNumber): Checked | undefined {
    const heading = headingOf(from, cell.column);
    if (!heading) return undefined;
    return {
      company,
      table: from.id,
      cell,
      label: measureLabel(shown.key.measure, words.t),
      period: heading.period,
      shown,
      figure: async () => {
        const figure = await backend.figure(company, shown.key);
        if (!figure)
          throw new Error(`The company ${company} has no number for ${cell.row} in ${cell.column}`);
        return figure;
      },
      focus: () => table?.focus(),
    };
  }
</script>

{#if isBroken}
  <Notice>
    {words.t.problems.data}
    {#snippet action()}
      <Button onclick={retry}>{words.t.problems.retry}</Button>
    {/snippet}
  </Notice>
{:else if !answer || !content}
  <TableShape label={words.t.preparing} />
{:else if content.columns.length === 0}
  <p>{words.t.company.noPeriods}</p>
{:else}
  {const from = $derived(answer)}
  {#key from.id}
    <DataTable
      bind:this={table}
      label={words.t.statements[from.statement]}
      {...content}
      marked={panel.cellIn(from.id)}
      oncheck={(cell: Cell, shown: KeyedNumber) => {
        const next = check(from, cell, shown);
        if (next) panel.toggle(next);
      }}
      onmove={(cell: Cell, shown: KeyedNumber) => {
        const next = check(from, cell, shown);
        if (next) panel.follow(next);
      }}
    />
  {/key}
{/if}

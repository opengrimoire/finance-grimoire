<script lang="ts">
  import type { Backend, Figure, Filing, ReportedStatement, StatementName } from "$lib/backend";
  import { type Exporter, tableOffers } from "$lib/export/exporter.svelte";
  import { reportedExport } from "$lib/export/reported";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import type { Checked, SourcePanel } from "$lib/source/panel.svelte";
  import { reportedTable } from "$lib/statements/reported";
  import DataTable from "$lib/table/DataTable.svelte";
  import type { Cell } from "$lib/table/table";
  import { words } from "$lib/texts/index.svelte";
  import { Latest } from "./latest.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    exporter: Exporter;
    company: string;
    /** The version of the data of the company. Another one needs new answers. */
    revision: string;
    statement: StatementName;
    /** Filing that the user chose, or none for the newest one that has the statement. */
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
    exporter,
    company,
    revision,
    statement,
    chosen,
    filings = $bindable(),
    newest = $bindable(),
    onretry,
  }: Props = $props();

  /** A statement with the choices that it answers, because the choices can be ahead of it. */
  interface Answer {
    readonly statement: StatementName;
    readonly chosen: string | undefined;
    readonly filings: readonly Filing[];
    readonly content: ReportedStatement | null;
  }

  let table = $state<ReturnType<typeof DataTable>>();

  const t = $derived(words.t.statements);
  const latest = new Latest(
    // New files do not change the question, but its answer.
    () => ({ company, statement, chosen, revision }),
    async (asked): Promise<Answer> => {
      const [listed, content] = await Promise.all([
        backend.filings(asked.company),
        backend.reportedStatement(asked.company, asked.statement, asked.chosen),
      ]);
      return { statement: asked.statement, chosen: asked.chosen, filings: listed, content };
    },
    (next) => {
      panel.renew(next?.content ? idOf(next.content, next.statement) : undefined);
      if (!next) return;
      ({ filings } = next);
      if (next.chosen === undefined) newest = next.content?.filing.accession;
    },
  );
  const answer = $derived(latest.answer);

  $effect(() => {
    if (latest.isBroken || !answer?.content) return undefined;
    const { content, statement: name } = answer;
    const { owner } = exporter;
    const { form } = content.filing;
    const title = [owner, t[name], form, content.periods[0]?.end ?? ""].join(", ");
    return exporter.offer(
      tableOffers(title, () => Promise.resolve(reportedExport(content, owner, title, words))),
    );
  });

  const idOf = ({ filing }: ReportedStatement, name: StatementName): string => `${filing.accession} ${name}`;

  function retry(): void {
    onretry();
    latest.retry();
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

{#if latest.isBroken}
  <Notice>
    {words.t.problems.data}
    {#snippet action()}
      <Button onclick={retry}>{words.t.problems.retry}</Button>
    {/snippet}
  </Notice>
{:else if !answer}
  <TableShape label={words.t.preparing} />
{:else if answer.content}
  {const shown = $derived(answer.content)}
  {const id = $derived(idOf(shown, answer.statement))}
  {#key id}
    <!-- Filings are in English in every language of the app. -->
    <h2 lang="en" class="font-semibold">{shown.title}</h2>
    <DataTable
      bind:this={table}
      label={t[answer.statement]}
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
  <p>{answer.chosen === undefined ? t.none : t.notInFiling}</p>
{/if}

<script lang="ts">
  import { measureTopic, standardName } from "$lib/explain/topics";
  import type { Backend, CompanyStatus, Figure, PeriodsName, StatementName } from "$lib/backend";
  import { MOST_PICKED, slotOf, toggled } from "$lib/chart/band";
  import ChartBand from "$lib/chart/ChartBand.svelte";
  import PeriodChoices from "$lib/company/PeriodChoices.svelte";
  import { Latest } from "$lib/company/latest.svelte";
  import { inOrder, nameOf } from "$lib/company/search";
  import type { Companies } from "$lib/data/companies.svelte";
  import { comparedExport } from "$lib/export/compare";
  import PageHeader from "$lib/export/PageHeader.svelte";
  import { Exporter, tableOffers } from "$lib/export/exporter.svelte";
  import Button from "$lib/parts/Button.svelte";
  import MultiSelect from "$lib/parts/MultiSelect.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import Segmented from "$lib/parts/Segmented.svelte";
  import Select from "$lib/parts/Select.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import type { Checked, SourcePanel } from "$lib/source/panel.svelte";
  import {
    measureLabel,
    measuresOf,
    periodsNote,
    periodsOf,
    tableLabel,
    type TableName,
  } from "$lib/statements/standard";
  import DataTable from "$lib/table/DataTable.svelte";
  import type { Cell } from "$lib/table/table";
  import { words } from "$lib/texts/index.svelte";
  import { compare, type Compared, type Content, indexFigure, standardGroups } from "./compare";
  import type { Comparison } from "./comparison.svelte";

  interface Props {
    backend: Backend;
    companies: Companies;
    panel: SourcePanel;
    comparison: Comparison;
    /** Opens the list of companies, for example to download another one. */
    oncompanies: () => void;
  }

  const { backend, companies, panel, comparison, oncompanies }: Props = $props();

  /** Stands between the companies of a question. */
  const SEPARATOR = " ";
  const TABLES: readonly TableName[] = ["income", "balance", "cash_flow", "ratios", "valuation"];
  /** Number of companies to start with. */
  const FIRST_COMPANIES = 3;

  // The backend never changes while the app is open.
  // svelte-ignore state_referenced_locally
  const exporter = new Exporter(backend, () => "");
  let content = $state<HTMLElement>();
  let exports = $state<ReturnType<typeof PageHeader>>();
  let table = $state<ReturnType<typeof DataTable>>();

  const t = $derived(words.t.compare);
  /** Only the companies on this device have numbers. */
  const ready = $derived(companies.all?.filter((company) => company.ready));
  const statusOf = (id: string | undefined): CompanyStatus | undefined =>
    ready?.find((company) => company.id === id);
  /** A company that was deleted leaves its place free. */
  const picked = $derived((comparison.picked ?? []).map((id) => statusOf(id)?.id));
  const chosen = $derived(picked.flatMap((id) => statusOf(id) ?? []));

  // The choice stays the same while the user opens other companies.
  $effect(() => {
    if (comparison.picked !== undefined || ready === undefined || ready.length === 0) return;
    comparison.picked = inOrder(ready, companies.recent)
      .slice(0, FIRST_COMPANIES)
      .map(({ id }) => id);
  });

  /** The numbers of the companies with the question that they answer. */
  interface Answer {
    readonly table: TableName;
    readonly periods: PeriodsName;
    readonly contents: readonly Omit<Content, "name">[];
    /** Companies whose numbers could not be read. */
    readonly broken: readonly string[];
  }

  async function read(
    company: string,
    name: TableName,
    periods: PeriodsName,
  ): Promise<Answer["contents"][number]> {
    if (name === "valuation") {
      const { statement, days } = await backend.valuation(company, periods);
      return { company, statement, days };
    }
    const statement =
      name === "ratios"
        ? await backend.ratios(company, periods)
        : await backend.statement(company, name satisfies StatementName, periods);
    return { company, statement };
  }

  const idOf = (from: Pick<Answer, "table" | "periods">): string =>
    ["compare", from.table, from.periods, comparison.measures[from.table], comparison.isIndexed].join(" ");

  /**
   * The companies as one text. A download anywhere makes new objects again and again, but the text stays the same,
   * so nothing is read again and an open source stays open.
   */
  const asked = $derived(chosen.map(({ id }) => id).join(SEPARATOR));
  /** New files and new rules do not change the companies, but their numbers. */
  const revisions = $derived(chosen.map(({ revision }) => revision).join(SEPARATOR));

  const latest = new Latest(
    () => ({
      asked,
      revisions,
      table: comparison.table,
      periods: comparison.shownPeriods,
    }),
    async ({ asked, table: name, periods }): Promise<Answer> => {
      const ids = asked.split(SEPARATOR).filter(Boolean);
      const results = await Promise.allSettled(ids.map((id) => read(id, name, periods)));
      const contents = results.flatMap((result) => (result.status === "fulfilled" ? [result.value] : []));
      const broken = ids.flatMap((id, index) => {
        const result = results[index];
        if (result?.status !== "rejected") return [];
        console.error(result.reason);
        return [id];
      });
      return { table: name, periods, contents, broken };
    },
    (next) => {
      if (latest.answer && panel.cellIn(idOf(latest.answer))) panel.renew(next && idOf(next));
    },
  );
  const answer = $derived(latest.answer);
  const named = $derived(
    answer?.contents.flatMap((one): Content[] => {
      const status = statusOf(one.company);
      return status ? [{ ...one, name: nameOf(status) }] : [];
    }),
  );
  const measure = $derived(answer && comparison.measures[answer.table]);
  const comparable = $derived.by(() => {
    if (!answer || !named || measure === undefined) return undefined;
    const { years, isIndexed } = comparison;
    return compare(named, { measure, periods: answer.periods, years, isIndexed }, words.t, words.format);
  });
  /** The companies by their accounting standard, if they follow more than one. */
  const standards = $derived(
    standardGroups(
      (named ?? []).map(({ company, name }) => {
        const brief = companies.briefs.get(company);
        const summary = brief === undefined || brief === "broken" ? null : brief.summary;
        return { name, standard: summary?.standard };
      }),
    ).map(({ standard, names }) => ({ standard: standardName(standard, words.t), names })),
  );
  /** What to know about the lines without numbers, with one sentence for each reason. A file has them too. */
  const gaps = $derived.by((): string[] => {
    const all = comparable?.remarks ?? [];
    const reasons = [...new Set(all.map(({ reason }) => reason))];
    const without = reasons.map((reason) =>
      t.remarks[reason](all.filter((one) => one.reason === reason).map(({ name }) => name)),
    );
    const hasNoBase =
      comparison.isIndexed && comparable?.base === undefined && all.length < (named?.length ?? 0);
    return [...(hasNoBase ? [t.noBase] : []), ...without];
  });
  /** The sentences below the table. A file says by itself which standards the companies follow. */
  const remarks = $derived([...(standards.length > 0 ? [t.standards(standards)] : []), ...gaps]);
  const broken = $derived((answer?.broken ?? []).flatMap((id) => statusOf(id) ?? []).map(nameOf));

  function change(choose: () => void): void {
    panel.clear();
    choose();
  }

  function toggle(company: string): void {
    const next = toggled(picked, company);
    if (next) change(() => (comparison.picked = next));
  }

  function retry(): void {
    content?.focus({ preventScroll: true });
    latest.retry();
  }

  /** Says what all numbers have in common. */
  function noteOf({ table: name, periods }: Answer): string {
    const period = periodsNote(name, periods, words.t);
    const base =
      comparable?.base === undefined ? undefined : t.base(comparable.base.over ?? "", comparable.base.name);
    return [base, period].filter(Boolean).join(". ");
  }

  $effect(() => {
    if (!answer || !comparable || measure === undefined || comparable.columns.length === 0) return undefined;
    // A file without one of the companies would look complete.
    if (answer.broken.length > 0) return undefined;
    const name = measureLabel(measure, words.t);
    const line = comparable.base === undefined ? name : t.indexOf(name);
    const title = [words.t.areas.compare, line, words.t.company.periods[answer.periods]].join(", ");
    const note = noteOf(answer);
    const source = {
      comparable,
      line,
      title,
      remarks: [...(note === "" ? [] : [`${note}.`]), ...gaps],
      hasPrices: answer.table === "valuation",
    };
    return exporter.offer(tableOffers(title, () => comparedExport(backend, source, words)));
  });

  /** Opens the list of files to export. */
  export function openExport(): void {
    exports?.open();
  }

  /** Reads a number with its source. An index is made here, from two numbers of the core. */
  async function figureOf(shown: Compared): Promise<Figure> {
    const find = async (key: Compared["key"]): Promise<Figure> => {
      const figure = await backend.figure(shown.company, key);
      if (!figure) throw new Error(`The company ${shown.company} has no number for ${key.measure}`);
      return figure;
    };
    if (shown.base === undefined) return find(shown.key);
    const [figure, base] = await Promise.all([find(shown.key), find(shown.base)]);
    return indexFigure(figure, base, shown);
  }

  function check(from: string, cell: Cell, shown: Compared, plot?: HTMLElement): Checked {
    const name = measureLabel(shown.key.measure, words.t);
    const owner = statusOf(shown.company);
    return {
      company: shown.company,
      owner: owner && nameOf(owner),
      table: from,
      cell,
      label: shown.base === undefined ? name : t.indexOf(name),
      period: shown.period,
      shown,
      figure: () => figureOf(shown),
      focus: () => {
        if (plot?.isConnected) plot.focus({ preventScroll: true });
        else table?.focus();
      },
    };
  }
</script>

<div class="h-full overflow-y-auto">
  <div class="flex h-full flex-col gap-4 px-6 pt-4">
    <PageHeader bind:this={exports} {exporter}>
      <h1 class="text-name font-semibold">{words.t.areas.compare}</h1>
    </PageHeader>
    <div bind:this={content} tabindex="-1" class="flex shrink-0 grow flex-col gap-4 outline-none">
      {#if ready?.length === 0}
        <Notice>
          {t.noCompanies}
          {#snippet action()}
            <Button onclick={oncompanies}>{words.t.areas.companies}</Button>
          {/snippet}
        </Notice>
      {:else if ready}
        <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
          <MultiSelect
            label={t.companies(chosen.length, MOST_PICKED)}
            options={inOrder(ready, []).map((status) => ({ value: status.id, label: nameOf(status) }))}
            values={chosen.map(({ id }) => id)}
            full={chosen.length < MOST_PICKED ? undefined : t.full(MOST_PICKED)}
            ontoggle={toggle}
          />
          <Select
            label={t.table}
            labelHidden
            options={TABLES.map((value) => ({ value, label: tableLabel(value, words.t) }))}
            value={comparison.table}
            onselect={(value) => {
              change(() => (comparison.table = value));
            }}
          />
          <Select
            label={t.measure}
            labelHidden
            options={[...measuresOf(comparison.table)].map((value) => ({
              value,
              label: measureLabel(value, words.t),
            }))}
            value={comparison.measure}
            topic={measureTopic(
              comparison.measure,
              comparison.table === "ratios" || comparison.table === "valuation",
              words.t,
            )}
            onselect={(value: string) => {
              change(() => {
                comparison.chooseMeasure(value);
              });
            }}
          />
          <PeriodChoices choices={comparison} options={periodsOf(comparison.table)} {change} />
          <Segmented
            label={t.numbers}
            options={[
              { value: "values", label: t.values },
              { value: "index", label: t.index },
            ]}
            value={comparison.isIndexed ? "index" : "values"}
            onselect={(value) => {
              change(() => (comparison.isIndexed = value === "index"));
            }}
          />
        </div>
        {#if broken.length > 0}
          <Notice>
            {t.broken(broken)}
            {#snippet action()}
              <Button onclick={retry}>{words.t.problems.retry}</Button>
            {/snippet}
          </Notice>
        {/if}
        {#if chosen.length === 0}
          <p>{t.choose}</p>
        {:else if !answer || !comparable}
          <TableShape label={words.t.preparing} />
        {:else if comparable.columns.length === 0}
          {#if broken.length < chosen.length}<p>{t.noPeriods}</p>{/if}
        {:else}
          {const from = $derived(idOf(answer))}
          {const label = $derived(measureLabel(comparison.measures[answer.table], words.t))}
          {#key from}
            <ChartBand
              {label}
              columns={comparable.timeline}
              rows={comparable.rows}
              {picked}
              hasBars={answer.periods !== "last_twelve_months"}
              {remarks}
              marked={panel.cellIn(from)}
              oncheck={(cell: Cell, shown: Compared, plot: HTMLElement) => {
                panel.toggle(check(from, cell, shown, plot));
              }}
              onmove={(cell: Cell, shown: Compared, plot: HTMLElement) => {
                panel.follow(check(from, cell, shown, plot));
              }}
            />
            <div class="flex min-h-64 grow basis-0 flex-col">
              <DataTable
                bind:this={table}
                {label}
                overLabel={answer.table === "valuation" ? words.t.valuation.priceDay : t.end}
                note={noteOf(answer)}
                columns={comparable.columns}
                rows={comparable.rows}
                scale={comparable.scale}
                marked={panel.cellIn(from)}
                slotOf={(row: string) => slotOf(picked, row)}
                oncheck={(cell: Cell, shown: Compared) => {
                  panel.toggle(check(from, cell, shown));
                }}
                onmove={(cell: Cell, shown: Compared) => {
                  panel.follow(check(from, cell, shown));
                }}
              />
            </div>
          {/key}
        {/if}
      {/if}
    </div>
  </div>
</div>

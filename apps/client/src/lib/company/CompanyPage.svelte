<script lang="ts">
  import { untrack } from "svelte";
  import type { Backend, CompanyStatus, Place } from "$lib/backend";
  import PageHeader from "$lib/export/PageHeader.svelte";
  import { Exporter, type Offer } from "$lib/export/exporter.svelte";
  import { allStatements } from "$lib/export/standard";
  import Tabs from "$lib/parts/Tabs.svelte";
  import type { Companies } from "$lib/data/companies.svelte";
  import type { SourcePanel } from "$lib/source/panel.svelte";
  import Term from "$lib/explain/Term.svelte";
  import { comparisonTopic, standardName, standardTopic } from "$lib/explain/topics";
  import { words } from "$lib/texts/index.svelte";
  import { type Choices, TABS } from "./choices.svelte";
  import Filings from "./Filings.svelte";
  import Forecast from "./Forecast.svelte";
  import MissingFiles from "./MissingFiles.svelte";
  import { nameOf } from "./search";
  import Ratios from "./Ratios.svelte";
  import Statements from "./Statements.svelte";
  import Valuation from "./Valuation.svelte";

  interface Props {
    backend: Backend;
    companies: Companies;
    panel: SourcePanel;
    choices: Choices;
    company: string;
    /** What the core says about the company, or nothing until it answers. */
    status: CompanyStatus | undefined;
    /** Size of a `rem` compared with the usual 16 px. */
    zoom: number;
  }

  const { backend, companies, panel, choices, company, status, zoom }: Props = $props();

  const CONTENT = "company-content";

  // The backend never changes while the app is open.
  // svelte-ignore state_referenced_locally
  const exporter = new Exporter(backend, () => (status ? nameOf(status) : ""));

  let content = $state<HTMLElement>();
  let tabs = $state<ReturnType<typeof Tabs>>();
  let filings = $state<ReturnType<typeof Filings>>();
  let exports = $state<ReturnType<typeof PageHeader>>();
  /** What the user reads of a filing. It stays while another tab is open. */
  let read = $state.raw<Place>();

  const t = $derived(words.t.company);
  const profile = $derived(status?.profile);
  /** The accounting standard of the newest filing, when the summary of the company is here. */
  const standard = $derived.by(() => {
    const brief = companies.briefs.get(company);
    return brief === undefined || brief === "broken" ? undefined : brief.summary?.standard;
  });
  /** The files can go away while the page is open, for example when one of them is damaged. */
  const isMissing = $derived(status?.ready === false);

  /** Every tab offers the statements, because they are most of what the app knows about a company. */
  const always = $derived.by((): Offer[] => {
    if (status?.ready !== true) return [];
    const { owner } = exporter;
    return [
      {
        label: words.t.export.statements,
        format: "excel",
        title: [owner, t.tabs.statements].join(", "),
        tables: () => allStatements(backend, company, owner, words),
      },
    ];
  });

  $effect(() => {
    if (!isMissing) return;
    untrack(() => {
      panel.clear();
    });
  });

  /** Chooses a tab by its position and moves the keyboard to it. */
  export function chooseTab(position: number): void {
    tabs?.choose(position);
  }

  /** Opens the list of files to export. */
  export function openExport(): void {
    exports?.open();
  }

  /** Goes one step back inside the page. Returns whether there was one. */
  export function back(): boolean {
    if (!filings || !read) return false;
    filings.close();
    return true;
  }
</script>

<!-- The table and the filing scroll in their own area. With large text in a small window, the page scrolls too. -->
<div class="h-full overflow-y-auto">
  <div class="flex h-full flex-col gap-4 px-6 pt-4">
    <PageHeader bind:this={exports} {exporter} {always}>
      <div class="flex flex-wrap items-baseline gap-x-3">
        <h1 class="text-name font-semibold">{status ? nameOf(status) : ""}</h1>
        {#if profile}<p class="text-text-2">{profile.tickers.join(", ")}</p>{/if}
      </div>
      {#if profile}
        <p class="flex flex-wrap gap-x-3 text-note text-text-2">
          <span>{t.yearEnds(profile.exchange, words.format.month(profile.fiscal_year_end_month))}</span>
          {#if standard !== undefined}
            {const topic = $derived(standardTopic(standard, words.t))}
            {#if topic}
              <Term label={standardName(standard, words.t)} {topic} />
            {:else}
              <span>{standardName(standard, words.t)}</span>
            {/if}
          {/if}
          <Term
            label={t.comparisons[profile.comparison]}
            topic={comparisonTopic(profile.comparison, words.t)}
          />
        </p>
      {/if}
    </PageHeader>
    <Tabs
      bind:this={tabs}
      label={t.parts}
      tabs={TABS.map((value) => ({
        value,
        label: t.tabs[value],
      }))}
      value={choices.tab}
      onselect={(value) => {
        panel.clear();
        choices.tab = value;
      }}
      panel={CONTENT}
    />
    <div
      bind:this={content}
      id={CONTENT}
      role="tabpanel"
      tabindex="-1"
      aria-label={t.tabs[choices.tab]}
      class="flex shrink-0 grow flex-col gap-4 outline-none"
    >
      {#if status && isMissing}
        <MissingFiles company={status} {companies} onaction={() => content?.focus({ preventScroll: true })} />
      {:else if choices.tab === "filings"}
        <Filings
          bind:this={filings}
          bind:place={read}
          {backend}
          {company}
          {zoom}
          revision={status?.revision ?? ""}
        />
      {:else if choices.tab === "ratios"}
        <Ratios {backend} {panel} {choices} {exporter} {company} revision={status?.revision ?? ""} />
      {:else if choices.tab === "valuation"}
        <Valuation {backend} {panel} {choices} {exporter} {company} revision={status?.revision ?? ""} />
      {:else if choices.tab === "forecast"}
        <Forecast {backend} {panel} {exporter} {company} revision={status?.revision ?? ""} />
      {:else}
        <Statements {backend} {panel} {choices} {exporter} {company} revision={status?.revision ?? ""} />
      {/if}
    </div>
  </div>
</div>

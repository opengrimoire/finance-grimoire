<script lang="ts">
  import { untrack } from "svelte";
  import type { Backend, CompanyStatus, Place } from "$lib/backend";
  import Tabs from "$lib/parts/Tabs.svelte";
  import type { Companies } from "$lib/data/companies.svelte";
  import type { SourcePanel } from "$lib/source/panel.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { type Choices, type TabName, TABS } from "./choices.svelte";
  import Filings from "./Filings.svelte";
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

  /** Tabs that have something to show. The others keep their place. */
  const READY: ReadonlySet<TabName> = new Set<TabName>(["statements", "ratios", "valuation", "filings"]);
  const CONTENT = "company-content";

  let content = $state<HTMLElement>();
  let tabs = $state<ReturnType<typeof Tabs>>();
  let filings = $state<ReturnType<typeof Filings>>();
  /** What the user reads of a filing. It stays while another tab is open. */
  let read = $state.raw<Place>();

  const t = $derived(words.t.company);
  const profile = $derived(status?.profile);
  /** The files can go away while the page is open, for example when one of them is damaged. */
  const isMissing = $derived(status?.ready === false);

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
    <header>
      <div class="flex flex-wrap items-baseline gap-x-3">
        <h1 class="text-name font-semibold">{status ? nameOf(status) : ""}</h1>
        {#if profile}<p class="text-text-2">{profile.tickers.join(", ")}</p>{/if}
      </div>
      {#if profile}
        <p class="text-note text-text-2">
          {t.yearEnds(profile.exchange, words.format.month(profile.fiscal_year_end_month))}
        </p>
      {/if}
    </header>
    <Tabs
      bind:this={tabs}
      label={t.parts}
      tabs={TABS.map((value) => ({
        value,
        label: t.tabs[value],
        unavailable: READY.has(value) ? undefined : words.t.areas.inProgress,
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
        <Filings bind:this={filings} bind:place={read} {backend} {company} {zoom} used={status?.used ?? 0} />
      {:else if choices.tab === "ratios"}
        <Ratios {backend} {panel} {choices} {company} used={status?.used ?? 0} />
      {:else if choices.tab === "valuation"}
        <Valuation {backend} {panel} {choices} {company} used={status?.used ?? 0} />
      {:else}
        <Statements {backend} {panel} {choices} {company} used={status?.used ?? 0} />
      {/if}
    </div>
  </div>
</div>

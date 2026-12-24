<script lang="ts">
  import type { Backend, CompanyStatus } from "$lib/backend";
  import Tabs from "$lib/parts/Tabs.svelte";
  import type { SourcePanel } from "$lib/source/panel.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { type Choices, type TabName, TABS } from "./choices.svelte";
  import { nameOf } from "./search";
  import Statements from "./Statements.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    choices: Choices;
    company: string;
    /** What the core says about the company, or nothing until it answers. */
    status: CompanyStatus | undefined;
  }

  const { backend, panel, choices, company, status }: Props = $props();

  /** Tabs that have something to show. The others keep their place. */
  const READY: ReadonlySet<TabName> = new Set<TabName>(["statements"]);
  const CONTENT = "company-content";

  let tabs = $state<ReturnType<typeof Tabs>>();

  const t = $derived(words.t.company);
  const profile = $derived(status?.profile);

  /** Chooses a tab by its position and moves the keyboard to it. */
  export function chooseTab(position: number): void {
    tabs?.choose(position);
  }
</script>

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
    id={CONTENT}
    role="tabpanel"
    aria-label={t.tabs[choices.tab]}
    class="flex min-h-0 flex-1 flex-col gap-4"
  >
    <Statements {backend} {panel} {choices} {company} used={status?.used ?? 0} />
  </div>
</div>

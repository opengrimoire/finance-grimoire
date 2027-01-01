<script lang="ts">
  import Term from "$lib/explain/Term.svelte";
  import type { Explanation } from "$lib/texts/explanations/en";
  import type { Backend, Filing } from "$lib/backend";
  import { formName } from "$lib/filing/names";
  import { TRAITS } from "$lib/filing/sources";
  import { move } from "$lib/parts/options";
  import OriginalLink from "$lib/source/OriginalLink.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    backend: Backend;
    /** The newest one comes first. */
    filings: readonly Filing[];
    onopen: (filing: Filing) => void;
  }

  const { backend, filings, onopen }: Props = $props();

  let table = $state<HTMLElement>();

  const t = $derived(words.t.filings);

  /** The arrow keys move from one filing to the next. */
  function onkeydown(event: KeyboardEvent): void {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const buttons = [...(table?.querySelectorAll<HTMLElement>("[data-filing]") ?? [])];
    const row = event.target instanceof HTMLElement ? event.target.closest("[role=row]") : null;
    const from = buttons.findIndex((button) => row?.contains(button));
    const next = from < 0 ? undefined : move(event.key, from, buttons.length, "y");
    if (next === undefined) return;
    event.preventDefault();
    buttons[next]?.focus();
  }
</script>

{#snippet head(name: string, text?: Explanation)}
  <div role="columnheader" class="border-b border-rule-strong px-2 pb-1">
    {#if text}<Term label={name} topic={{ text }} />{:else}{name}{/if}
  </div>
{/snippet}

<!-- The text is in line with the tabs. Only the band under the pointer is wider. -->
<div class="relative -mx-2 min-h-64 grow basis-0 overflow-y-auto pb-4">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div bind:this={table} role="table" aria-label={t.label} class="filings grid max-w-[42rem]" {onkeydown}>
    <div role="row" class="col-span-full grid grid-cols-subgrid text-text-2">
      {@render head(t.form)}
      {@render head(t.period, words.t.explanations.words.period)}
      {@render head(t.filed, words.t.explanations.words.filed)}
      <div role="columnheader" class="border-b border-rule-strong">
        <span class="sr-only">{words.t.source.open}</span>
      </div>
    </div>
    {#each filings as filing (filing.accession)}
      {const name = $derived(formName(filing, words.t))}
      {const period = $derived(words.format.date(filing.period))}
      {const main = $derived(filing.documents[0])}
      <!-- The name covers the row, so a press anywhere opens the filing. The link is above it. -->
      <div
        role="row"
        class="relative col-span-full grid grid-cols-subgrid items-center border-b border-rule hover:bg-hover"
      >
        <div role="cell">
          {#if TRAITS[filing.source].hasPages}
            <button
              type="button"
              data-filing={filing.accession}
              class="flex min-h-control w-full flex-wrap items-center gap-x-2 px-2 py-1 text-left -outline-offset-2 after:absolute after:inset-0"
              onclick={() => {
                onopen(filing);
              }}
            >
              {name}
              {#if name !== filing.form}<span class="text-text-2">{filing.form}</span>{/if}
            </button>
          {:else}
            <!-- The report is a data file, so there is no page to open. -->
            <div class="flex min-h-control items-center px-2 py-1">{name}</div>
          {/if}
        </div>
        <div role="cell" class="px-2 whitespace-nowrap tabular-nums">{period}</div>
        <div role="cell" class="px-2 whitespace-nowrap tabular-nums">{words.format.date(filing.filed)}</div>
        <div role="cell" class="px-2">
          {#if main && TRAITS[filing.source].opens}
            <span class="relative">
              <OriginalLink {backend} address={main.url} label={t.openOf(name, period)} />
            </span>
          {/if}
        </div>
      </div>
    {/each}
  </div>
</div>

<style>
  .filings {
    grid-template-columns: minmax(min(9rem, 30%), 1fr) auto auto fit-content(14rem);
  }
</style>

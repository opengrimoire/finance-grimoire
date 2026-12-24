<script lang="ts">
  import type { CompanyStatus, Figure, Problem } from "$lib/backend";
  import type { Brief, Companies } from "$lib/data/companies.svelte";
  import { canGiveUp, canRetry } from "$lib/data/notice";
  import CheckButton from "$lib/figure/CheckButton.svelte";
  import type { Style } from "$lib/format/format";
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { nameOf } from "./search";

  interface Props {
    company: CompanyStatus;
    companies: Companies;
    brief: Brief | undefined;
    /** Style of the revenue, which is the same for all rows. */
    style: Style;
    /** Enter in the search field opens this company. */
    isFirst: boolean;
    /** Column of the number that is being checked. */
    marked: string | undefined;
    onopen: () => void;
    oncheck: (column: "revenue" | "change", figure: Figure, button: HTMLButtonElement) => void;
  }

  const { company, companies, brief, style, isFirst, marked, onopen, oncheck }: Props = $props();

  const id = $props.id();
  const step = $derived(company.step);
  const texts = $derived(words.t.companies);
  const name = $derived(nameOf(company));
  const profile = $derived(company.profile);
  const isActive = $derived(step.name === "waiting" || step.name === "downloading");
  const summary = $derived(brief === undefined || brief === "broken" ? undefined : brief.summary);
  const failure = $derived.by(() => {
    if (brief === "broken") return words.t.problems.data;
    if (step.name !== "failed") return "";
    const { problem } = step;
    const own: Partial<Record<Problem, string>> = texts.problems;
    if (problem === "expired") return words.t.list.expired(undefined);
    return own[problem] ?? words.t.list[problem];
  });
  const note = $derived.by(() => {
    if (step.name === "waiting") return texts.waiting;
    if (step.name === "downloading")
      return texts.progress(words.format.size(company.done), words.format.size(company.size));
    // The row itself starts the download, so it needs no button for it.
    if (step.name === "idle" && !company.ready) return texts.download(words.format.size(company.size));
    return "";
  });
  const actions = $derived.by(() => {
    const cancelling = { label: texts.cancel, run: cancel };
    if (isActive) return [cancelling];
    if (step.name === "failed") {
      const retrying = { label: words.t.problems.retry, run: download };
      return [
        ...(canRetry(step.problem) ? [retrying] : []),
        ...(canGiveUp(step.problem) ? [cancelling] : []),
      ];
    }
    const isOld = company.ready && company.size > 0;
    return isOld ? [{ label: texts.update(words.format.size(company.size)), run: download }] : [];
  });

  let opener = $state<HTMLButtonElement>();

  function download(): void {
    companies.download(company.id);
  }

  function cancel(): void {
    companies.cancel(company.id);
  }

  function open(): void {
    if (company.ready) onopen();
    else if (!isActive) download();
  }
</script>

{#snippet state()}
  <span id="{id}-note" class="mr-2 text-text-2 tabular-nums last:mr-0">{note}</span>
  {#if step.name === "downloading"}
    <div
      role="progressbar"
      aria-label={name}
      aria-valuemin={0}
      aria-valuemax={company.size}
      aria-valuenow={company.done}
      class="mr-2 h-1 w-20 bg-rule @max-3xl:hidden"
    >
      <div class="h-full bg-accent" style:width="{(100 * company.done) / Math.max(1, company.size)}%"></div>
    </div>
  {/if}
  {#each actions as action (action.label)}
    <div class="relative last:-mr-3">
      <Button
        kind="quiet"
        aria-label={texts.actionOf(action.label, name)}
        onclick={() => {
          // This button goes away with its action, so the focus moves to the row.
          opener?.focus({ preventScroll: true });
          action.run();
        }}
      >
        {action.label}
      </Button>
    </div>
  {/each}
{/snippet}

<!-- The name covers the row, so a press anywhere opens the company. The numbers and the actions are above it. -->
<div
  role="row"
  data-company={company.id}
  class={[
    "relative col-span-full grid grid-cols-subgrid items-center border-b border-rule hover:bg-hover",
    isFirst && "bg-hover",
  ]}
>
  <div role="cell">
    <button
      bind:this={opener}
      type="button"
      data-column="name"
      aria-disabled={(!company.ready && isActive) || undefined}
      aria-describedby={note === "" ? undefined : `${id}-note`}
      class="flex min-h-control w-full items-center px-2 py-1 text-left -outline-offset-2 after:absolute after:inset-0"
      onclick={open}
    >
      {name}
    </button>
  </div>
  <div role="cell" class="px-2 text-text-2 @max-lg:hidden">{profile?.tickers.join(", ")}</div>
  <div role="cell" class="px-2 text-text-2 @max-4xl:hidden">{profile?.industry[words.language]}</div>
  {#if company.ready}
    <div role="cell" class="px-2 text-right whitespace-nowrap tabular-nums @max-lg:hidden">
      {#if summary}{words.format.date(summary.last.period.end)}{/if}
    </div>
    <div role="cell" class="text-right">
      {#if summary}
        <CheckButton
          label={texts.numberOf(texts.revenue, name)}
          figure={summary.revenue}
          {style}
          data-column="revenue"
          marked={marked === "revenue"}
          oncheck={(button: HTMLButtonElement) => {
            oncheck("revenue", summary.revenue, button);
          }}
        />
      {/if}
    </div>
    <div role="cell" class="text-right">
      {#if summary?.change}
        {const change = $derived(summary.change)}
        <CheckButton
          label={texts.numberOf(texts.change, name)}
          figure={change}
          {style}
          data-column="change"
          marked={marked === "change"}
          oncheck={(button: HTMLButtonElement) => {
            oncheck("change", change, button);
          }}
        />
      {/if}
    </div>
    {#if note !== "" || actions.length > 0}
      <div role="cell" class="flex items-center justify-end gap-1 px-2 @max-3xl:col-span-full">
        {@render state()}
      </div>
    {/if}
  {:else}
    <div role="cell" class="status flex min-h-control flex-wrap items-center justify-end gap-1 px-2">
      {@render state()}
    </div>
  {/if}
  <!-- It is always here, because a screen reader ignores an area that appears together with its text. -->
  <div role="cell" aria-live="polite" class="col-span-full max-w-prose px-2 text-text-2 not-empty:pb-2">
    {failure}
  </div>
</div>

<style>
  /* The state of a company takes the place of its numbers. `CompaniesPage.svelte` names the columns. */
  .status {
    grid-column: numbers / -1;
  }
</style>

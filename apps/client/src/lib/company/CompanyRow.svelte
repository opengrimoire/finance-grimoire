<script lang="ts">
  import type { CompanyStatus, Problem } from "$lib/backend";
  import type { Companies } from "$lib/data/companies.svelte";
  import { canGiveUp, canRetry } from "$lib/data/notice";
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    company: CompanyStatus;
    companies: Companies;
    onopen: () => void;
  }

  const { company, companies, onopen }: Props = $props();

  const step = $derived(company.step);
  const texts = $derived(words.t.companies);
  const name = $derived(company.id.toUpperCase());
  const isActive = $derived(step.name === "waiting" || step.name === "downloading");
  /** The row itself starts the download, so it needs no button for it. */
  const isOffered = $derived(!company.ready && step.name === "idle");
  const failure = $derived.by(() => {
    if (step.name !== "failed") return "";
    const { problem } = step;
    const own: Partial<Record<Problem, string>> = texts.problems;
    if (problem === "expired") return words.t.list.expired(undefined);
    return own[problem] ?? words.t.list[problem];
  });
  const note = $derived.by(() => {
    if (isOffered) return texts.download(words.format.size(company.size));
    if (step.name === "waiting") return texts.waiting;
    if (step.name === "downloading")
      return texts.progress(words.format.size(company.done), words.format.size(company.size));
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

<li class="border-b border-rule">
  <div class="flex items-center gap-2">
    <button
      bind:this={opener}
      type="button"
      aria-disabled={(!company.ready && isActive) || undefined}
      class="flex min-h-control flex-1 items-center justify-between gap-4 px-3 text-left -outline-offset-2 hover:bg-hover"
      onclick={open}
    >
      <span>{name}</span>
      <span class="text-text-2 tabular-nums">{note}</span>
    </button>
    {#if step.name === "downloading"}
      <div
        role="progressbar"
        aria-label={name}
        aria-valuemin={0}
        aria-valuemax={company.size}
        aria-valuenow={company.done}
        class="h-1 w-24 bg-rule"
      >
        <div class="h-full bg-accent" style:width="{(100 * company.done) / Math.max(1, company.size)}%"></div>
      </div>
    {/if}
    {#each actions as action (action.label)}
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
    {/each}
  </div>
  <!-- It is always here, because a screen reader ignores an area that appears together with its text. -->
  <p aria-live="polite" class="max-w-prose px-3 text-text-2 not-empty:pb-2">{failure}</p>
</li>

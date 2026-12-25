<script lang="ts">
  import type { CompanyStatus } from "$lib/backend";
  import type { Companies } from "$lib/data/companies.svelte";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { type Action, actionsOf, failureOf, isActive, progressOf } from "./download";
  import Progress from "./Progress.svelte";

  interface Props {
    company: CompanyStatus;
    companies: Companies;
    /** A button goes away with its action, so the focus moves to the place of the new content. */
    onaction: () => void;
  }

  const { company, companies, onaction }: Props = $props();

  const t = $derived(words.t.companies);
  const failure = $derived(failureOf(company));
  const actions = $derived<readonly Action[]>(
    company.step.name === "idle"
      ? [
          {
            label: t.download(words.format.size(company.size)),
            run: () => {
              companies.download(company.id);
            },
          },
        ]
      : actionsOf(company, companies),
  );
</script>

{#snippet buttons()}
  {#each actions as action (action.label)}
    <Button
      onclick={() => {
        onaction();
        action.run();
      }}
    >
      {action.label}
    </Button>
  {/each}
{/snippet}

{#if isActive(company)}
  <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
    <p class="tabular-nums">{progressOf(company)}</p>
    {#if company.step.name === "downloading"}<Progress {company} />{/if}
    {@render buttons()}
  </div>
{:else}
  <Notice action={buttons}>{failure === "" ? t.notHere : failure}</Notice>
{/if}

<script lang="ts">
  import type { Backend } from "$lib/backend";
  import type { SourcePanel } from "$lib/source/panel.svelte";
  import type { Choices } from "./choices.svelte";
  import PeriodChoices from "./PeriodChoices.svelte";
  import StandardTable from "./StandardTable.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    choices: Choices;
    company: string;
    /** Bytes of the company on this device. */
    used: number;
  }

  const { backend, panel, choices, company, used }: Props = $props();

  let content = $state<HTMLElement>();
</script>

<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
  <PeriodChoices
    {choices}
    change={(choose: () => void) => {
      panel.clear();
      choose();
    }}
  />
</div>
<div bind:this={content} tabindex="-1" class="flex min-h-64 grow basis-0 flex-col outline-none">
  <StandardTable
    {backend}
    {panel}
    {company}
    {used}
    name="ratios"
    periods={choices.periods}
    years={choices.years}
    onretry={() => content?.focus()}
  />
</div>

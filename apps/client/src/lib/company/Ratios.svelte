<script lang="ts">
  import type { Backend } from "$lib/backend";
  import type { Exporter } from "$lib/export/exporter.svelte";
  import type { SourcePanel } from "$lib/source/panel.svelte";
  import type { Choices } from "./choices.svelte";
  import ChartSwitch from "./ChartSwitch.svelte";
  import PeriodChoices from "./PeriodChoices.svelte";
  import StandardTable from "./StandardTable.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    choices: Choices;
    exporter: Exporter;
    company: string;
    /** Bytes of the company on this device. */
    used: number;
  }

  const { backend, panel, choices, exporter, company, used }: Props = $props();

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
  <ChartSwitch />
</div>
<div bind:this={content} tabindex="-1" class="flex grow flex-col outline-none">
  <StandardTable
    {backend}
    {panel}
    {choices}
    {exporter}
    {company}
    {used}
    name="ratios"
    periods={choices.periods}
    onretry={() => content?.focus()}
  />
</div>

<script lang="ts">
  import { type Backend, type Filing, STATEMENTS } from "$lib/backend";
  import { formName } from "$lib/filing/names";
  import type { Exporter } from "$lib/export/exporter.svelte";
  import Segmented from "$lib/parts/Segmented.svelte";
  import Select from "$lib/parts/Select.svelte";
  import type { SourcePanel } from "$lib/source/panel.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { type Choices, FORMS } from "./choices.svelte";
  import ChartSwitch from "./ChartSwitch.svelte";
  import PeriodChoices from "./PeriodChoices.svelte";
  import ReportedTable from "./ReportedTable.svelte";
  import StandardTable from "./StandardTable.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    choices: Choices;
    exporter: Exporter;
    company: string;
    /** The version of the data of the company. Another one needs new answers. */
    revision: string;
  }

  const { backend, panel, choices, exporter, company, revision }: Props = $props();

  let content = $state<HTMLElement>();
  /** The list stays on the page while another statement is prepared, so the keyboard stays on it. */
  let filings = $state.raw<readonly Filing[]>([]);
  let newest = $state<string>();
  let chosen = $state<string>();

  const t = $derived(words.t.company);
  const accession = $derived(chosen ?? newest);
  const focusContent = (): void => content?.focus();

  /** Changes what the table shows. The number of the panel is no longer in it. */
  function change(choose: () => void): void {
    panel.clear();
    choose();
  }
</script>

<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
  <Select
    label={words.t.statements.label}
    labelHidden
    options={STATEMENTS.map((value) => ({ value, label: words.t.statements[value] }))}
    value={choices.statement}
    onselect={(value) => {
      change(() => (choices.statement = value));
    }}
  />
  {#if choices.form === "standard"}
    <PeriodChoices {choices} {change} />
  {:else if accession !== undefined}
    <Select
      label={words.t.statements.filing}
      labelHidden
      options={filings.map((filing) => ({
        value: filing.accession,
        label: `${formName(filing.form, words.t)}, ${words.format.date(filing.period)}`,
      }))}
      value={accession}
      onselect={(value) => {
        change(() => (chosen = value));
      }}
    />
  {/if}
  <Segmented
    label={t.formLabel}
    options={FORMS.map((value) => ({
      value,
      label: t.forms[value],
      topic: { text: words.t.explanations.words[value] },
    }))}
    value={choices.form}
    onselect={(value) => {
      change(() => (choices.form = value));
    }}
  />
  {#if choices.form === "standard"}
    <ChartSwitch />
  {/if}
</div>
<div
  bind:this={content}
  tabindex="-1"
  class={["flex grow flex-col outline-none", choices.form === "reported" && "min-h-64 basis-0"]}
>
  {#if choices.form === "standard"}
    <StandardTable
      {backend}
      {panel}
      {choices}
      {exporter}
      {company}
      {revision}
      name={choices.statement}
      periods={choices.periods}
      onretry={focusContent}
    />
  {:else}
    <ReportedTable
      {backend}
      {panel}
      {exporter}
      {company}
      {revision}
      statement={choices.statement}
      {chosen}
      bind:filings
      bind:newest
      onretry={focusContent}
    />
  {/if}
</div>

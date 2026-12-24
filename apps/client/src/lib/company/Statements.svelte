<script lang="ts">
  import { type Backend, type Filing, PERIODS, STATEMENTS } from "$lib/backend";
  import { formName } from "$lib/filing/names";
  import Segmented from "$lib/parts/Segmented.svelte";
  import Select from "$lib/parts/Select.svelte";
  import type { SourcePanel } from "$lib/source/panel.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { type Choices, FORMS, LENGTHS } from "./choices.svelte";
  import ReportedTable from "./ReportedTable.svelte";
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
    <Select
      label={t.periodsLabel}
      labelHidden
      options={PERIODS.map((value) => ({ value, label: t.periods[value] }))}
      value={choices.periods}
      onselect={(value) => {
        change(() => (choices.periods = value));
      }}
    />
    <Select
      label={t.lengthLabel}
      labelHidden
      options={LENGTHS.map((value) => ({ value, label: value === "all" ? t.allYears : t.years(value) }))}
      value={choices.length}
      onselect={(value) => {
        change(() => (choices.length = value));
      }}
    />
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
    options={FORMS.map((value) => ({ value, label: t.forms[value] }))}
    value={choices.form}
    onselect={(value) => {
      change(() => (choices.form = value));
    }}
  />
</div>
<div bind:this={content} tabindex="-1" class="flex min-h-64 grow basis-0 flex-col outline-none">
  {#if choices.form === "standard"}
    <StandardTable
      {backend}
      {panel}
      {company}
      {used}
      statement={choices.statement}
      periods={choices.periods}
      years={choices.years}
      onretry={focusContent}
    />
  {:else}
    <ReportedTable
      {backend}
      {panel}
      {company}
      {used}
      statement={choices.statement}
      {chosen}
      bind:filings
      bind:newest
      onretry={focusContent}
    />
  {/if}
</div>

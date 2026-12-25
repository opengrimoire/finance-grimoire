<script lang="ts">
  import Term from "$lib/explain/Term.svelte";
  import { formTopic } from "$lib/explain/topics";
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import type { Backend, Filing, Place, Section } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import type { Option } from "$lib/parts/options";
  import Select from "$lib/parts/Select.svelte";
  import OriginalLink from "$lib/source/OriginalLink.svelte";
  import { words } from "$lib/texts/index.svelte";
  import FilingPage from "./FilingPage.svelte";
  import { documentName, formName } from "./names";
  import SectionList from "./SectionList.svelte";

  interface Props {
    backend: Backend;
    company: string;
    filing: Filing;
    /** Document and section that the user reads. */
    place: Place;
    /** Size of a `rem` compared with the usual 16 px. */
    zoom: number;
    onmove: (place: Place) => void;
    /** Returns to the list of filings. */
    onclose: () => void;
  }

  const { backend, company, filing, place, zoom, onmove, onclose }: Props = $props();

  /** Value of the start of the document, which has no name in the page. */
  const START = "";

  /** Sections of the document, or nothing until the core answers. The page then has its final width. */
  let sections = $state.raw<readonly Section[]>();

  const t = $derived(words.t.filings);
  const document = $derived(filing.documents.find(({ name }) => name === place.document));
  const { accession } = $derived(filing);
  const name = $derived(place.document);
  const places = $derived<readonly Option<string>[]>([
    { value: START, label: t.start },
    ...(sections ?? []).map((section) => ({ value: section.place, label: section.label })),
  ]);

  $effect(() => {
    let isCurrent = true;
    const show = (found: readonly Section[]): void => {
      if (isCurrent) sections = found;
    };
    sections = undefined;
    backend.pageSections(company, accession, name).then(show, (error: unknown) => {
      // The page itself tells the user when it cannot be read.
      console.error(error);
      show([]);
    });
    return () => {
      isCurrent = false;
    };
  });

  /** Goes to a section, also when the user chose it before and then read on. */
  const topic = $derived(formTopic(filing.form, words.t));

  function choose(value: string): void {
    onmove({ ...place, anchor: value === START ? null : value });
  }
</script>

<div class="@container flex grow flex-col gap-3 pb-4">
  <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
    <div class="-ml-3">
      <Button kind="quiet" data-list onclick={onclose}>
        <ArrowLeft size="1rem" class="shrink-0" />
        {t.all}
      </Button>
    </div>
    <h2 class="text-section font-semibold">
      {#if topic}<Term label={formName(filing.form, words.t)} {topic} />{:else}{formName(
          filing.form,
          words.t,
        )}{/if}
      <span class="ml-1 text-body font-normal text-text-2">{filing.form}</span>
    </h2>
    <p class="text-text-2 tabular-nums">
      {t.dates(words.format.date(filing.period), words.format.date(filing.filed))}
    </p>
    {#if document}
      <div class="flex flex-wrap gap-x-4">
        <OriginalLink {backend} address={document.url} />
      </div>
    {/if}
    {#if filing.documents.length > 1}
      <Select
        label={t.document}
        labelHidden
        options={filing.documents.map((one) => ({
          value: one.name,
          label: documentName(one, filing.form, words.t),
        }))}
        value={name}
        onselect={(value) => {
          onmove({ ...place, document: value, anchor: null });
        }}
      />
    {/if}
    {#if places.length > 1}
      <div class="max-w-full min-w-0 @3xl:hidden">
        <Select
          label={t.sections}
          labelHidden
          options={places}
          value={place.anchor ?? START}
          repeats
          onselect={choose}
        />
      </div>
    {/if}
  </div>
  {#if sections}
    <div class="flex min-h-64 grow basis-0 gap-4">
      {#if places.length > 1}
        <div class="w-60 shrink-0 overflow-y-auto @max-3xl:hidden">
          <SectionList sections={places} value={place.anchor ?? START} onselect={choose} />
        </div>
      {/if}
      <div class="min-w-0 flex-1">
        <FilingPage {backend} {company} {place} {zoom} />
      </div>
    </div>
  {/if}
</div>

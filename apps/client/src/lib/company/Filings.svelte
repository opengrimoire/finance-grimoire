<script lang="ts">
  import { tick } from "svelte";
  import type { Backend, Filing, Place } from "$lib/backend";
  import FilingReader from "$lib/filing/FilingReader.svelte";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import { words } from "$lib/texts/index.svelte";
  import FilingList from "./FilingList.svelte";

  interface Props {
    backend: Backend;
    company: string;
    /** The version of the data of the company. Another one needs new answers. */
    revision: string;
    /** Size of a `rem` compared with the usual 16 px. */
    zoom: number;
    /** What the user reads, or nothing for the list. */
    place: Place | undefined;
  }

  let { backend, company, revision, zoom, place = $bindable() }: Props = $props();

  let content = $state<HTMLElement>();
  let filings = $state.raw<readonly Filing[]>();
  let isBroken = $state(false);
  let tries = $state(0);

  const opened = $derived(filings?.find(({ accession }) => accession === place?.accession));
  /** New files and another try do not change the question, but its answer. */
  const question = $derived({ company, revision, tries });

  $effect(() => {
    let isCurrent = true;
    backend.filings(question.company).then(
      (found) => {
        if (!isCurrent) return;
        filings = found;
        isBroken = false;
      },
      (error: unknown) => {
        if (!isCurrent) return;
        isBroken = true;
        console.error(error);
      },
    );
    return () => {
      isCurrent = false;
    };
  });

  /** Moves the keyboard to the new content, because the button that was pressed is gone. */
  async function focusOn(selector: string): Promise<void> {
    await tick();
    content?.querySelector<HTMLElement>(selector)?.focus();
  }

  function open({ accession, documents }: Filing): void {
    const [main] = documents;
    if (!main) return;
    place = { kind: "statement", accession, document: main.name, anchor: null };
    void focusOn("[data-list]");
  }

  /** Returns to the list. */
  export function close(): void {
    if (!place) return;
    const { accession } = place;
    place = undefined;
    void focusOn(`[data-filing="${accession}"]`);
  }
</script>

<div bind:this={content} tabindex="-1" class="flex grow flex-col outline-none">
  {#if isBroken}
    <Notice>
      {words.t.problems.data}
      {#snippet action()}
        <Button
          onclick={() => {
            content?.focus();
            tries += 1;
          }}
        >
          {words.t.problems.retry}
        </Button>
      {/snippet}
    </Notice>
  {:else if filings === undefined}
    <TableShape label={words.t.preparing} columns={3} />
  {:else if place && opened}
    <FilingReader
      {backend}
      {company}
      {zoom}
      {place}
      filing={opened}
      onmove={(next: Place) => (place = next)}
      onclose={close}
    />
  {:else if filings.length === 0}
    <p>{words.t.statements.none}</p>
  {:else}
    <FilingList {backend} {filings} onopen={open} />
  {/if}
</div>

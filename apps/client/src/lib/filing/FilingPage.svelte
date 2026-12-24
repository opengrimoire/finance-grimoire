<script lang="ts">
  import type { Backend, Place } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import PageFrame from "./PageFrame.svelte";

  interface Props {
    backend: Backend;
    company: string;
    place: Place;
    /** Size of a `rem` compared with the usual 16 px. */
    zoom: number;
  }

  const { backend, company, place, zoom }: Props = $props();

  /** What the frame shows. The one before stays until the address of the next one is known. */
  let shown = $state.raw<{ readonly address: string; readonly title: string }>();
  let isUnreadable = $state(false);

  $effect(() => {
    const { document } = place;
    let isCurrent = true;
    backend.pageAddress(company, place, words.language).then(
      (address) => {
        if (!isCurrent) return;
        isUnreadable = false;
        shown = { address, title: document };
      },
      (error: unknown) => {
        if (!isCurrent) return;
        isUnreadable = true;
        console.error(error);
      },
    );
    return () => {
      isCurrent = false;
    };
  });
</script>

{#if isUnreadable}
  <p role="status" class="max-w-prose">{words.t.problems.page}</p>
{:else if shown}
  <PageFrame address={shown.address} title={shown.title} {zoom} />
{/if}

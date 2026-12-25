<script lang="ts">
  import type { Backend, Place } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import PageFrame, { type Page } from "./PageFrame.svelte";

  interface Props {
    backend: Backend;
    company: string;
    place: Place;
    /** Size of a `rem` compared with the usual 16 px. */
    zoom: number;
    /** Tells whether the page does not have the place. */
    onlost?: (lost: boolean) => void;
  }

  const { backend, company, place, zoom, onlost }: Props = $props();

  /** What the frame shows. The one before stays until the address of the next one is known. */
  let shown = $state.raw<Page>();
  let isUnreadable = $state(false);

  $effect(() => {
    const { document } = place;
    let isCurrent = true;
    backend.pageAddress(company, place, words.language).then(
      ({ address, lost }) => {
        if (!isCurrent) return;
        onlost?.(lost);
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
  <PageFrame page={shown} {zoom} />
{/if}

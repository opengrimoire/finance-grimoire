<script lang="ts">
  import { onMount } from "svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    /** Address of the page. */
    page: string;
    /** The same address with the place of the number. */
    address: string;
    title: string;
    /** Size of a `rem` compared with the usual 16 px. The page has its own sizes, so all of it grows. */
    zoom: number;
    /** Fails if the page cannot be read. The frame would only be blank. */
    check: () => Promise<void>;
  }

  const { page, address, title, zoom, check }: Props = $props();

  /** Time without a change of width before the page returns to the number, in milliseconds. */
  const SETTLED = 150;

  // WebKitGTK leaves a large page blank if it moves to the number before the page was painted once. So the
  // page comes first, and the move is a second step. This also moves between numbers of a page without
  // loading it again.
  let painted = $state(false);
  let isUnreadable = $state(false);
  let frame = $state<HTMLIFrameElement>();
  /** Address that the frame shows now, or none before its first move. */
  let shown: string | undefined;

  onMount(() => {
    check().catch((error: unknown) => {
      isUnreadable = true;
      console.error(error);
    });
  });

  /** Moves the page without a new entry in the history. A new `src` would add one for each number. */
  function moveTo(place: string): void {
    shown = place;
    // The same address with a place moves to that place and does not load the page again.
    frame?.contentWindow?.location.replace(new URL(place, location.href));
  }

  $effect(() => {
    if (painted && address !== (shown ?? page)) moveTo(address);
  });

  /** Waits until the loaded page was painted. The second frame starts only after the first one is done. */
  function waitForPaint(): void {
    requestAnimationFrame(() => requestAnimationFrame(() => (painted = true)));
  }

  /**
   * Returns to the number when the frame has a new width. The lines of the page then break at other places,
   * and WebKit does not keep what was in view.
   */
  function keepPlace(element: HTMLIFrameElement): () => void {
    let width: number | undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const observer = new ResizeObserver(() => {
      const before = width;
      width = element.clientWidth;
      if (before === undefined || before === width) return;
      clearTimeout(timer);
      timer = setTimeout(() => {
        if (painted && address !== page) moveTo(address);
      }, SETTLED);
    });
    observer.observe(element);
    return () => {
      clearTimeout(timer);
      observer.disconnect();
    };
  }
</script>

{#if isUnreadable}
  <p role="status" class="max-w-prose">{words.t.problems.page}</p>
{:else}
  <div class="h-full overflow-hidden">
    <!-- The empty sandbox means that the page cannot run a script, open a window or send a form. -->
    <iframe
      bind:this={frame}
      {@attach keepPlace}
      class="origin-top-left"
      style:width="{100 / zoom}%"
      style:height="{100 / zoom}%"
      style:transform={zoom === 1 ? undefined : `scale(${String(zoom)})`}
      {title}
      src={page}
      sandbox=""
      onload={waitForPaint}
    ></iframe>
  </div>
{/if}

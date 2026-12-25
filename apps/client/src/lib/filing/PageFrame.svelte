<script lang="ts" module>
  /** A part of a page. */
  export interface Page {
    /** Address of the part. It ends with `#` and the place in it, if that is known. */
    readonly address: string;
    readonly title: string;
  }
</script>

<script lang="ts">
  import { untrack } from "svelte";

  interface Props {
    /** What to show. The same address in another object brings the page back to its place. */
    page: Page;
    /** Size of a `rem` compared with the usual 16 px. The page has its own sizes, so all of it grows. */
    zoom: number;
  }

  const { page, zoom }: Props = $props();

  /** Time without a change of width before the page returns to the number, in milliseconds. */
  const SETTLED = 150;

  /** A new `src` would add an entry to the history for each number, so the frame keeps its first one. */
  const first = untrack(() => page);
  let frame = $state<HTMLIFrameElement>();
  /** What the frame shows now. */
  let shown = first;
  /** Part that the frame has now, or none if the user went to another one with a link of the page. */
  let part: string | undefined;
  /** Whether the frame is on its way to a part that this component asked for. */
  let isArriving = true;

  /** Address of a place without the place itself. */
  function partOf(place: string): string {
    return place.split("#", 1)[0] ?? place;
  }

  /**
   * Shows another place without a new entry in the history. In the same part, the page only moves. The
   * frame keeps what it shows until another part is there.
   */
  function moveTo(next: Page): void {
    shown = next;
    isArriving = isArriving || partOf(next.address) !== part;
    frame?.contentWindow?.location.replace(new URL(next.address, location.href));
  }

  $effect(() => {
    if (page !== shown) moveTo(page);
  });

  /**
   * Repeats the move to the number after the first paint of a part. WebKitGTK sometimes leaves a page blank
   * if it opens far from its start, until the page moves again. If the page is already there, nothing changes.
   */
  function arrive(): void {
    if (!isArriving) {
      // WebKit also calls this after a move inside a part. A link to the same part only costs one more move.
      part = undefined;
      return;
    }
    isArriving = false;
    part = partOf(shown.address);
    // The second frame starts only after the first one was painted.
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        if (!isArriving && shown.address.includes("#")) moveTo(shown);
      }),
    );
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
        if (page.address.includes("#")) moveTo(page);
      }, SETTLED);
    });
    observer.observe(element);
    return () => {
      clearTimeout(timer);
      observer.disconnect();
    };
  }
</script>

<div class="h-full overflow-hidden border border-rule">
  <!-- The empty sandbox means that the page cannot run a script, open a window or send a form. -->
  <iframe
    bind:this={frame}
    {@attach keepPlace}
    class="origin-top-left"
    style:width="{100 / zoom}%"
    style:height="{100 / zoom}%"
    style:transform={zoom === 1 ? undefined : `scale(${String(zoom)})`}
    title={page.title}
    src={first.address}
    sandbox=""
    onload={arrive}
  ></iframe>
</div>

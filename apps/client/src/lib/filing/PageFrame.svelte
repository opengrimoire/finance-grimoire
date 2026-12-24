<script lang="ts">
  import { untrack } from "svelte";

  interface Props {
    /** Address of a part of a page. It ends with `#` and the place of the number, if that is known. */
    address: string;
    title: string;
    /** Size of a `rem` compared with the usual 16 px. The page has its own sizes, so all of it grows. */
    zoom: number;
  }

  const { address, title, zoom }: Props = $props();

  /** Time without a change of width before the page returns to the number, in milliseconds. */
  const SETTLED = 150;

  /** A new `src` would add an entry to the history for each number, so the frame keeps its first one. */
  const first = untrack(() => address);
  let frame = $state<HTMLIFrameElement>();
  /** Address that the frame shows now. */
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
  function moveTo(place: string): void {
    shown = place;
    isArriving = isArriving || partOf(place) !== part;
    frame?.contentWindow?.location.replace(new URL(place, location.href));
  }

  $effect(() => {
    if (address !== shown) moveTo(address);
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
    part = partOf(shown);
    // The second frame starts only after the first one was painted.
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        if (!isArriving && shown.includes("#")) moveTo(shown);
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
        if (address.includes("#")) moveTo(address);
      }, SETTLED);
    });
    observer.observe(element);
    return () => {
      clearTimeout(timer);
      observer.disconnect();
    };
  }
</script>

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
    src={first}
    sandbox=""
    onload={arrive}
  ></iframe>
</div>

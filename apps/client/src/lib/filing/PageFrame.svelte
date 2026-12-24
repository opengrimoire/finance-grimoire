<script lang="ts">
  interface Props {
    /** Address of the page. */
    page: string;
    /** The same address with the place of the number. */
    address: string;
    title: string;
  }

  const { page, address, title }: Props = $props();

  /** Time without a change of width before the page returns to the number, in milliseconds. */
  const SETTLED = 150;

  // WebKitGTK leaves a large page blank if it moves to the number before the page was painted once. So the
  // page comes first, and the move is a second step. This also moves between numbers of a page without
  // loading it again.
  let painted = $state(false);

  /** Waits until the loaded page was painted. The second frame starts only after the first one is done. */
  function waitForPaint(): void {
    requestAnimationFrame(() => requestAnimationFrame(() => (painted = true)));
  }

  /**
   * Returns to the number when the frame has a new width. The lines of the page then break at other places,
   * and WebKit does not keep what was in view.
   */
  function keepPlace(frame: HTMLIFrameElement): () => void {
    let width: number | undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const observer = new ResizeObserver(() => {
      const before = width;
      width = frame.clientWidth;
      if (before === undefined || before === width) return;
      clearTimeout(timer);
      timer = setTimeout(() => {
        // The same address with a place moves to that place and does not load the page again.
        if (painted && address !== page) frame.src = address;
      }, SETTLED);
    });
    observer.observe(frame);
    return () => {
      clearTimeout(timer);
      observer.disconnect();
    };
  }
</script>

<!-- The empty sandbox means that the page cannot run a script, open a window or send a form. -->
<iframe
  {@attach keepPlace}
  class="h-full w-full"
  {title}
  src={painted ? address : page}
  sandbox=""
  onload={waitForPaint}
></iframe>

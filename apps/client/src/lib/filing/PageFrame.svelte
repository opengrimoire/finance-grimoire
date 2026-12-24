<script lang="ts">
  interface Props {
    /** Address of the page. */
    page: string;
    /** The same address with the place of the number. */
    address: string;
    title: string;
  }

  const { page, address, title }: Props = $props();

  // WebKitGTK leaves a large page blank if it moves to the number before the page was painted once. So the
  // page comes first, and the move is a second step. This also moves between numbers of a page without
  // loading it again.
  let painted = $state(false);

  /** Waits until the loaded page was painted. The second frame starts only after the first one is done. */
  function waitForPaint(): void {
    requestAnimationFrame(() => requestAnimationFrame(() => (painted = true)));
  }
</script>

<!-- The empty sandbox means that the page cannot run a script, open a window or send a form. -->
<iframe class="h-full w-full" {title} src={painted ? address : page} sandbox="" onload={waitForPaint}
></iframe>

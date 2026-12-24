<script lang="ts">
  interface Props {
    /** Address of the page. It ends with `#` and the place of the number, if that is known. */
    address: string;
    title: string;
  }

  const { address, title }: Props = $props();

  const page = $derived(address.split("#", 1)[0] ?? address);
  let painted = $state<string>();
  // WebKitGTK leaves a large page blank if it moves to the number before the page was painted once. So the
  // page comes first, and the move is a second step. This also moves between numbers of a page without
  // loading it again.
  const target = $derived(painted === page ? address : page);

  /** Waits until the loaded page was painted. The second frame starts only after the first one is done. */
  function waitForPaint(): void {
    const loaded = page;
    requestAnimationFrame(() => requestAnimationFrame(() => (painted = loaded)));
  }
</script>

<!-- The empty sandbox means that the page cannot run a script, open a window or send a form. -->
<iframe class="h-full w-full" {title} src={target} sandbox="" onload={waitForPaint}></iframe>

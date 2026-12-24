<script lang="ts">
  import PageFrame from "./PageFrame.svelte";

  interface Props {
    /** Address of the page. It ends with `#` and the place of the number, if that is known. */
    address: string;
    title: string;
    /** Size of a `rem` compared with the usual 16 px. */
    zoom: number;
    /** Fails if the page cannot be read. */
    check: () => Promise<void>;
  }

  const { address, title, zoom, check }: Props = $props();

  const page = $derived(address.split("#", 1)[0] ?? address);
</script>

<!-- Each page gets a new frame, because what is known about the paint of one page is not true for another. -->
{#key page}
  <PageFrame {page} {address} {title} {zoom} {check} />
{/key}

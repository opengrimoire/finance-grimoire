<script lang="ts">
  import type { Backend } from "$lib/backend";
  import Link from "$lib/parts/Link.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    backend: Backend;
    /** Address of a document at the regulator. The core refuses every other host. */
    address: string;
    /** What a screen reader says, when the words of the link are the same in many places. */
    label?: string | undefined;
  }

  const { backend, address, label }: Props = $props();

  /** The address that did not open. The message goes away with the next address. */
  let failed = $state<string>();

  async function open(wanted: string): Promise<void> {
    failed = undefined;
    try {
      await backend.openAddress(wanted);
    } catch (error) {
      failed = wanted;
      console.error(error);
    }
  }
</script>

<Link href={address} {label} onopen={(wanted: string) => void open(wanted)}>
  {words.t.source.open}
</Link>
{#if failed === address}<span role="status">{words.t.problems.address}</span>{/if}

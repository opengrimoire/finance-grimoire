<script lang="ts">
  import type { About } from "$lib/backend";
  import Button from "$lib/parts/Button.svelte";
  import { words } from "$lib/texts/index.svelte";
  import LicenseList from "./LicenseList.svelte";

  interface Props {
    /** Nothing until the core answers. */
    about: About | undefined;
  }

  const { about }: Props = $props();

  let areLicensesOpen = $state(false);

  const t = $derived(words.t.settings);
</script>

<div class="space-y-3">
  <p>{t.version(about?.version ?? "")}</p>
  <p>{t.advice}</p>
  <p>{t.credit}</p>
  <p>{t.license}</p>
  <Button onclick={() => (areLicensesOpen = true)}>{t.licenses}</Button>
</div>

{#if areLicensesOpen}
  <LicenseList onclose={() => (areLicensesOpen = false)} />
{/if}

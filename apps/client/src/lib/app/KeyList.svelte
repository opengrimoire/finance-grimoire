<script lang="ts">
  import Button from "$lib/parts/Button.svelte";
  import Dialog from "$lib/parts/Dialog.svelte";
  import KeyHint from "$lib/parts/KeyHint.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    onclose: () => void;
  }

  const { onclose }: Props = $props();

  const t = $derived(words.t.keys);
  /** Only the keys that work now. A new one comes with its feature. */
  const keys = $derived([
    { action: t.search, keys: ["/"] },
    { action: t.move, keys: [t.names.arrows] },
    { action: t.check, keys: [t.names.enter] },
    { action: t.pick, keys: [t.names.space] },
    { action: t.choose, keys: [t.names.shift, t.names.arrows] },
    { action: t.copy, keys: [t.names.control, "C"] },
    { action: t.escape, keys: [t.names.escape] },
    { action: t.tabs, keys: [t.names.control, t.names.oneToFive] },
    { action: t.export, keys: [t.names.control, "E"] },
    { action: t.back, keys: [t.names.alt, t.names.left] },
    { action: t.list, keys: ["?"] },
  ]);
</script>

<Dialog title={t.title} {onclose}>
  <dl class="grid grid-cols-[1fr_auto] gap-x-8 gap-y-2">
    {#each keys as { action, keys: names } (action)}
      <dt>{action}</dt>
      <dd><KeyHint keys={names} /></dd>
    {/each}
  </dl>
  {#snippet actions()}
    <Button onclick={onclose}>{t.close}</Button>
  {/snippet}
</Dialog>

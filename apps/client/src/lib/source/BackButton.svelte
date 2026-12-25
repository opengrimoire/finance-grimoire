<script lang="ts">
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import IconButton from "$lib/parts/IconButton.svelte";
  import { words } from "$lib/texts/index.svelte";
  import type { SourcePanel } from "./panel.svelte";

  interface Props {
    panel: SourcePanel;
  }

  const { panel }: Props = $props();
</script>

<!-- The table is behind the panel, so the focus moves here. -->
<IconButton
  label={words.t.source.back}
  icon={ArrowLeft}
  {@attach (button: HTMLButtonElement) => {
    button.focus();
  }}
  onclick={() => {
    panel.close();
  }}
/>

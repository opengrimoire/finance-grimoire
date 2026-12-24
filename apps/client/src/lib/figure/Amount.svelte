<script lang="ts">
  import type { Showable } from "$lib/backend";
  import type { Style } from "$lib/format/format";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    /** A number always comes with its source, the way to it, or the reason why it is missing, so a bare number cannot be shown. */
    figure: Showable;
    style: Style;
  }

  const { figure, style }: Props = $props();
</script>

{#if "value" in figure}
  {words.format.figure(figure, style)}
{:else}
  <span class="text-text-3">
    <span aria-hidden="true">{words.format.figure(figure, style)}</span>
    <span class="sr-only">{words.t.spokenStates[figure.state]}</span>
  </span>
{/if}

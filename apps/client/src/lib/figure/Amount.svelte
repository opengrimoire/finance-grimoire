<script lang="ts">
  import { causeOf, type Showable } from "$lib/backend";
  import type { Style } from "$lib/format/format";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    /** A number always comes with its source, the way to it, or the reason why it is missing, so a bare number cannot be shown. */
    figure: Showable;
    style: Style;
    /** The number stands on the color of a marker, where a muted text is hard to read. */
    marked?: boolean;
  }

  const { figure, style, marked = false }: Props = $props();

  /** Filings give this number with other values too. */
  const hasVersions = $derived(
    "restated" in figure ? figure.restated : "versions" in figure && figure.versions.length > 0,
  );
</script>

{#if "value" in figure}
  {#if hasVersions}
    <!-- The dot stands beside the number, so the digits of a column stay aligned. -->
    <span class="relative">
      {words.format.figure(figure, style)}<span
        aria-hidden="true"
        class="absolute top-0.5 left-full ml-0.5 size-1 rounded-full bg-text-2"
      ></span>
    </span><span class="sr-only">, {words.t.otherVersions}</span>
  {:else}
    {words.format.figure(figure, style)}
  {/if}
{:else}
  <span class={marked ? undefined : "text-text-3"}>
    <span aria-hidden="true">{words.format.figure(figure, style)}</span>
    <span class="sr-only">{words.t.spokenStates[causeOf(figure).state]}</span>
  </span>
{/if}

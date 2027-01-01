<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";
  import type { Showable } from "$lib/backend";
  import type { Style } from "$lib/format/format";
  import Amount from "./Amount.svelte";

  interface Props extends Omit<HTMLButtonAttributes, "type" | "class" | "style" | "onclick"> {
    /** What the number is, for a screen reader. */
    label: string;
    figure: Showable;
    style: Style;
    /** It is the number that is being checked. */
    marked: boolean;
    /** Code of the currency, when the numbers beside this one have other currencies. */
    currency?: string | undefined;
    oncheck: (button: HTMLButtonElement) => void;
  }

  const { label, figure, style, marked, currency, oncheck, ...rest }: Props = $props();
</script>

<!-- A number outside a table of numbers. It looks and works like the ones inside. -->
<button
  {...rest}
  type="button"
  aria-current={marked ? "true" : undefined}
  class={[
    "relative min-h-row px-2 text-right whitespace-nowrap tabular-nums -outline-offset-2 select-text",
    marked
      ? "bg-marker shadow-[inset_0_-2px_0_var(--color-rule-strong)]"
      : "decoration-1 underline-offset-3 hover:bg-hover hover:underline",
  ]}
  onclick={(event) => {
    oncheck(event.currentTarget);
  }}
>
  <span class="sr-only">{label}</span>
  <Amount {figure} {style} {marked} />
  {#if currency !== undefined}
    <span class={["ml-1 text-note", !marked && "text-text-2"]}>{currency}</span>
  {/if}
</button>

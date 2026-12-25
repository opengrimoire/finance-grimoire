<script lang="ts">
  import Button from "$lib/parts/Button.svelte";
  import Menu from "$lib/parts/Menu.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import { words } from "$lib/texts/index.svelte";
  import type { Snippet } from "svelte";
  import type { Exporter, Offer } from "./exporter.svelte";

  interface Props {
    exporter: Exporter;
    /** Files that the page always offers, after the ones of its open part. */
    always?: readonly Offer[];
    /** The name of the page. */
    children: Snippet;
  }

  const { exporter, always = [], children }: Props = $props();

  let menu = $state<ReturnType<typeof Menu>>();

  const t = $derived(words.t.export);
  const offers = $derived([...exporter.offers, ...always]);
  const problem = $derived.by(() => {
    if (exporter.problem === undefined) return undefined;
    return exporter.problem === "unreadable" ? words.t.problems.data : t.problems[exporter.problem];
  });

  /** Opens the list of files, for its key. */
  export function open(): void {
    menu?.show();
  }
</script>

<div class="@container">
  <header class="grid grid-cols-[1fr_auto] items-start gap-x-6 gap-y-2 @3xl:grid-cols-[1fr_auto_auto]">
    <div>{@render children()}</div>
    <!-- On a narrow page the message has its own line, so the button stays where it was. -->
    <div class="order-last col-span-2 @3xl:order-none @3xl:col-span-1">
      <!-- It is always here, because a screen reader ignores an area that appears together with its text. -->
      <div role="status" class="flex flex-wrap items-center gap-x-3 gap-y-1">
        {#if exporter.saved !== undefined}
          <p class="wrap-anywhere">{t.saved(exporter.saved)}</p>
          <Button kind="quiet" onclick={() => void exporter.openFolder()}>{t.folder}</Button>
        {/if}
      </div>
      {#if problem !== undefined}<Notice>{problem}</Notice>{/if}
    </div>
    <Menu
      bind:this={menu}
      label={t.label}
      disabled={offers.length === 0}
      pending={exporter.isPending}
      items={offers.map((offer) => ({ label: offer.label, onselect: () => void exporter.run(offer) }))}
    />
  </header>
</div>

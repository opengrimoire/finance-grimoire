<script lang="ts">
  import { tooltip } from "$lib/parts/tooltip";
  import { words } from "$lib/texts/index.svelte";
  import type { View } from "./route.svelte";

  interface Props {
    view: View;
    onopen: (view: View) => void;
  }

  const { view, onopen }: Props = $props();

  /** Areas that do not exist yet. Each one keeps its place. */
  const PLANNED = ["portfolios", "market", "projects", "economy", "retirement", "chat", "plugins"] as const;

  const t = $derived(words.t.areas);
  const isCompany = $derived(view.area === "companies" || view.area === "company");
</script>

{#snippet entry(label: string, current: boolean, to: View)}
  <button
    type="button"
    aria-current={current ? "page" : undefined}
    class={[
      "relative h-control w-full rounded-control px-3 text-left -outline-offset-2 hover:bg-frame-hover",
      current &&
        "font-semibold before:absolute before:inset-y-2 before:left-0 before:w-0.5 before:rounded-full before:bg-accent",
    ]}
    onclick={() => {
      onopen(to);
    }}
  >
    {label}
  </button>
{/snippet}

{#snippet planned(label: string)}
  <button
    {@attach tooltip(t.inProgress, "right")}
    type="button"
    aria-disabled="true"
    class="h-row w-full cursor-default rounded-control px-3 text-left text-text-3 -outline-offset-2"
  >
    {label}
  </button>
{/snippet}

<nav aria-label={t.label} class="flex min-h-full flex-col px-1.5 py-1">
  {@render entry(t.companies, isCompany, { area: "companies" })}
  {@render entry(t.compare, view.area === "compare", { area: "compare" })}
  <h2 id="planned" class="mt-6 px-3 pb-1 text-note text-text-2">{t.planned}</h2>
  <ul aria-labelledby="planned">
    {#each PLANNED as area (area)}
      <li>{@render planned(t[area])}</li>
    {/each}
  </ul>
  <div class="mt-auto pt-6">
    {@render entry(t.settings, view.area === "settings", { area: "settings" })}
  </div>
</nav>

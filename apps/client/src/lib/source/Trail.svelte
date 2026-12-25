<script lang="ts">
  import type { Figure, Period, Quarter } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import { labelOf, whenOf } from "./sentence";
  import type { Step } from "./panel.svelte";

  interface Props {
    /** Label and period of the number in the table. */
    label: string;
    period: Period | Quarter;
    path: readonly Step[];
    /** Goes back until this many steps are left. */
    onback: (left: number) => void;
  }

  const { label, period, path, onback }: Props = $props();

  /** The numbers above the one that the panel shows. */
  const above = $derived.by(() => {
    const names = [label];
    const crumbs = [label];
    const figures: Figure[] = path.slice(0, -1).map(({ figure }) => figure);
    let before = period;
    for (const figure of figures) {
      const name = labelOf(figure, names.at(-1) ?? label, words);
      // The parts of a sum over time have the same name, so their period says more.
      crumbs.push(
        name === names.at(-1) && whenOf(figure) !== before ? words.format.period(whenOf(figure)) : name,
      );
      names.push(name);
      before = whenOf(figure);
    }
    return crumbs;
  });
</script>

<nav aria-label={words.t.source.trail}>
  <ol class="flex flex-wrap items-baseline text-note text-text-2">
    {#each above as crumb, left (left)}
      <li>
        <button
          type="button"
          data-crumb={left}
          class="rounded-control text-left text-accent underline decoration-1 underline-offset-2 hover:decoration-2"
          onclick={() => {
            onback(left);
          }}
        >
          {crumb}
        </button>
        <span aria-hidden="true" class="mx-1.5">/</span>
      </li>
    {/each}
  </ol>
</nav>

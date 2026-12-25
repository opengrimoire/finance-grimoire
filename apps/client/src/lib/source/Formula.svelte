<script lang="ts">
  import type { Figure, FormulaName } from "$lib/backend";
  import Amount from "$lib/figure/Amount.svelte";
  import CheckButton from "$lib/figure/CheckButton.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { isSamePeriod, labelOf, type WithFormula } from "./sentence";

  interface Props {
    figure: WithFormula;
    label: string;
    /** Shows where an input comes from. `from` names the button. Without it, the numbers are only text. */
    onenter?: (figure: Figure, from: string) => void;
  }

  const { figure, label, onenter }: Props = $props();

  type Sign = keyof typeof words.t.source.signs;
  const SIGNS: Readonly<Record<FormulaName, Sign>> = {
    difference: "\u2212",
    sum: "+",
    product: "\u00d7",
    quotient: "\u00f7",
    change: "\u00f7",
    average: "+",
  };

  const t = $derived(words.t.source);
  const sign = $derived(SIGNS[figure.formula]);
</script>

{#snippet signed(mark: Sign)}
  <span aria-hidden="true" class="w-4 text-center text-text-2">{mark}</span>
  <span class="sr-only">{t.signs[mark]}</span>
{/snippet}

<!-- Written like an addition on paper: one number below the other, and the result below the line. -->
<ol aria-label={t.formula} class="tabular-nums">
  {#each figure.inputs as input, index (index)}
    {const name = $derived(labelOf(input, label, words))}
    {const from = $derived(`input-${String(index)}`)}
    <li class="flex min-h-row items-baseline-last gap-2">
      {#if index > 0}{@render signed(sign)}{:else}<span class="w-4"></span>{/if}
      <!-- A number that has no room beside its name goes below it. -->
      <div class="flex min-w-0 flex-1 flex-wrap items-baseline-last justify-end gap-x-2">
        <span class="flex-1 py-1">
          {name}
          {#if !isSamePeriod(input.period, figure.period)}
            <span class="block text-note text-text-2">{words.format.period(input.period)}</span>
          {/if}
        </span>
        {#if onenter}
          <CheckButton
            label={name}
            figure={input}
            style={words.format.exactStyle(input)}
            marked={false}
            data-step={from}
            oncheck={() => {
              onenter(input, from);
            }}
          />
        {:else}
          <span class="px-2 whitespace-nowrap">
            <Amount figure={input} style={words.format.exactStyle(input)} />
          </span>
        {/if}
      </div>
    </li>
  {/each}
  {#if figure.formula === "change"}
    <li class="flex min-h-row items-center gap-2">
      {@render signed("\u2212")}
      <span class="flex-1 px-2 text-right">1</span>
    </li>
  {:else if "unit" in figure && figure.unit === "index"}
    <!-- The first period counts as 100. -->
    <li class="flex min-h-row items-center gap-2">
      {@render signed("\u00d7")}
      <span class="flex-1 px-2 text-right">100</span>
    </li>
  {:else if figure.formula === "average"}
    <!-- The rule shows that the sum comes first. -->
    <li class="flex min-h-row items-center gap-2 border-t border-rule">
      {@render signed("\u00f7")}
      <span class="flex-1 px-2 text-right">{figure.inputs.length}</span>
    </li>
  {/if}
  <li class="flex min-h-row items-center gap-2 border-t border-rule-strong font-semibold">
    {@render signed("=")}
    <span class="flex-1 px-2 text-right">
      <Amount {figure} style={words.format.exactStyle(figure)} />
    </span>
  </li>
</ol>

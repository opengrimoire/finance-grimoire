<script lang="ts">
  import type { Figure, Forecast, Parameters } from "$lib/backend";
  import CheckButton from "$lib/figure/CheckButton.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    figure: Forecast;
    /** Shows where a number comes from. `from` names the button. */
    onenter: (figure: Figure, from: string) => void;
  }

  const { figure, onenter }: Props = $props();

  /** Decimals of a weight, which is between 0 and 1. */
  const WEIGHT_DECIMALS = 2;

  const t = $derived(words.t.forecast);
  /** The newest quarter is first. Each one keeps its place in the data as its name. */
  const inputs = $derived(figure.inputs.map((input, index) => ({ input, index })).reverse());
  const range = $derived.by(() => {
    if (figure.range === null) return t.noRangeOf(figure.errors);
    const [low, high] = [figure.range.low, figure.range.high].map((value) =>
      words.format.amount(value, figure.unit, { scale: 0 }),
    );
    return t.rangeOf(low ?? "", high ?? "", figure.errors);
  });

  function write([name, value]: Parameters[number]): string {
    if (name === "change") return words.format.amount(value, "percent", { scale: 0 });
    if (name === "slope") return words.format.amount(value, figure.unit, { scale: 0 });
    return words.format.number(value, WEIGHT_DECIMALS);
  }
</script>

<div class="space-y-3">
  <div class="max-w-prose space-y-1">
    <p><span class="font-semibold">{t.names[figure.method]}.</span> {t.how[figure.method]}</p>
    <p>{t.known(words.format.date(figure.day))}</p>
    <p class="tabular-nums">{range}</p>
  </div>
  {#if figure.parameters.length > 0}
    <section aria-labelledby="parameters">
      <h3 id="parameters" class="text-note text-text-2">{t.found}</h3>
      <dl class="tabular-nums">
        {#each figure.parameters as parameter (parameter[0])}
          <div class="flex min-h-row items-center justify-between gap-4">
            <dt>{t.parameters[parameter[0]]}</dt>
            <dd class="px-2">{write(parameter)}</dd>
          </div>
        {/each}
      </dl>
    </section>
  {/if}
  <section aria-labelledby="used">
    <h3 id="used" class="text-note text-text-2">{t.used}</h3>
    <ul class="tabular-nums">
      {#each inputs as { input, index } (index)}
        {const period = $derived(words.format.period(input.period))}
        {const from = $derived(`input-${String(index)}`)}
        <li class="flex min-h-row items-center justify-between gap-4">
          <span aria-hidden="true">{period}</span>
          <CheckButton
            label={period}
            figure={input}
            style={words.format.exactStyle(input)}
            marked={false}
            data-step={from}
            oncheck={() => {
              onenter(input, from);
            }}
          />
        </li>
      {/each}
    </ul>
  </section>
</div>

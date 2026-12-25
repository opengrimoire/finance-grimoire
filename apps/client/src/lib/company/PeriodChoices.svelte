<script lang="ts">
  import { PERIODS, type PeriodsName } from "$lib/backend";
  import Select from "$lib/parts/Select.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { type Choices, LENGTHS } from "./choices.svelte";

  interface Props {
    choices: Pick<Choices, "periods" | "length">;
    /** The kinds of periods that the table has. */
    options?: readonly [PeriodsName, ...PeriodsName[]];
    /** Changes what the table shows. */
    change: (choose: () => void) => void;
  }

  const { choices, options = PERIODS, change }: Props = $props();

  const t = $derived(words.t.company);
  /** Another table can have a kind of periods that this one does not have. Its closest one is the first. */
  const chosen = $derived(options.find((value) => value === choices.periods) ?? options[0]);
</script>

<Select
  label={t.periodsLabel}
  labelHidden
  options={options.map((value) => ({ value, label: t.periods[value] }))}
  value={chosen}
  onselect={(value) => {
    change(() => (choices.periods = value));
  }}
/>
<Select
  label={t.lengthLabel}
  labelHidden
  options={LENGTHS.map((value) => ({ value, label: value === "all" ? t.allYears : t.years(value) }))}
  value={choices.length}
  onselect={(value) => {
    change(() => (choices.length = value));
  }}
/>

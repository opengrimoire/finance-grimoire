<script lang="ts">
  import { tick } from "svelte";
  import { type Backend, CoreError, type Figure, type Worth } from "$lib/backend";
  import CheckButton from "$lib/figure/CheckButton.svelte";
  import type { Exporter } from "$lib/export/exporter.svelte";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import Select from "$lib/parts/Select.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import TextField from "$lib/parts/TextField.svelte";
  import type { SourcePanel } from "$lib/source/panel.svelte";
  import { measureLabel, periodsOf } from "$lib/statements/standard";
  import { words } from "$lib/texts/index.svelte";
  import type { Choices } from "./choices.svelte";
  import { Latest } from "./latest.svelte";
  import ChartSwitch from "./ChartSwitch.svelte";
  import PeriodChoices from "./PeriodChoices.svelte";
  import { dayOf, daysToType, readPrice } from "./price";
  import StandardTable from "./StandardTable.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    choices: Choices;
    exporter: Exporter;
    company: string;
    /** The version of the data of the company. Another one needs new answers. */
    revision: string;
  }

  const { backend, panel, choices, exporter, company, revision }: Props = $props();

  /** Name of the line of prices for the source panel. */
  const TABLE = "worth";
  /** The market value is in millions, as the statements of large companies. */
  const SCALE = 6;
  /** Most days in the list. An older price has little to do with the newest reports. */
  const MOST_DAYS = 60;

  let content = $state<HTMLElement>();
  let table = $state<HTMLElement>();
  /** The core stores or removes a price. */
  let isSaving = $state(false);
  /** Why the last change did not work. */
  let problem = $state<string>();
  /** The user left the company, so a late answer changes nothing. */
  let isGone = false;
  /** The user tried to use the texts as they are, so the wrong ones say it. */
  let isChecked = $state(false);

  const t = $derived(words.t.valuation);
  const latest = new Latest(
    () => ({ company, revision }),
    (asked) => backend.worth(asked.company),
    () => {
      panel.renew(TABLE);
    },
  );
  const answer = $derived(latest.answer);
  const typedDay = $derived(answer?.prices.find(isTyped)?.period.end);
  const days = $derived(answer ? daysToType(answer.sec_day, dayOf(new Date()), MOST_DAYS) : []);
  /** What the user chose and typed since the last change. New data of the company does not touch it. */
  let chosenDay = $state<string>();
  let drafts = $state.raw<Readonly<Record<string, string>>>({});
  const typedInList = $derived(days.find((one) => one === typedDay));
  /** The day of the form. It starts at the typed price, or at the last day. */
  const day = $derived(days.find((one) => one === chosenDay) ?? typedInList ?? days[0]);
  /** What the fields have, by symbol. A price of a day that the list does not have is not for another day. */
  const texts = $derived<Readonly<Record<string, string>>>({
    ...Object.fromEntries(
      (typedInList === undefined ? [] : (answer?.prices ?? [])).flatMap((price) =>
        price.state === "price" ? [[price.ticker, price.value]] : [],
      ),
    ),
    ...drafts,
  });

  $effect(() => () => {
    isGone = true;
  });

  function isTyped(figure: Figure): boolean {
    return figure.state === "price" && figure.origin.name === "typed";
  }

  /** Says under a price what it is. A price that funds reported is not a closing price. */
  function kindOf(figure: Figure): string {
    const day = words.format.date(figure.period.end);
    if (isTyped(figure)) return t.typed(day);
    return figure.state === "price" && figure.origin.name === "funds" ? t.funds(day) : t.closing(day);
  }

  function check(row: string, label: string, figure: Figure, button: HTMLElement): void {
    panel.toggle({
      company,
      table: TABLE,
      cell: { row, column: TABLE },
      label,
      period: figure.period,
      shown: figure,
      figure,
      focus: () => {
        // A new price replaces the number.
        (button.isConnected ? button : content)?.focus({ preventScroll: true });
      },
    });
  }

  /** The unit comes after a number, and not alone above a table. */
  const inSentence = (unit: string): string => unit.charAt(0).toLowerCase() + unit.slice(1);

  const isMarked = (row: string): boolean => panel.cellIn(TABLE)?.row === row;

  /** Changes the typed price and shows what the core answers, or what to say about an error. */
  async function save(
    change: () => Promise<Worth>,
    sayProblem: (error: unknown) => string,
  ): Promise<boolean> {
    if (isSaving) return false;
    isSaving = true;
    problem = undefined;
    try {
      const next = await change();
      if (isGone) return false;
      panel.renew(TABLE);
      latest.answer = next;
      chosenDay = undefined;
      drafts = {};
      isChecked = false;
      return true;
    } catch (error) {
      console.error(error);
      problem = sayProblem(error);
      return false;
    } finally {
      isSaving = false;
    }
  }

  async function use(tickers: readonly string[]): Promise<void> {
    const values: Record<string, string> = {};
    for (const ticker of tickers) {
      const value = readPrice(texts[ticker] ?? "");
      if (value !== undefined) values[ticker] = value;
    }
    isChecked = true;
    if (day === undefined) return;
    if (Object.keys(values).length < tickers.length) {
      await tick();
      content?.querySelector<HTMLElement>("[aria-invalid=true]")?.focus();
      return;
    }
    const chosen = day;
    await save(
      () => backend.typePrices(company, chosen, values),
      (error) => (error instanceof CoreError && error.kind === "wrong_price" ? t.refused : t.notStored),
    );
  }

  async function remove(): Promise<void> {
    const isRemoved = await save(
      () => backend.removeTypedPrices(company),
      () => t.notRemoved,
    );
    if (!isRemoved) return;
    // The button is gone.
    await tick();
    content?.focus({ preventScroll: true });
  }
</script>

{#snippet amount(row: string, label: string, figure: Figure, scale: number, unit: string)}
  <div class="flex items-baseline gap-1">
    <span aria-hidden="true" class="text-text-2">{label}</span>
    <CheckButton
      {label}
      {figure}
      style={{ scale }}
      marked={isMarked(row)}
      oncheck={(button: HTMLButtonElement) => {
        check(row, label, figure, button);
      }}
    />
    <span class="text-note text-text-2">{unit}</span>
  </div>
{/snippet}

<div bind:this={content} tabindex="-1" class="flex grow flex-col gap-4 outline-none">
  {#if latest.isBroken}
    <Notice>
      {words.t.problems.data}
      {#snippet action()}
        <Button
          onclick={() => {
            content?.focus();
            latest.retry();
          }}
        >
          {words.t.problems.retry}
        </Button>
      {/snippet}
    </Notice>
  {:else if !answer}
    <TableShape label={words.t.preparing} />
  {:else}
    {const first = $derived(answer.prices[0])}
    <div>
      {#if first}
        <div class="flex flex-wrap items-baseline gap-x-6">
          {#each answer.prices as price (price.state === "price" ? price.ticker : "")}
            {#if price.state === "price"}
              {@render amount(
                price.ticker,
                words.t.source.priceOf(price.ticker),
                price,
                0,
                words.format.unit(price.unit),
              )}
            {/if}
          {/each}
          {#if answer.value}
            {@render amount(
              "market_value",
              measureLabel("market_value", words.t),
              answer.value,
              SCALE,
              inSentence(words.format.tableUnit([answer.value], SCALE)),
            )}
          {/if}
        </div>
        <div class="flex min-h-control flex-wrap items-center gap-x-2">
          <p class="text-note text-text-2">
            {kindOf(first)}
          </p>
          {#if typedDay !== undefined}
            <Button kind="quiet" pending={isSaving} onclick={() => void remove()}>{t.remove}</Button>
          {/if}
        </div>
      {:else}
        <p>{t.none}</p>
      {/if}
    </div>
    {#if problem !== undefined}
      <Notice>{problem}</Notice>
    {/if}
    {#if day !== undefined && answer.tickers.length > 0}
      <div role="group" aria-label={t.another} class="flex flex-wrap items-start gap-x-3 gap-y-2">
        <Select
          label={t.day}
          options={days.map((value) => ({ value, label: words.format.date(value) }))}
          value={day}
          onselect={(value) => (chosenDay = value)}
        />
        {#each answer.tickers as ticker, position (ticker)}
          {const text = $derived(texts[ticker] ?? "")}
          {const inUnit = $derived(answer.shares_per_unit[position] ?? 1)}
          <!-- The button stays beside the last field, below the line of the labels. -->
          <div class="flex gap-x-3">
            <div class="w-48">
              <TextField
                label={answer.sec_day === null ? words.t.source.priceOf(ticker) : t.newer(ticker)}
                bind:value={() => text, (value) => (drafts = { ...drafts, [ticker]: value })}
                unit={answer.currency}
                note={inUnit > 1 ? t.unitOf(inUnit) : undefined}
                inputmode="decimal"
                error={isChecked && readPrice(text) === undefined ? t.wrong : undefined}
                onkeydown={(event) => {
                  if (event.key === "Enter" && !event.isComposing) void use(answer.tickers);
                }}
              />
            </div>
            {#if position === answer.tickers.length - 1}
              <div class="mt-[calc(1lh+var(--spacing))]">
                <Button pending={isSaving} onclick={() => void use(answer.tickers)}>{t.use}</Button>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
    <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
      <PeriodChoices
        {choices}
        options={periodsOf("valuation")}
        change={(choose: () => void) => {
          panel.clear();
          choose();
        }}
      />
      <ChartSwitch />
    </div>
    <div bind:this={table} tabindex="-1" class="flex grow flex-col outline-none">
      <StandardTable
        {backend}
        {panel}
        {choices}
        {exporter}
        {company}
        {revision}
        worth={answer}
        name="valuation"
        periods={choices.periods === "years" ? "years" : "quarters"}
        onretry={() => table?.focus()}
      />
    </div>
  {/if}
</div>

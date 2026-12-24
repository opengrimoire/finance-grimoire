<script lang="ts">
  import { tick } from "svelte";
  import X from "@lucide/svelte/icons/x";
  import { preferences, USUAL_PANEL_SHARE } from "$lib/app/preferences.svelte";
  import type { Backend, Figure } from "$lib/backend";
  import FilingPage from "$lib/filing/FilingPage.svelte";
  import Button from "$lib/parts/Button.svelte";
  import IconButton from "$lib/parts/IconButton.svelte";
  import { openLayer } from "$lib/parts/layers";
  import Link from "$lib/parts/Link.svelte";
  import { widen } from "$lib/parts/motion";
  import Notice from "$lib/parts/Notice.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { originalAddress } from "./address";
  import About from "./About.svelte";
  import BackButton from "./BackButton.svelte";
  import Formula from "./Formula.svelte";
  import { labelOf, sentenceOf, writtenAs } from "./sentence";
  import Trail from "./Trail.svelte";
  import type { Checked, SourcePanel } from "./panel.svelte";

  interface Props {
    backend: Backend;
    panel: SourcePanel;
    checked: Checked;
    /** Width that the page and the panel have together, in pixels. */
    space: number;
    /** Size of a `rem` compared with the usual 16 px. */
    zoom: number;
    /** There is no room beside the page, so the panel covers it. */
    covers: boolean;
    /** The way back is in the bar above the panel. */
    hasBar: boolean;
  }

  const { backend, panel, checked, space, zoom, covers, hasBar }: Props = $props();

  /** Smallest widths of the panel and of the page beside it, in pixels. */
  const LEAST = { panel: 380, page: 360 };
  /** Part of the width that one key press adds or removes, in percent. */
  const STEP = 2;

  /** Part of the width while the user moves the edge. */
  let dragged = $state<number>();
  /** The pointer moved the edge. A press alone changes nothing. */
  let hasMoved = false;

  const least = $derived((LEAST.panel * zoom * 100) / space);
  const most = $derived(Math.max(least, 100 - (LEAST.page * zoom * 100) / space));
  const limit = (share: number): number => Math.min(most, Math.max(least, share));
  const share = $derived(limit(dragged ?? preferences.panelShare));
  const width = $derived(covers ? space : Math.round((share * space) / 100));

  const t = $derived(words.t.source);
  const figure = $derived(panel.current);
  /** Name of the number: in the table for the first one, and then of each step. */
  const label = $derived(
    panel.path.reduce((result, step) => labelOf(step.figure, result, words), checked.label),
  );
  /** Words of the company, when the table has other ones. */
  const own = $derived(
    figure?.state === "reported" && figure.source.label !== label ? figure.source.label : null,
  );
  const shown = $derived(panel.path.at(-1)?.figure ?? checked.shown);
  const written = $derived(figure?.state === "reported" ? writtenAs(figure, words) : undefined);
  const source = $derived(figure?.state === "reported" ? figure.source : undefined);
  const place = $derived(panel.place);
  /** Address of the document at the regulator. */
  const original = $derived.by(() => {
    if (figure?.state === "given") return figure.address;
    return source && originalAddress(source, source.place);
  });
  const hasMore = $derived(
    figure !== undefined && "versions" in figure && (figure.versions.length > 0 || figure.notes.length > 0),
  );

  /** The number whose original did not open. The message goes away with the next number. */
  let failedFor = $state.raw<Figure>();

  function layer(element: HTMLElement): () => void {
    return openLayer({
      elements: [element],
      closesOutside: false,
      close: () => {
        panel.close();
      },
    });
  }

  let content = $state<HTMLElement>();

  /** Puts the focus on a button of the new content, because the one that was pressed is gone. */
  function focusOn(selector: string): void {
    void tick().then(() => content?.querySelector<HTMLElement>(selector)?.focus());
  }

  function enter(input: Figure, from: string): void {
    panel.enter(input, from);
    focusOn(`[data-crumb="${String(panel.path.length - 1)}"]`);
  }

  function goBack(left: number): void {
    const step = panel.back(left);
    if (step) focusOn(`[data-step="${step.from}"]`);
  }

  function shareAt(event: PointerEvent, edge: HTMLElement): number {
    const right = edge.parentElement?.getBoundingClientRect().right ?? 0;
    return limit(((right - event.clientX) * 100) / space);
  }

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    dragged = share;
    hasMoved = false;
  }

  function onpointermove(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (dragged === undefined) return;
    dragged = shareAt(event, event.currentTarget);
    hasMoved = true;
  }

  function stop(): void {
    if (dragged === undefined) return;
    if (hasMoved) void preferences.choosePanelShare(dragged);
    dragged = undefined;
  }

  function onkeydown(event: KeyboardEvent): void {
    const steps = { ArrowLeft: share + STEP, ArrowRight: share - STEP, Home: most, End: least };
    if (event.altKey || !Object.hasOwn(steps, event.key)) return;
    event.preventDefault();
    void preferences.choosePanelShare(limit(steps[event.key as keyof typeof steps]));
  }

  async function open(address: string): Promise<void> {
    const opened = figure;
    failedFor = undefined;
    try {
      await backend.openAddress(address);
    } catch (error) {
      failedFor = opened;
      console.error(error);
    }
  }
</script>

<aside
  {@attach layer}
  transition:widen
  aria-label={t.label}
  class={["overflow-hidden bg-frame", covers ? "absolute inset-y-0 right-0 z-30" : "relative shrink-0"]}
  style:width="{width}px"
>
  {#if !covers}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      role="separator"
      tabindex="0"
      aria-orientation="vertical"
      aria-label={t.resize}
      aria-valuenow={Math.round(share)}
      aria-valuemin={Math.round(least)}
      aria-valuemax={Math.round(most)}
      class="absolute inset-y-0 left-0 z-10 w-2 cursor-col-resize touch-none border-l border-rule -outline-offset-2 hover:border-l-2 hover:border-rule-strong"
      {onpointerdown}
      {onpointermove}
      onpointerup={stop}
      onpointercancel={stop}
      ondblclick={() => void preferences.choosePanelShare(USUAL_PANEL_SHARE)}
      {onkeydown}
    ></div>
  {/if}
  <div bind:this={content} class="flex h-full flex-col" style:width="{width}px">
    <header class="flex items-start gap-2 px-4 pt-3 pb-3">
      {#if covers && !hasBar}
        <BackButton {panel} />
      {/if}
      <div class="min-w-0 flex-1 select-text">
        {#if panel.path.length > 0}
          <Trail label={checked.label} period={checked.period} path={panel.path} onback={goBack} />
        {/if}
        <h2 class="pt-1 text-section font-semibold">
          {label}
          {#if own !== null}<span class="ml-1 text-body font-normal text-text-2">{own}</span>{/if}
        </h2>
        <p class="tabular-nums">
          {sentenceOf(shown, words)}
          {#if written !== undefined}<span class="ml-2 text-note text-text-2">{written}</span>{/if}
        </p>
        <p class="text-note text-text-2">
          {words.format.period(figure?.period ?? checked.period)}{#if source}<span class="ml-3">
              {t.filed(source.filing.form, words.format.date(source.filing.filed))}
            </span>{/if}
        </p>
        {#if source && source.place.kind !== "inline"}
          <p class="mt-1 max-w-prose text-note text-text-2">{t.places[source.place.kind]}</p>
        {/if}
      </div>
      {#if !covers}
        <IconButton
          label={t.close}
          icon={X}
          onclick={() => {
            panel.close();
          }}
        />
      {/if}
    </header>
    {#if panel.isBroken}
      <div class="px-4">
        <Notice>
          {words.t.problems.source}
          {#snippet action()}
            <Button
              onclick={() => {
                panel.retry();
              }}
            >
              {words.t.problems.retry}
            </Button>
          {/snippet}
        </Notice>
      </div>
    {/if}
    {#if figure}
      <div class={["overflow-auto px-4", figure.state !== "reported" && "min-h-0 flex-1", hasMore && "pb-3"]}>
        {#if figure.state === "calculated"}
          <Formula {figure} {label} onenter={enter} />
        {:else if figure.state === "given"}
          <p class="max-w-prose">{t.givenWhy[figure.origin]}</p>
        {/if}
        <About {figure} {label} onenter={enter} />
      </div>
    {/if}
    {#if place}
      <div class={["min-h-0 flex-1 px-4", dragged !== undefined && "pointer-events-none"]}>
        <FilingPage
          address={backend.pageAddress(checked.company, place)}
          title={place.document}
          {zoom}
          check={() => backend.checkPage(checked.company, place)}
        />
      </div>
    {/if}
    {#if original !== undefined}
      <p class="flex gap-4 px-4 py-2 text-note">
        <Link href={original} onopen={(address: string) => void open(address)}>
          {t.open}
        </Link>
        {#if failedFor === figure}<span role="status">{words.t.problems.address}</span>{/if}
      </p>
    {/if}
  </div>
</aside>

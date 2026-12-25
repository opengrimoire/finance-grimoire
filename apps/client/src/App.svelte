<script lang="ts">
  import Explanation from "$lib/explain/Explanation.svelte";
  import MenuIcon from "@lucide/svelte/icons/menu";
  import { onMount, tick } from "svelte";
  import KeyList from "$lib/app/KeyList.svelte";
  import Navigation from "$lib/app/Navigation.svelte";
  import { Route, type View } from "$lib/app/route.svelte";
  import SettingsPage from "$lib/app/SettingsPage.svelte";
  import TitleBar from "$lib/app/TitleBar.svelte";
  import { provideWindow } from "$lib/app/window";
  import type { Backend, CompanyStatus } from "$lib/backend";
  import { Choices, TABS } from "$lib/company/choices.svelte";
  import CompaniesPage from "$lib/company/CompaniesPage.svelte";
  import CompanyPage from "$lib/company/CompanyPage.svelte";
  import Compare from "$lib/compare/Compare.svelte";
  import { Comparison } from "$lib/compare/comparison.svelte";
  import { Companies } from "$lib/data/companies.svelte";
  import { DataList } from "$lib/data/list.svelte";
  import IconButton from "$lib/parts/IconButton.svelte";
  import { returnFocus } from "$lib/parts/layers";
  import Popover from "$lib/parts/Popover.svelte";
  import { SourcePanel } from "$lib/source/panel.svelte";
  import BackButton from "$lib/source/BackButton.svelte";
  import { sentenceOf } from "$lib/source/sentence";
  import SourceView from "$lib/source/SourceView.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    backend: Backend;
  }

  const { backend }: Props = $props();

  /** Widths at which the layout changes, in pixels at the usual size of text. */
  const NAVIGATION_FITS = 900;
  const PANEL_FITS = 1000;
  /** Size of a `rem` that the widths above expect, in pixels. */
  const USUAL_REM = 16;
  /** Button of a mouse that goes back. */
  const BACK_BUTTON = 3;

  const route = new Route();
  const panel = new SourcePanel();
  const choices = new Choices();
  const comparison = new Comparison();
  // The backend never changes while the app is open.
  // svelte-ignore state_referenced_locally
  const list = new DataList(backend);
  // svelte-ignore state_referenced_locally
  const companies = new Companies(backend);

  // svelte-ignore state_referenced_locally
  provideWindow(backend.window);

  onMount(() => {
    void companies.follow();
    return list.follow();
  });

  let width = $state(0);
  let space = $state(0);
  let main = $state<HTMLElement>();
  let companiesPage = $state<ReturnType<typeof CompaniesPage>>();
  let companyPage = $state<ReturnType<typeof CompanyPage>>();
  let comparePage = $state<ReturnType<typeof Compare>>();
  let menuButton = $state<HTMLElement>();
  let isMenuOpen = $state(false);
  let areKeysOpen = $state(false);

  /** Larger text needs more room, so the layout changes earlier. */
  const zoom = $derived(
    width === 0 ? 1 : parseFloat(getComputedStyle(document.documentElement).fontSize) / USUAL_REM,
  );
  const hasNavigation = $derived(width >= NAVIGATION_FITS * zoom);
  const covers = $derived(width < PANEL_FITS * zoom);
  const isCovered = $derived(covers && panel.checked !== undefined);

  // The menu would open again by itself when the window gets narrow later.
  $effect(() => {
    if (hasNavigation) isMenuOpen = false;
  });

  async function change(move: () => void): Promise<void> {
    isMenuOpen = false;
    panel.clear();
    move();
    await tick();
    // The element that opened the view may be gone.
    if (main) returnFocus(main);
  }

  const open = (view: View): void =>
    void change(() => {
      if (view.area === "company") companies.opened(view.company);
      route.open(view);
    });

  async function search(): Promise<void> {
    await change(() => {
      route.open({ area: "companies" });
    });
    companiesPage?.search();
  }

  function back(): void {
    if (isCovered) panel.close();
    else if (companyPage?.back() !== true)
      void change(() => {
        route.back();
      });
  }

  const isWriting = (target: EventTarget | null): boolean =>
    target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;

  /** A dialog covers the page, so the keys of the page wait. */
  const isDialogOpen = (): boolean => document.querySelector("dialog[open]") !== null;

  const statusOf = (company: string): CompanyStatus | undefined =>
    companies.all?.find(({ id }) => id === company);

  /** Returns the position of the tab that a key chooses. The code of a key is the same on every keyboard. */
  function tabOf({ code, ctrlKey, altKey, shiftKey }: KeyboardEvent): number | undefined {
    const digit = /^(?:Digit|Numpad)(\d)$/u.exec(code)?.[1];
    if (digit === undefined || !ctrlKey || altKey || shiftKey) return undefined;
    const position = Number(digit) - 1;
    return position in TABS ? position : undefined;
  }

  /** The slash is a letter in a text, and the other keys work everywhere. */
  const isSearch = ({ key, ctrlKey, altKey, shiftKey, target }: KeyboardEvent): boolean =>
    !altKey && (ctrlKey ? !shiftKey && key.toLowerCase() === "k" : key === "/" && !isWriting(target));

  const isExport = ({ key, ctrlKey, altKey, shiftKey }: KeyboardEvent): boolean =>
    ctrlKey && !altKey && !shiftKey && key.toLowerCase() === "e";

  function onkeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented || isDialogOpen()) return;
    if (event.key === "ArrowLeft" && event.altKey && !event.ctrlKey && !event.shiftKey) {
      event.preventDefault();
      back();
    } else if (isSearch(event)) {
      event.preventDefault();
      void search();
    } else if (companyPage && !isCovered && tabOf(event) !== undefined) {
      event.preventDefault();
      companyPage.chooseTab(tabOf(event) ?? 0);
    } else if (isExport(event) && !isCovered && (companyPage ?? comparePage)) {
      event.preventDefault();
      (companyPage ?? comparePage)?.openExport();
    } else if (event.key === "?" && !event.ctrlKey && !event.altKey && !isWriting(event.target)) {
      event.preventDefault();
      areKeysOpen = true;
    }
  }

  function onmouseup(event: MouseEvent): void {
    if (event.button !== BACK_BUTTON || isDialogOpen()) return;
    event.preventDefault();
    back();
  }
</script>

<svelte:window {onkeydown} {onmouseup} />

<div bind:clientWidth={width} class="flex h-dvh flex-col overflow-hidden bg-frame text-body text-text">
  <TitleBar>
    {#if isCovered && !hasNavigation}
      <BackButton {panel} />
    {:else if !hasNavigation}
      <IconButton
        label={words.t.areas.menu}
        icon={MenuIcon}
        aria-expanded={isMenuOpen}
        {@attach (button: HTMLButtonElement) => {
          menuButton = button;
        }}
        onclick={() => (isMenuOpen = !isMenuOpen)}
      />
    {/if}
  </TitleBar>
  {#if !hasNavigation && isMenuOpen && menuButton}
    <Popover anchor={menuButton} label={words.t.areas.menu} onclose={() => (isMenuOpen = false)}>
      <div class="w-44"><Navigation view={route.view} onopen={open} /></div>
    </Popover>
  {/if}
  <div class={["flex min-h-0 flex-1 pr-1.5 pb-1.5", !hasNavigation && "pl-1.5"]}>
    {#if hasNavigation}
      <div class="w-44 shrink-0 overflow-y-auto">
        <Navigation view={route.view} onopen={open} />
      </div>
    {/if}
    <div bind:clientWidth={space} class="relative flex min-w-0 flex-1">
      <main
        bind:this={main}
        tabindex="-1"
        inert={isCovered}
        class="min-w-0 flex-1 overflow-hidden rounded-panel border border-rule bg-surface outline-none"
      >
        {#if route.view.area === "companies"}
          <CompaniesPage
            bind:this={companiesPage}
            {companies}
            {panel}
            {list}
            onopen={(company) => {
              open({ area: "company", company });
            }}
          />
        {:else if route.view.area === "company"}
          {#key route.view.company}
            <CompanyPage
              bind:this={companyPage}
              {backend}
              {companies}
              {panel}
              {choices}
              company={route.view.company}
              status={statusOf(route.view.company)}
              {zoom}
            />
          {/key}
        {:else if route.view.area === "compare"}
          <Compare
            bind:this={comparePage}
            {backend}
            {companies}
            {panel}
            {comparison}
            oncompanies={() => {
              open({ area: "companies" });
            }}
          />
        {:else}
          <SettingsPage {backend} {companies} onkeys={() => (areKeysOpen = true)} />
        {/if}
        <Explanation area="main" />
      </main>
      {#if panel.checked && space > 0}
        <SourceView
          {backend}
          {panel}
          checked={panel.checked}
          {space}
          {zoom}
          {covers}
          hasBar={!hasNavigation}
        />
      {/if}
    </div>
  </div>
</div>

<!-- It is always here, because a screen reader ignores an area that appears together with its text. -->
<p class="sr-only" aria-live="polite">
  {#if panel.checked}
    {#if panel.checked.owner !== undefined}{panel.checked.owner},{/if}
    {panel.checked.label}, {sentenceOf(panel.checked.shown, words)}
  {/if}
</p>

{#if areKeysOpen}
  <KeyList onclose={() => (areKeysOpen = false)} />
{/if}

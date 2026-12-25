<script lang="ts">
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import X from "@lucide/svelte/icons/x";
  import type { Snippet } from "svelte";
  import Button from "$lib/parts/Button.svelte";
  import Dialog from "$lib/parts/Dialog.svelte";
  import IconButton from "$lib/parts/IconButton.svelte";
  import KeyHint from "$lib/parts/KeyHint.svelte";
  import Link from "$lib/parts/Link.svelte";
  import Menu from "$lib/parts/Menu.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import Popover from "$lib/parts/Popover.svelte";
  import Segmented from "$lib/parts/Segmented.svelte";
  import Select from "$lib/parts/Select.svelte";
  import TableShape from "$lib/parts/TableShape.svelte";
  import Tabs from "$lib/parts/Tabs.svelte";
  import TextField from "$lib/parts/TextField.svelte";
  import { tooltip } from "$lib/parts/tooltip";

  const LONG = "Flujos de efectivo de las actividades de operación, inversión y financiamiento";
  const statements = [
    { value: "income", label: "Income" },
    { value: "balance", label: "Balance sheet" },
    { value: "cash", label: LONG },
  ] as const;
  const lengths = [
    { value: "quarters", label: "Quarters" },
    { value: "years", label: "Years" },
    { value: "last", label: "Last 12 months" },
  ] as const;

  let statement = $state<(typeof statements)[number]["value"]>("income");
  const parts = [...lengths, { value: "later", label: "Later", unavailable: "Work in progress" }] as const;
  let length = $state<(typeof lengths)[number]["value"]>("quarters");
  let price = $state("");
  let pending = $state(false);
  let dialog = $state(false);
  let about = $state(false);
  let aboutButton = $state<HTMLButtonElement>();
  let last = $state("nothing");
</script>

{#snippet part(title: string, content: Snippet)}
  <section aria-label={title} class="grid gap-3 border-t border-rule pt-3 pb-8 sm:grid-cols-[10rem_1fr]">
    <h2 class="font-semibold">{title}</h2>
    <div class="flex min-w-0 flex-wrap items-start gap-4">{@render content()}</div>
  </section>
{/snippet}

<main class="mx-auto max-w-4xl p-6">
  <h1 class="mb-6 text-title font-semibold">Parts</h1>
  <p class="mb-4" data-testid="last">Last action: {last}</p>

  {#snippet buttons()}
    <Button kind="main" onclick={() => (last = "export")}>Export</Button>
    <Button onclick={() => (last = "plain")}>Try again</Button>
    <Button kind="quiet" onclick={() => (last = "quiet")}>Show all</Button>
    <Button disabled>Disabled</Button>
    <Button kind="main" disabled>Disabled</Button>
    <Button {pending} onclick={() => ((pending = true), (last = "pending"))}>Download, 5 MB</Button>
    <IconButton label="Close" icon={X} onclick={() => (last = "close")} />
    <IconButton label="Back" icon={ArrowLeft} disabled />
    <div class="w-40"><Button>{LONG}</Button></div>
  {/snippet}
  {@render part("Buttons", buttons)}

  {#snippet fields()}
    <TextField label="Search" placeholder="Name or ticker" bind:value={price} type="search" labelHidden />
    <TextField
      label="Price"
      bind:value={price}
      unit="USD"
      note="Changes only the last column."
      inputmode="decimal"
    />
    <TextField label="Price" value="12,x" unit="USD" error="Write a number, for example 187.20." />
    <TextField label="Disabled" value="187.20" disabled />
  {/snippet}
  {@render part("Text fields", fields)}

  {#snippet choices()}
    <Select
      label="Statement"
      options={statements}
      value={statement}
      onselect={(value) => (statement = value)}
    />
    <Select label="Disabled" options={statements} value="income" onselect={() => undefined} disabled />
    <Segmented label="Periods" options={lengths} value={length} onselect={(value) => (length = value)} />
    <Segmented label="Disabled periods" options={lengths} value="years" onselect={() => undefined} disabled />
  {/snippet}
  {@render part("Choices", choices)}

  {#snippet tabs()}
    <div class="w-full min-w-0">
      <Tabs
        label="Company"
        tabs={parts}
        value={length}
        onselect={(value) => (length = value === "later" ? length : value)}
        panel="panel"
      />
      <div id="panel" role="tabpanel" aria-label={length} class="py-3">{length}</div>
    </div>
  {/snippet}
  {@render part("Tabs", tabs)}

  {#snippet surfaces()}
    <Menu
      label="Export"
      items={[
        { label: "CSV", onselect: () => (last = "csv") },
        { label: "Excel", onselect: () => (last = "excel") },
        { label: "Report", onselect: () => (last = "report"), unavailable: "Work in progress" },
      ]}
    />
    <Button
      attach={(element) => {
        aboutButton = element;
      }}
      aria-haspopup="dialog"
      aria-expanded={about}
      onclick={() => (about = !about)}
    >
      Gross margin
    </Button>
    {#if about && aboutButton}
      <Popover anchor={aboutButton} label="Gross margin" onclose={() => (about = false)}>
        <div class="max-w-80 p-2">
          The part of each sale that remains after the direct cost of what was sold.
          <Button kind="quiet">Inside</Button>
        </div>
      </Popover>
    {/if}
    <button type="button" class="text-text-3" aria-disabled="true" {@attach tooltip("Work in progress")}>
      Portfolios
    </button>
    <Button onclick={() => (dialog = true)}>Open the dialog</Button>
    {#if dialog}
      <Dialog title="Export 12 periods" onclose={() => (dialog = false)}>
        <p class="mb-3">The file has the numbers of the table and a sheet with their sources.</p>
        <Select label="Format" options={lengths} value={length} onselect={(value) => (length = value)} />
        {#snippet actions()}
          <Button onclick={() => (dialog = false)}>Cancel</Button>
          <Button kind="main" onclick={() => (dialog = false)}>Export</Button>
        {/snippet}
      </Dialog>
    {/if}
  {/snippet}
  {@render part("Surfaces", surfaces)}

  {#snippet notices()}
    <Notice>
      The new data could not be checked, so it was not installed. Your current data still works.
      {#snippet action()}<Button>Try again</Button>{/snippet}
    </Notice>
    <Link href="https://www.sec.gov/" onopen={(address) => (last = address)}>Open at the SEC</Link>
    <KeyHint keys={["Ctrl", "K"]} />
  {/snippet}
  {@render part("Notices and links", notices)}

  {#snippet shape()}
    <div class="w-full"><TableShape label="Preparing the statement" rows={6} /></div>
  {/snippet}
  {@render part("Table shape", shape)}
</main>

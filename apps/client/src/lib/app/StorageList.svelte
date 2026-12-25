<script lang="ts">
  import { tick } from "svelte";
  import type { CompanyStatus } from "$lib/backend";
  import { inOrder, nameOf } from "$lib/company/search";
  import type { Companies } from "$lib/data/companies.svelte";
  import Button from "$lib/parts/Button.svelte";
  import Notice from "$lib/parts/Notice.svelte";
  import { words } from "$lib/texts/index.svelte";

  interface Props {
    companies: Companies;
  }

  const { companies }: Props = $props();

  let list = $state<HTMLElement>();
  /** Company that is still on the device after the user deleted it. */
  let failed = $state<string>();

  const t = $derived(words.t.settings);
  const stored = $derived(
    inOrder(
      (companies.all ?? []).filter(({ used }) => used > 0),
      [],
    ),
  );
  const total = $derived(stored.reduce((sum, { used }) => sum + used, 0));

  /** Needs no question before, because the same data can be downloaded again. */
  async function remove(company: CompanyStatus): Promise<void> {
    const place = stored.indexOf(company);
    failed = (await companies.remove(company.id)) ? undefined : nameOf(company);
    await tick();
    // The button went away with its row, so the keyboard goes to the next one.
    if (document.activeElement !== document.body) return;
    const buttons = [...(list?.querySelectorAll("button") ?? [])];
    (buttons[place] ?? buttons.at(-1) ?? list)?.focus();
  }
</script>

<div bind:this={list} tabindex="-1" class="outline-none">
  {#if stored.length === 0}
    {t.noStorage}
  {:else}
    <table class="w-full max-w-80">
      <tbody>
        {#each stored as company (company.id)}
          <tr class="border-b border-rule">
            <th scope="row" class="py-1 text-left font-normal">{nameOf(company)}</th>
            <td class="px-4 text-right whitespace-nowrap tabular-nums">{words.format.size(company.used)}</td>
            <td class="relative left-3 text-right">
              <Button
                kind="quiet"
                aria-label={t.removeOf(nameOf(company))}
                onclick={() => void remove(company)}
              >
                {t.remove}
              </Button>
            </td>
          </tr>
        {/each}
      </tbody>
      <tfoot>
        <tr>
          <th scope="row" class="h-control text-left font-normal text-text-2">{t.total}</th>
          <td class="px-4 text-right whitespace-nowrap tabular-nums">{words.format.size(total)}</td>
          <td></td>
        </tr>
      </tfoot>
    </table>
  {/if}
</div>
{#if failed !== undefined}
  <div class="mt-4"><Notice>{t.notRemoved(failed)}</Notice></div>
{/if}
